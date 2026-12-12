# Phase 7: WPT-Derived CSS Conformance Test Suite & Standalone Runner (`tools/j2v-wpt`)

**Prerequisites:** Phase 2 complete and green.  
**Recommended Execution Order:** Execute **Phase 7 immediately after Phase 2** (before Phase 3!) so that Phases 3, 4, 5, 6, 8, and 9 each produce measurable Web Platform Tests (WPT) pass-rate improvements and automated regression checks.

**Goal:** Establish two complementary WPT-derived conformance layers without adding HTML-parsing dependencies to J2V's production `Cargo.lock`:
1. **In-Repo Curated WPT Computed-Style Suite (`crates/j2v-css/tests/wpt_conformance.rs`):** Runs inside `cargo test --workspace` with zero external repo checkout. Ports high-signal subtests from WPT (`css-cascade`, `selectors`, `css-nesting`, `css-variables`, `css-values`, `css-logical`, `css-pseudo`, `css-animations`).
2. **Standalone WPT Runner (`tools/j2v-wpt/`, excluded from root `Cargo.toml` like `apps/j2v-preview`):** Runs real unmodified WPT `.html` test files (`REF` visual reftests, `ATT` `data-expected-*` layout tests, and `CRA` crashtests) against J2V's real cascade, Taffy layout, and Skia rasterizer, outputting `wptreport.json` and checking against a tracked `baseline.json`.

---

## 1. Files to Create / Modify

| File | Action | Purpose |
| :--- | :--- | :--- |
| `crates/j2v-css/tests/wpt_conformance.rs` | **Create** | Curated WPT computed-style conformance suite (active tests for Phases 1–2 + `#[ignore = "Phase X"]` roadmap tests unlocked as Phases 3–9 land). |
| `Cargo.toml` | Modify | Add `"tools/j2v-wpt"` to `exclude = ["apps/j2v-preview", "tools/j2v-wpt"]` so `html5ever` never enters J2V's production `Cargo.lock`. |
| `tools/j2v-wpt/Cargo.toml` | **Create** | Standalone Cargo package depending on `j2v-types`, `j2v-css`, `j2v-timeline`, `j2v-layout`, `j2v-render` via relative paths + `html5ever`, `markup5ever_rcdom`, `clap`, `serde`, `serde_json`, `image`, `rayon`, `walkdir`. |
| `tools/j2v-wpt/src/main.rs` | **Create** | CLI: `--wpt-dir`, `--filter`, `--mode (all|ref|att|cra)`, `--out-dir .j2v/wpt-output`, `--check-baseline`, `--update-baseline`, `--jobs`. |
| `tools/j2v-wpt/src/html_to_j2v.rs` | **Create** | Parses WPT HTML5 documents (`html5ever` + `markup5ever_rcdom`) into an in-memory `j2v_types::Project` (800×600 white canvas, `<style>` + local `<link rel="stylesheet">` → `project.styles`, `<body>` → `Scene.nodes`, extracts `<link rel="match|mismatch">` and `<meta name="fuzzy">`). |
| `tools/j2v-wpt/src/runner.rs` | **Create** | Executes `REF` (Skia RGBA pixel compare + fuzzy tolerance + PNG diff dump to `.j2v/wpt-output/`), `ATT` (`data-expected-width`/`height`/`offset-x`/`offset-y`/`total-x`/`total-y` layout assertions), and `CRA` (panic/timeout safety). |
| `tools/j2v-wpt/src/report.rs` | **Create** | Writes `wptreport.json`, computes per-suite pass counts, and diffs against `tools/j2v-wpt/baseline.json` (exits non-zero on regression!). |
| `tools/j2v-wpt/fixtures/` | **Create** | 6 minimal offline WPT-format fixtures (2 `REF` match/mismatch pairs, 2 `ATT` flexbox/grid checks, 2 `CRA` crashtests) so `cargo test --manifest-path tools/j2v-wpt/Cargo.toml` runs offline in CI without cloning the 2 GB WPT repo. |
| `tools/j2v-wpt/baseline.json` | **Create** | Initial tracked baseline for the bundled fixtures (and updated after each phase when running against a local WPT checkout). |

---

## 2. Sub-Phase 7A: In-Repo Curated WPT Suite (`crates/j2v-css/tests/wpt_conformance.rs`)

