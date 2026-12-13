# Phase 2: Native Rust WPT Property Harness, CSSOM Serializer, Two-Tier `xfail` Ratchet & Canaries

**Prerequisites:** Phase 1 complete and green.  
**Goal:** Build the offline native Rust WPT property conformance harness inside `crates/j2v-css/tests/` that loads every module JSON from `crates/j2v-css/tests/wpt_vectors/`, executes `valid`, `invalid`, `computed`, `inherited`, and `not_inherited` assertions for all Tier-1 (`implemented`) properties, tracks Tier-2 (`roadmap`) properties cleanly via `unimplemented_properties` without false `invalid` passes, enforces the triple ratchet (`XPASS`, `STALE_XFAIL`, `PROMOTE_ROADMAP_PROPERTY`), and proves its own correctness via 8 `#[should_panic]` canary self-tests.

**New External Crates:** **ZERO.** Only add `serde.workspace = true` to `[dev-dependencies]` in `crates/j2v-css/Cargo.toml` (already locked in root `Cargo.lock`).

---

## 1. Files to Create / Modify

| File | Action | Purpose |
| :--- | :--- | :--- |
| `crates/j2v-css/Cargo.toml` | Modify | Add `[dev-dependencies]` with `serde.workspace = true`. |
| `crates/j2v-css/tests/wpt_properties.rs` | **Create** | Integration test entrypoint declaring submodules (`harness`, `serializer`, `xfail`, `canaries`) and running all vectors in `wpt_vectors/manifest.json`. |
| `crates/j2v-css/tests/wpt_properties/harness.rs` | **Create** | JSON schema structs + `is_implemented_property(prop)` (live lookup against `j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES` + accepted aliases) + evaluation functions: `check_valid`, `check_invalid`, `check_computed`, `check_inherited`, `check_not_inherited`. |
| `crates/j2v-css/tests/wpt_properties/serializer.rs` | **Create** | Test-only CSSOM value serializer (`format_computed_property(&Style, prop) -> Option<String>`) and tolerant value comparator (`css_values_equivalent(actual, expected)`). |
| `crates/j2v-css/tests/wpt_properties/xfail.rs` | **Create** | Loads `crates/j2v-css/tests/wpt_xfail.json` (`entries` + `unimplemented_properties`), tracks hit IDs and roadmap hits, and enforces `FAIL`, `XPASS`, `STALE_XFAIL`, and `PROMOTE_ROADMAP_PROPERTY`. |
| `crates/j2v-css/tests/wpt_properties/canaries.rs` | **Create** | Mandatory 8 `#[should_panic]` self-tests proving every assertion and every ratchet genuinely catches bugs. |
| `crates/j2v-css/tests/wpt_vectors/manifest.json` | **Create** | Initial empty manifest (`{ "schema_version": 1, "wpt_commit": "", "modules": [] }`) so Phase 2 compiles & passes all canaries cleanly before Phase 4 imports real WPT vectors! |
| `crates/j2v-css/tests/wpt_xfail.json` | **Create** | Initial empty two-tier xfail manifest (`{ "schema_version": 1, "unimplemented_properties": {}, "entries": {} }`). |

---

## 2. Step-by-Step Implementation Instructions

### Step 2.1 — Live Tier Detection (`is_implemented_property`)

In `crates/j2v-css/tests/wpt_properties/harness.rs`:
```rust
pub fn is_implemented_property(kebab_prop: &str) -> bool {
    let lower = kebab_prop.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "-webkit-text-stroke"
            | "-webkit-text-stroke-color"
            | "-webkit-text-stroke-width"
            | "grid-gap"
            | "grid-row-gap"
            | "grid-column-gap"
    ) {
        return true;
    }
    let camel = j2v_types::validator::fuzzy::kebab_to_camel(&lower);
    j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES.contains(&camel.as_str())
}
```
Why this matters: the test harness NEVER trusts a stale `"tier"` string alone. The instant a developer adds a roadmap property (e.g. `flexFlow` or `placeItems`) to `KNOWN_CSS_PROPERTIES`, `is_implemented_property("flex-flow")` flips to `true`, triggering **`PROMOTE_ROADMAP_PROPERTY`** if `"flex-flow"` is still in `unimplemented_properties`, and immediately activating every pre-imported WPT vector for that property!

