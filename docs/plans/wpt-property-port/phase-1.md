# Phase 1: Deterministic WPT Property Extractor (All 416 Checklist Properties), Sparse Fetcher & Chromium Oracle

**Prerequisites:** Read [`README.md`](./README.md) §4 (Global Invariants) first.  
**Goal:** Build the offline-reproducible tooling that fetches an expanded sparse WPT checkout to `/tmp/wpt`, deterministically extracts upstream per-property CSS test vectors for **all 416 properties** in `docs/plans/css-checklist.md` §0–§16 (tagged with `tier: "implemented"` vs `tier: "roadmap"`), and optionally cross-checks extracted vectors against headless Chromium.

**New Crate Dependencies Required:** None (pure Python 3 standard library + Node.js script).

---

## 1. Files to Create

| File | Action | Purpose |
| :--- | :--- | :--- |
| `scripts/fetch-wpt-sparse.sh` | **Create** | Clones (or updates) a shallow sparse checkout of `web-platform-tests/wpt` into `/tmp/wpt` covering all 42 J2V-relevant `css/*` directories (both implemented and roadmap checklist sections); supports optional pinned commit SHA. |
| `scripts/import-wpt-properties.py` | **Create** | Deterministic Python 3 extractor reading **both** `KNOWN_CSS_PROPERTIES` (`crates/j2v-types/src/validator/fuzzy.rs`) and Sections 0–16 of `docs/plans/css-checklist.md`, tokenizing WPT `<script>` blocks, emitting canonical JSON vector files, plus `--check`, `--audit-coverage`, and built-in `--self-test`. |
| `scripts/verify-wpt-vectors-chromium.mjs` | **Create** | Optional Playwright/Chromium oracle that executes extracted JSON vectors (both implemented and roadmap) in real headless Chromium (`800x600`, `16px` root) and flags any extractor mismatch; exits gracefully with a clear message if Chromium/Playwright is not installed. |

---

## 2. Step-by-Step Implementation Instructions

### Step 1.1 — Expanded Sparse WPT Fetch Helper (`scripts/fetch-wpt-sparse.sh`)

Create an executable bash script (`chmod +x`):
- Arguments: `[WPT_DIR=/tmp/wpt] [PINNED_COMMIT=""]`
- Sparse checkout directories (42 directories covering all §0–§16 sections of `docs/plans/css-checklist.md`, including anchor positioning, multi-column, lists/counters, writing modes, ruby, shapes, motion path, and transitions):
  ```text
  css/css-align
  css/css-anchor-position
  css/css-animations
  css/css-backgrounds
  css/css-borders
  css/css-box
  css/css-cascade
  css/css-color
  css/css-conditional
  css/css-contain
  css/css-content
  css/css-counter-styles
  css/css-display
  css/css-flexbox
  css/css-fonts
  css/css-grid
  css/css-images
  css/css-inline
  css/css-lists
  css/css-logical
  css/css-masking
  css/css-multicol
  css/css-overflow
  css/css-position
  css/css-properties-values-api
  css/css-pseudo
  css/css-ruby
  css/css-shapes
  css/css-sizing
  css/css-tables
  css/css-text
  css/css-text-decor
  css/css-transforms
  css/css-transitions
  css/css-ui
  css/css-values
  css/css-variables
  css/css-writing-modes
  css/compositing
  css/filter-effects
  css/motion
  css/selectors
  ```
- Behavior:
  - Refuse if `WPT_DIR` resolves inside `/workspace/j2v` (prevent accidental repo pollution!).
  - If `WPT_DIR/.git` does not exist: `git clone --depth 1 --filter=blob:none --sparse https://github.com/web-platform-tests/wpt.git "$WPT_DIR"`.
  - Apply `git -C "$WPT_DIR" sparse-checkout set ...` (skip any directory name that might not exist in the checked-out WPT commit without failing the clone — `sparse-checkout set` accepts paths gracefully).
  - If `PINNED_COMMIT` is provided, fetch & checkout that exact SHA.
  - Print the checked-out commit SHA (`git -C "$WPT_DIR" rev-parse HEAD`).

### Step 1.2 — Deterministic Python Extractor (`scripts/import-wpt-properties.py`)

Use **Python 3 standard library only** (`re`, `json`, `hashlib`, `pathlib`, `argparse`, `subprocess`, `html.parser` — zero `pip` packages!).