Write a clean helper harness inside `crates/j2v-css/tests/wpt_conformance.rs`:
```rust
fn cascade_and_compute(css: &str, nodes: Vec<Node>, w: u32, h: u32) -> Vec<Node> {
    let mut project = Project {
        version: "1.0".to_string(),
        meta: ProjectMeta { width: w, height: h, ..Default::default() },
        styles: vec![css.to_string()],
        scenes: vec![Scene { id: "s1".into(), duration: Some("1s".into()), nodes, ..Default::default() }],
        ..Default::default()
    };
    let _ = j2v_css::apply_project_stylesheets(&mut project);
    let ctx = StyleContext::new(w as f32, h as f32, 16.0);
    let mut out = project.scenes.remove(0).nodes;
    compute_node_styles(&mut out, &ctx);
    out
}
```

### Active Tests (Must Pass Immediately After Phase 2)
Port at least **30 WPT test cases** (with a comment citing the upstream WPT path, e.g. `// WPT: css/css-cascade/layer-basic.html`):
1. **`css/css-cascade/` (10 tests):**
   - `@layer` statement order vs block order (`@layer a, b; @layer b { ... } @layer a { ... }`)
   - Nested `@layer a.b` and anonymous `@layer { ... }`
   - Unlayered beats all layered rules regardless of specificity
   - `!important` reverses `@layer` order (`@layer a` `!important` beats `@layer b` `!important`, and layered `!important` beats unlayered `!important`)
   - Inline style beats unlayered author rule, loses to author `!important`
   - Duplicate selector in same rule uses max matching specificity
2. **`css/css-nesting/` (5 tests):**
   - Basic `&` nesting (`.a { & .b { ... } }`)
   - Compound `&` nesting (`.a { &.b { ... } }`)
   - Implicit descendant nesting (`.a { .b { ... } }`)
   - Nested `@media` inside a style rule
   - Declarations appearing *after* a nested rule (`NestedDeclarations`)
3. **`css/selectors/` (12 tests):**
   - `:nth-child(2n+1)`, `:nth-child(even)`, `:nth-child(-n+3)`, `:nth-last-child(2)`
   - `:first-child`, `:last-child`, `:only-child`, `:first-of-type`, `:last-of-type`, `:nth-of-type(2n)`
   - `:empty` (empty vs non-empty content vs child element)
   - `:not(.a, .b)` selector list negation
   - `:is(#id, .cls)` takes maximum specificity of argument list (even when matching `.cls`!)
   - `:where(#id.cls)` has zero specificity
   - Adjacent (`+`) and general (`~`) sibling combinators chained with child (`>`)
   - Attribute selectors: `[a]`, `[a="x"]`, `[a~="x"]`, `[a|="en"]`, `[a^="pre"]`, `[a$="suf"]`, `[a*="mid"]`, case-insensitive `[a="x" i]`
4. **`css/mediaqueries/` & `css/css-conditional/` (5 tests):**
   - `@media (min-width: 1000px)` / `@media (width >= 1000px)` / `@media (500px <= width <= 1000px)`
   - `@media (orientation: portrait)` vs `(orientation: landscape)`
   - `@media not all and (min-width: 2000px)`
   - `@supports (display: grid)` vs `@supports (not-a-prop: 1)` vs `@supports not (not-a-prop: 1)`

### Roadmap Tests (`#[ignore = "Unlocked in Phase X"]`)
Include **12 clearly tagged `#[ignore]` WPT tests** that future phase agents will un-ignore as they implement each phase:
- `#[ignore = "Phase 3"]` — `css/css-variables/`: inheritance, override, nested fallback, cycle invalidation, `calc()` + `clamp()`.
- `#[ignore = "Phase 6B"]` — `css/css-pseudo/`: `::before` / `::after` `content`, `attr()`, `:first-child` isolation.
- `#[ignore = "Phase 6C"]` — `css/css-logical/`: `margin-inline`, `padding-inline-start` under `direction: rtl`, `text-align: start`.
- `#[ignore = "Phase 8"]` — `css/css-cascade/` (`inherit`, `initial`, `unset`, `revert`, `revert-layer`), `css/selectors/` (`:has()`), `css/css-properties-values-api/` (`@property` `inherits: false`).

---

## 3. Sub-Phase 7B: Standalone WPT Runner (`tools/j2v-wpt/`)

### Step 7B.1 — Workspace Exclusion & `tools/j2v-wpt/Cargo.toml`
1. In root `/workspace/j2v/Cargo.toml`, update line 22:
   ```toml
   exclude = ["apps/j2v-preview", "tools/j2v-wpt"]
   ```