### Step 2.2 — Exact Evaluation Semantics (`harness.rs`)

Match WPT's DOM & cascade environment (`800x600` viewport, `16px` root font, `#000000` root color, optional `setup_css` from the WPT file):

1. **`check_valid(prop, value, expected_list, setup_css) -> Result<(), String>`:**
   - Compile `format!("{setup}\n#target {{ {prop}: {value}; }}")` with `CompileContext { viewport_width: 800.0, viewport_height: 600.0, root_font_size: 16.0 }`.
   - Assert **zero** fatal parse errors or `"invalid value"` / `"unknown CSS property"` diagnostics for `prop`.
   - Cascade onto `<div id="container"><div id="target"></div></div>` and run `compute_node_styles_with_theme_and_props`.
   - Verify `#target`'s style actually recorded the property (non-empty typed field / `raw_css_decls` / `css_keywords` before compute, and populated field after compute — NEVER accept silent drops!).
2. **`check_invalid(prop, value) -> Result<(), String>`:**
   - Compile `.t { {prop}: {value}; }`, cascade onto `<div class="t"></div>`, and run `compute_node_styles`.
   - Verify **BOTH**:
     - `#target`'s formatted field for `prop` matches a fresh empty `<div class="t"></div>` (property was NOT mutated), **AND**
     - Either `sheet.diagnostics` is non-empty OR `sheet.rules` is empty (declaration rejected at parse/mapping time).
   - *(Note: `check_invalid` ONLY runs on Tier-1 `implemented` properties; Tier-2 `roadmap` properties bypass execution via `unimplemented_properties` so they NEVER produce false passes!)*
3. **`check_computed(prop, value, expected_list, setup_css) -> Result<(), String>`:**
   - Build `<div id="container"><div id="target"></div></div>`.
   - Compile `format!("{setup}\n#target {{ {prop}: {value}; }}")` at `800x600`, root font `16px`, root color `#000000`.
   - Run `apply_project_stylesheets` + `compute_node_styles_with_theme_and_props`.
   - Serialize `#target`'s computed value via `serializer::format_computed_property` and compare against any candidate in `expected_list` via `serializer::css_values_equivalent`.
4. **`check_inherited(prop, initial, other) -> Result<(), String>`:**
   - Verify empty CSS `#target` matches `initial`.
   - With `#container { {prop}: {other}; }`, verify `#target` inherits `other`.
5. **`check_not_inherited(prop, initial, other) -> Result<(), String>`:**
   - With `#container { {prop}: {other}; }`, verify `#container` gets `other` AND `#target` stays at `initial`.

### Step 2.3 — Test-Only CSSOM Serializer & Comparator (`serializer.rs`)

Never modify J2V's production serde formatting for `Style`; keep CSSOM canonical formatting strictly inside `crates/j2v-css/tests/wpt_properties/serializer.rs`:
- **`format_computed_property(style: &Style, prop: &str) -> Option<String>`:** Handles every kebab-case property in `KNOWN_CSS_PROPERTIES` (plus logical properties mapped to their physical LTR counterparts): lengths (`16px`, `50%`, `auto`), colors (`rgb(r, g, b)` / `rgba(r, g, b, a)`), all CSS enums in kebab-case, `FontWeight`, `f32`, `i32`, and string fields.
- **`css_values_equivalent(actual: &str, expected: &str) -> bool`:** Case-insensitive whitespace-normalized match, numeric float tolerance (`±0.05` for `px`/`deg`, `±0.01` for unitless floats/ratios, never confusing different units!), and `Color::parse` channel equivalence (`±1.5 / 255.0`).

