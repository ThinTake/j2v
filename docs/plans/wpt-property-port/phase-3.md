# Phase 3: Native Rust WPT Animation Interpolation Harness (`j2v-animation`)

**Prerequisites:** Phase 2 complete and green.  
**Goal:** Build the offline native Rust WPT animation-interpolation conformance harness inside `crates/j2v-animation/tests/wpt_interpolation.rs` that executes `crates/j2v-animation/tests/wpt_vectors/*.json` for both Tier-1 (`implemented`) and Tier-2 (`roadmap`) properties against J2V's real `@keyframes` engine (`evaluate_css_transform_opacity_with_base` + `evaluate_css_animation`), enforces the two-tier `wpt_interpolation_xfail.json` (`entries` + `unimplemented_properties`) + triple ratchet, and proves correctness with 5 `#[should_panic]` canary self-tests.

**New External Crates:** **ZERO.** Add only `serde.workspace = true` and `j2v-css.workspace = true` under `[dev-dependencies]` in `crates/j2v-animation/Cargo.toml` (preserves acyclic workspace graph: `j2v-css` does NOT depend on `j2v-animation`).

---

## 1. Files to Create / Modify

| File | Action | Purpose |
| :--- | :--- | :--- |
| `crates/j2v-animation/Cargo.toml` | Modify | Add `[dev-dependencies]` with `serde.workspace = true` and `j2v-css.workspace = true`. |
| `crates/j2v-animation/tests/wpt_interpolation.rs` | **Create** | Integration test harness loading `wpt_vectors/manifest.json`, enforcing Tier-1 (`implemented`) vs Tier-2 (`unimplemented_properties`), running every Tier-1 `test_interpolation` vector at each fractional `at` progress, enforcing `XPASS` + `STALE_XFAIL` + `PROMOTE_ROADMAP_PROPERTY`, and running 5 canary `#[should_panic]` tests. |
| `crates/j2v-animation/tests/wpt_vectors/manifest.json` | **Create** | Initial empty manifest (`{ "schema_version": 1, "wpt_commit": "", "modules": [] }`) populated in Phase 4. |
| `crates/j2v-animation/tests/wpt_interpolation_xfail.json` | **Create** | Initial empty two-tier xfail manifest (`{ "schema_version": 1, "unimplemented_properties": {}, "entries": {} }`). |

---

## 2. Step-by-Step Implementation Instructions

### Step 2.1 — Two-Tier Property Dispatch & Keyframe Evaluation Harness

1. Implement the same `is_implemented_property(kebab_prop: &str) -> bool` helper checking `j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES` + accepted aliases (`-webkit-text-stroke*`, `grid-*-gap`).
2. Enforce the exact same triple ratchet as Phase 2:
   - Any property in `unimplemented_properties` that IS in `KNOWN_CSS_PROPERTIES` → panic with **`PROMOTE_ROADMAP_PROPERTY`**.
   - Any Tier-2 roadmap case whose property is in `unimplemented_properties` → mark property hit, increment `roadmap_skipped`, and skip execution (never count as passing!).
   - Any Tier-1 case:
     - Compile a 1-second linear `@keyframes` rule using `j2v_css::compile_stylesheets_with_context` at `800x600`, `root_font_size = 16.0`:
       ```css
       @keyframes wpt_interp {
         0% { <property>: <from>; }
         100% { <property>: <to>; }
       }
       ```
     - Resolve keyframe stop relative units / `calc()` via `StyleContext::new(800.0, 600.0, 16.0).resolve_keyframe_style(&mut stop.style)`.
     - Build base style from `underlying` (if `Some(u)` parse `{property}: {u}`, else `Style::default()`).
     - Construct a `ParsedAnimationSpec` (`duration: 1.0`, `Easing::Linear`, `fill_mode: Both`).
     - For each `{ at, expect }` in `expectations`:
       - Sample at `local_time = at as f64` via BOTH `evaluate_css_transform_opacity_with_base` and `evaluate_css_animation`.
       - Format `sampled_style`'s value for `property` and compare against `expect` with tight tolerances (`±0.05px` for lengths, `±0.01` for opacity/numbers, `±2/255` for sRGB channels).
       - **Oklab vs sRGB Note:** J2V deliberately interpolates colors in **Oklab** (`lerp_color_oklab`) rather than legacy sRGB. Keep color tolerance tight (`±2/255`), and in Phase 4 categorize Oklab-vs-sRGB midpoint differences under `"category": "intentional_scope"` with `"reason": "J2V interpolates colors in perceptual Oklab rather than legacy sRGB"`.

### Step 2.2 — Mandatory Canary Self-Tests

Add **5 `#[should_panic]` tests** in `crates/j2v-animation/tests/wpt_interpolation.rs`:
1. `canary_interpolation_fails_on_wrong_midpoint` (`opacity` `0 -> 1` expecting `0.9` at `at = 0.5`).
2. `canary_interpolation_fails_on_wrong_length_midpoint` (`border-radius` `0px -> 100px` expecting `10px` at `at = 0.5`).
3. `canary_interpolation_xfail_ratchet_panics_on_xpass` (panics with `"XPASS"`).
4. `canary_interpolation_xfail_ratchet_panics_on_stale_entry` (panics with `"STALE_XFAIL"`).
5. `canary_interpolation_roadmap_ratchet_panics_on_implemented_property` (putting `"opacity"` in `unimplemented_properties` panics with `"PROMOTE_ROADMAP_PROPERTY"`).

Plus 2 positive smoke tests verifying the harness passes on real linear `opacity` (`0 -> 1` at `0.0, 0.25, 0.5, 0.75, 1.0`) and `border-radius` (`0px -> 40px` at `0.5 -> 20px`).

---

## 3. Verification Gate (Must Pass Before Phase 4)

```bash
cargo check --workspace --locked
cargo test -p j2v-animation --test wpt_interpolation
cargo test -p j2v-animation
python3 scripts/check-docs.py
```