#### A. Two-Tier Property Catalog Discovery (Exact Sources of Truth)
1. **Tier 1 (`implemented_props`):**
   - Parse `pub const KNOWN_CSS_PROPERTIES: &[&str] = &[ ... ];` from `crates/j2v-types/src/validator/fuzzy.rs`.
   - Convert each camelCase entry to kebab-case (`backgroundColor` → `background-color`).
   - Exclude J2V-only non-CSS keys: `x`, `y`, `max-lines`.
   - Include accepted J2V CSS aliases: `-webkit-text-stroke`, `-webkit-text-stroke-color`, `-webkit-text-stroke-width`, `grid-gap`, `grid-row-gap`, `grid-column-gap`.
2. **Tier 2 (`roadmap_props`) from `docs/plans/css-checklist.md`:**
   - Slice the text starting at `## 0 ·` up to the first `## ` heading that does **NOT** match `^## \d+ ·` (i.e. stop right before `## J2V-only style names` so Sections 0–16 are parsed and At-Rules / Animation Deep-Dive are excluded!).
   - Match table rows using the exact verified regex:
     ```python
     ROW_RE = re.compile(r"^\| [☐☑] \| `([^`]+)`[^|]*\| ([✅⚠️❌🔀 ]+) \|", re.M)
     ```
     *(This matches all 416 rows in §0–§16, including `--*` and the `⚠️ 🔀` alias rows!)*
   - Exclude literal `"--*"` (custom property wildcard, not a literal CSS property name).
   - Every matched property `p` (lowercased):
     - If `p in implemented_props` → **Tier 1 (`implemented`)**.
     - Else if `"❌"` in status (or not in `implemented_props`) → **Tier 2 (`roadmap`)**.
   - Target filter set = `implemented_props | roadmap_props` (~415 named CSS properties!).

#### B. Proper JS Lexer / Call Extractor (Do NOT Use Naive Regex!)
Upstream WPT `<script>` files contain comments (`// ...`, `/* ... */`), single/double quoted strings with escaped quotes, nested parentheses, arrays, and object literals. Write a clean state-machine JS tokenizer in Python that:
1. Extracts `<script>` bodies (ignoring `<script src="...">`) and `<style>` bodies (recording non-empty setup CSS such as `#container { font-size: 10px; }` as `setup_css: Optional[str]` so the Rust harness applies identical setup CSS!).
2. Scans top-level function call invocations for the 6 canonical WPT property helpers:
   - `test_valid_value(prop, value)` or `test_valid_value(prop, value, serialized)` (`serialized` may be a string or list of strings → normalize to `expected: list[str]`, default `[value]`).
   - `test_invalid_value(prop, value)`
   - `test_computed_value(prop, value)` or `test_computed_value(prop, value, computed)` (normalize to `expected: list[str]`, default `[value]`).
   - `assert_inherited(prop, initial, other)`
   - `assert_not_inherited(prop, initial, other)`
   - `test_interpolation({ property: ..., from: ..., to: ..., [underlying: ...] }, [ { at: <num>, expect: <str> }, ... ])`
3. **Strict Static-Literal Rule (Anti-Hallucination):**
   - Only emit a case when ALL required arguments are static JS string literals, static string concatenations (`'a' + 'b'`), numeric literals (`0.5`, `-0.3`), or arrays/objects composed purely of static literals!
   - If a call uses variables, template literals (`${...}`), `for` loop indices, or runtime expressions (`getComputedStyle(...)`), **do NOT guess** — increment `skipped_dynamic_calls` for that file and continue.
4. **Property Filter:**
   - Keep a case iff `prop.lower()` is in `implemented_props | roadmap_props`.
   - Record `"tier": "implemented"` or `"tier": "roadmap"` on each case (note: at runtime in Rust, the harness ALSO checks `KNOWN_CSS_PROPERTIES` directly so promoting a property never goes stale even before re-running the extractor!).

#### C. Deterministic Output Schema

1. **CSS Property Vectors (`crates/j2v-css/tests/wpt_vectors/<module>.json`):**
   Group by WPT module directory (e.g., `css-backgrounds.json`, `css-flexbox.json`, `css-multicol.json`, `css-lists.json`, `motion.json`, etc.):
   ```json
   {
     "schema_version": 1,
     "wpt_commit": "<40-char sha>",
     "module": "css-backgrounds",
     "files": [
       {
         "wpt_path": "css/css-backgrounds/parsing/border-radius-valid.html",
         "source_sha256": "<sha256 of raw HTML file>",
         "setup_css": null,
         "skipped_dynamic_calls": 0,
         "cases": [
           {
             "id": "css/css-backgrounds/parsing/border-radius-valid.html#0",
             "kind": "valid",
             "property": "border-radius",
             "tier": "implemented",
             "value": "10px",
             "expected": ["10px"]
           }
         ]
       }
     ]
   }
   ```
   Supported `kind` values in `j2v-css`: `"valid"`, `"invalid"`, `"computed"`, `"inherited"`, `"not_inherited"`.
   - For `"inherited"` / `"not_inherited"`: `"initial": "<str>"`, `"value": "<str>"`.
2. **Animation Interpolation Vectors (`crates/j2v-animation/tests/wpt_vectors/<module>.json`):**
   ```json
   {
     "schema_version": 1,
     "wpt_commit": "<40-char sha>",
     "module": "css-backgrounds",
     "files": [
       {
         "wpt_path": "css/css-backgrounds/animation/border-color-interpolation.html",
         "source_sha256": "<sha256>",
         "setup_css": null,
         "skipped_dynamic_calls": 0,
         "cases": [
           {
             "id": "css/css-backgrounds/animation/border-color-interpolation.html#0",
             "property": "border-top-color",
             "tier": "implemented",
             "from": "rgb(0, 0, 0)",
             "to": "rgb(255, 255, 255)",
             "underlying": null,
             "expectations": [
               { "at": 0.0, "expect": "rgb(0, 0, 0)" },
               { "at": 0.5, "expect": "rgb(128, 128, 128)" },
               { "at": 1.0, "expect": "rgb(255, 255, 255)" }
             ]
           }
         ]
       }
     ]
   }
   ```
3. **Manifests:**
   - Write `crates/j2v-css/tests/wpt_vectors/manifest.json` and `crates/j2v-animation/tests/wpt_vectors/manifest.json` listing exact sorted module filenames, `wpt_commit`, total files, total `implemented_cases`, total `roadmap_cases`, total `skipped_dynamic_calls`, and sorted `roadmap_properties_found` list.

#### D. Required CLI Modes on `scripts/import-wpt-properties.py`
- `--wpt-dir /tmp/wpt` (default): extract and write vector JSONs + manifests.
- `--check`: regenerate into a temp directory and diff byte-for-byte against committed `wpt_vectors/` (exit 1 if any drift — proves zero hand-editing!).
- `--audit-coverage`: inspect committed `wpt_vectors/` + `wpt_xfail.json` + `wpt_interpolation_xfail.json` + `fuzzy.rs` + `docs/plans/css-checklist.md` (works offline without `/tmp/wpt`!) and print **two clear sections**:
  1. **Tier 1 — Implemented Property Conformance:** total `implemented_props` covered vs uncovered, `extracted`, `xfail` (by category), `active_pass_target`, `skipped_dynamic_calls`.
  2. **Tier 2 — Roadmap Readiness:** total `roadmap_props` (`❌` in `css-checklist.md`) that already have extracted WPT vectors waiting, total `roadmap_cases`, and properties listed in `unimplemented_properties`.
- `--self-test`: run built-in unit tests on synthetic WPT HTML snippets AND on the real `fuzzy.rs` + `docs/plans/css-checklist.md` catalog loader (verifying >= 200 implemented properties and >= 180 roadmap properties are discovered!) — exits 0 iff all pass!

### Step 1.3 — Optional Chromium Oracle (`scripts/verify-wpt-vectors-chromium.mjs`)

Create a standalone Node ESM script that:
1. Tries to dynamically import `playwright` (or `playwright-core`) and locate an installed Chromium binary.
2. If Chromium/Playwright is NOT installed: prints `ORACLE_SKIPPED: Chromium/Playwright not installed` and exits with code `0` when `--allow-skip` is passed (or code `2` without `--allow-skip`).
3. When Chromium IS available:
   - Launches headless Chromium at `800x600`.
   - Loads every `crates/j2v-css/tests/wpt_vectors/*.json` file (both `implemented` and `roadmap` cases!), runs every case inside a clean `<div id="container"><div id="target"></div></div>` (applying `setup_css` when present), and writes any disagreements into `.j2v/wpt-oracle-mismatches.json`.
   - Prints summary (`checked`, `agreed`, `mismatched`) and exits non-zero if `mismatched > 0`.

---

## 3. Verification Gate (Must Pass Before Phase 2)

```bash
python3 scripts/import-wpt-properties.py --self-test
bash -n scripts/fetch-wpt-sparse.sh
node --check scripts/verify-wpt-vectors-chromium.mjs
node scripts/verify-wpt-vectors-chromium.mjs --allow-skip
cargo check --workspace --locked
python3 scripts/check-docs.py
```