### Step 2.4 — Two-Tier `xfail` Manifest & Triple Ratchet (`xfail.rs`)

Define `crates/j2v-css/tests/wpt_xfail.json` schema:
```json
{
  "schema_version": 1,
  "unimplemented_properties": {
    "flex-flow": "Roadmap property (css-checklist.md §4): not yet in KNOWN_CSS_PROPERTIES"
  },
  "entries": {
    "css/css-foo/parsing/bar-valid.html#3": {
      "category": "unsupported_syntax",
      "reason": "J2V does not support CSS anchor() positioning yet"
    }
  }
}
```
Allowed `category` values in `entries`: `"unsupported_syntax"`, `"intentional_scope"`, `"engine_bug"`, `"serializer_gap"`. Blank reasons fail the test!

Execution algorithm in `wpt_properties.rs`:
1. Assert EVERY `.json` file on disk inside `crates/j2v-css/tests/wpt_vectors/` (except `manifest.json`) is listed in `manifest.json`.
2. **Pre-check `unimplemented_properties`:**
   - For every `prop` in `xfail.unimplemented_properties`:
     - If `is_implemented_property(prop)` is `true` → record in `promote_roadmap` (`PROMOTE_ROADMAP_PROPERTY: '{prop}' is now in KNOWN_CSS_PROPERTIES — remove from unimplemented_properties to activate its WPT tests!`).
     - If reason is blank → fail immediately.
3. For every case in every module JSON:
   - If `xfail.unimplemented_properties.contains_key(&case.property)`:
     - Mark `case.property` as seen in `hit_roadmap_props`, increment `roadmap_skipped += 1`, and `continue` (do NOT execute or count as passing!).
   - Else if `!is_implemented_property(&case.property)`:
     - Record in `failures` (`"untracked unimplemented property '{}': add to unimplemented_properties or implement in KNOWN_CSS_PROPERTIES"`).
   - Else (Tier 1 `implemented` property):
     - Execute `check_valid` / `check_invalid` / `check_computed` / `check_inherited` / `check_not_inherited`:
       - `Ok(())` + NOT in `entries` → `passed += 1`
       - `Err(_)` + in `entries` → `xfailed += 1` (mark ID hit)
       - `Ok(())` + in `entries` → record in `xpasses`!
       - `Err(msg)` + NOT in `entries` → record in `failures`!
4. Check for stale entries:
   - Any key in `xfail.entries` never hit → `stale_xfails`.
   - Any key in `xfail.unimplemented_properties` never hit by any vector → `stale_roadmap` (keeps manifest clean!).
5. Panic with a structured report if ANY of `failures`, `xpasses`, `stale_xfails`, `stale_roadmap`, or `promote_roadmap` is non-empty!

### Step 2.5 — Mandatory Canary Self-Tests (`canaries.rs`)

Include **8 `#[should_panic]` tests** that ALWAYS run in `cargo test -p j2v-css --test wpt_properties`:
1. `canary_valid_must_fail_on_garbage_value`
2. `canary_invalid_must_fail_on_valid_value`
3. `canary_computed_must_fail_on_wrong_expected`
4. `canary_inherited_must_fail_on_non_inherited_property`
5. `canary_not_inherited_must_fail_on_inherited_property`
6. `canary_xfail_ratchet_must_panic_on_xpass` (panics with `"XPASS"`)
7. `canary_xfail_ratchet_must_panic_on_stale_entry` (panics with `"STALE_XFAIL"`)
8. `canary_roadmap_ratchet_must_panic_when_implemented_property_listed_unimplemented` (putting `"opacity"` in `unimplemented_properties` MUST panic with `"PROMOTE_ROADMAP_PROPERTY"`!)

---

## 3. Verification Gate (Must Pass Before Phase 3)

```bash
cargo check --workspace --locked
cargo test -p j2v-css --test wpt_properties
cargo test -p j2v-css
python3 scripts/check-docs.py
```