2. Create `tools/j2v-wpt/Cargo.toml`:
   ```toml
   [package]
   name = "j2v-wpt"
   version = "0.1.0"
   edition = "2021"
   publish = false

   [dependencies]
   j2v-types = { path = "../../crates/j2v-types" }
   j2v-css = { path = "../../crates/j2v-css" }
   j2v-timeline = { path = "../../crates/j2v-timeline" }
   j2v-layout = { path = "../../crates/j2v-layout" }
   j2v-render = { path = "../../crates/j2v-render" }
   j2v-audio = { path = "../../crates/j2v-audio" }
   clap = { version = "4.5", features = ["derive"] }
   serde = { version = "1.0", features = ["derive"] }
   serde_json = "1.0"
   html5ever = "0.29"
   markup5ever_rcdom = "0.3"
   image = { version = "0.25", default-features = false, features = ["png"] }
   walkdir = "2"
   rayon = "1.10"
   ```
   *(If `html5ever 0.29` / `markup5ever_rcdom 0.3` have a minor version mismatch in crates.io, adjust to the matching compatible pair; because `tools/j2v-wpt` is excluded from root `Cargo.toml`, it has its own `tools/j2v-wpt/Cargo.lock` and never touches root `Cargo.lock`!)*

### Step 7B.2 — HTML5-to-J2V Adapter (`tools/j2v-wpt/src/html_to_j2v.rs`)
Implement `pub fn load_wpt_html(html_path: &Path, wpt_root: &Path) -> Result<WptDocument, String>`:
1. Parse HTML via `html5ever::parse_document(RcDom::default(), Default::default())`.
2. Extract metadata from `<head>`:
   - `<link rel="match" href="...">` → `match_refs: Vec<PathBuf>` (resolve relative to `html_path.parent()` or `wpt_root` if starting with `/`).
   - `<link rel="mismatch" href="...">` → `mismatch_refs: Vec<PathBuf>`.
   - `<meta name="fuzzy" content="maxDifference=0-2; totalPixels=0-100">` (and shorthand `"0-2;0-100"`) → `FuzzySpec { max_diff: u8, max_pixels: usize }`.
   - `<style>` text contents → push to `styles: Vec<String>`.
   - `<link rel="stylesheet" href="...">` → read local CSS file relative to `html_path.parent()` (or `wpt_root` for `/...` paths) and push to `styles`; skip remote `http(s)://` stylesheets cleanly.
3. Convert `<body>` into `Vec<j2v_types::Node>`:
   - Skip `<script>`, `<style>`, `<link>`, `<meta>`, `<title>`, `<head>`, comments.
   - Map HTML element tag name (lowercased), `id` attribute → `Node.id`, inline `style` attribute → parse via `j2v_types::parse_inline_style_str` (if Phase 3 isn't built yet, keep existing parser; once Phase 3 lands, `parse_inline_style_str` automatically captures `--*`/`var()`/`calc()`!), all other attributes → `Node.attrs`.
   - Text children:
     - If an element has a single non-whitespace text child and no element children, set `node.content = Some(collapsed_text)` (matching J2V's text-node convention).
     - If mixed element + text children, wrap non-empty text slices in synthetic `span` nodes (`tag: "span"`, `content: Some(...)`).
   - Preserve any `data-expected-*` / `data-offset-*` / `data-total-*` attributes in `Node.attrs` (and attach unique synthetic `id`s if missing so `ATT` mode can look up computed `kurbo::Rect` by node ID!).
4. Build `Project`:
   - `meta`: `width: 800`, `height: 600`, `fps: 30`, `background: "#ffffff"`, `root_color: Some(Color::BLACK)`, `root_font_size: Some(16.0)`.
   - Prepend a minimal HTML UA stylesheet (`body { margin: 8px; } p { margin-top: 16px; margin-bottom: 16px; }`) as `styles[0]` before author styles so WPT reftests match browser body margins!

### Step 7B.3 — Test Modes (`tools/j2v-wpt/src/runner.rs`)
1. **Mode Classification (`classify_test(doc, path)`):**
   - Path ends with `-crash.html` or `-crash.htm` → `TestKind::Crash`
   - `!doc.match_refs.is_empty() || !doc.mismatch_refs.is_empty()` → `TestKind::Reftest`
   - Any node in DOM carries `data-expected-width`, `data-expected-height`, `data-offset-x`, `data-offset-y`, `data-total-x`, or `data-total-y` → `TestKind::AttrLayout`
   - Otherwise skip as `Unsupported (JS-only testharness)` (tracked in summary count so pass-rate denominators are honest!).
2. **`REF` Execution:**
   - Render `test` and `ref` HTML at `t = 0.0` into `800x600` `RGBA8888` buffers via `j2v_render::render_project_frame` (reusing the exact pattern from `crates/j2v-render/tests/css_animation_render.rs`).
   - Compute per-channel max pixel difference across all `800 * 600` pixels:
     - Count `diff_pixels` where `max(|dr|, |dg|, |db|, |da|) > 0` and track `peak_diff`.
     - For `match`: pass iff `peak_diff <= fuzzy.max_diff && diff_pixels <= fuzzy.max_pixels`.
     - For `mismatch`: pass iff `diff_pixels > 0`.
   - On failure (if `--save-diffs` is enabled), write `test.png`, `ref.png`, and `diff.png` (highlighting differing pixels in magenta) into `.j2v/wpt-output/diffs/<sanitized_name>/`.
3. **`ATT` Execution:**
   - Run `apply_project_stylesheets` → `resolve_project` → `j2v_render::layout_bridge::compute_scene_layout`.
   - For every node with `data-expected-*` / `data-offset-*` / `data-total-*`, look up its `kurbo::Rect` (and parent's `Rect` for `data-offset-x/y`) and assert `|actual - expected| <= 1.0`.
4. **`CRA` Execution:**
   - Wrap parse + cascade + resolve + layout + single-frame render in `std::panic::catch_unwind`; pass iff it completes without panicking.

### Step 7B.4 — Baseline Regression Guard (`tools/j2v-wpt/src/report.rs`)
- Emit JSON report:
  ```json
  {
    "summary": { "total": 100, "pass": 62, "fail": 38, "skip": 12, "pass_rate": 0.62 },
    "by_suite": { "css/css-flexbox": { "pass": 40, "fail": 10 } },
    "results": { "css/css-flexbox/foo.html": "PASS" }
  }
  ```
- `--check-baseline <path>`: compares current `results` against baseline; prints newly passing tests (`+N IMPROVED`) and newly failing tests (`-M REGRESSED`), and exits with code `1` if `M > 0`!

### Step 7B.5 — Offline Bundled Fixtures (`tools/j2v-wpt/fixtures/`)
Add 6 self-contained fixture files so the runner is unit-tested offline without cloning WPT:
- `fixtures/ref/cascade-layer-test.html` + `cascade-layer-ref.html` (`<link rel="match">`)
- `fixtures/ref/selector-nth-test.html` + `selector-nth-ref.html` (`<link rel="match">`)
- `fixtures/att/flex-row-layout.html` (`data-expected-width`, `data-expected-height`, `data-offset-x`)
- `fixtures/cra/malformed-css-crash.html` (garbage CSS, deep nesting, unclosed braces)

---

## 4. Running Against a Real WPT Checkout (Optional Local Workflow)

```bash
# One-time shallow clone outside /workspace/j2v (never commit WPT into j2v!)
git clone --depth 1 --filter=blob:none --sparse https://github.com/web-platform-tests/wpt.git /tmp/wpt
git -C /tmp/wpt sparse-checkout set \
  css/css-cascade css/selectors css/css-nesting css/css-variables \
  css/css-values css/css-flexbox css/css-grid css/css-pseudo \
  css/css-logical css/css-animations css/mediaqueries

# Run J2V WPT runner and save output strictly in .j2v/
cargo run --release --manifest-path tools/j2v-wpt/Cargo.toml -- \
  --wpt-dir /tmp/wpt \
  --filter "css/css-flexbox" \
  --out-dir .j2v/wpt-output
```

---

## 5. Verification Gate (Must Pass Before Continuing to Phase 3)

```bash
# Confirm root Cargo.lock was NOT modified by tools/j2v-wpt
cargo check --workspace --locked
cargo test -p j2v-css --test wpt_conformance
cargo test --manifest-path tools/j2v-wpt/Cargo.toml
cargo run --manifest-path tools/j2v-wpt/Cargo.toml -- \
  --wpt-dir tools/j2v-wpt/fixtures \
  --out-dir .j2v/wpt-output \
  --check-baseline tools/j2v-wpt/baseline.json
python3 scripts/check-docs.py
```
