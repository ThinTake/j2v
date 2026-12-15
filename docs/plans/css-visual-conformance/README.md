# J2V Visual CSS Conformance & Pending Properties — Master Plan

**Goal:**
1. **Fix all real visual / standard-CSS bugs** across J2V's **223 existing implemented CSS properties** (`j2v-types`, `j2v-css`, `j2v-animation`, `j2v-layout`, `j2v-render`), separating genuine bugs from bleeding-edge browser drafts currently mixed into `wpt_xfail.json` (`engine_bug`).
2. **Implement all 69 pending visual & video-creation CSS properties** from `docs/plans/css-checklist.md` §0–§16 (end-to-end: AST `Style` fields, CSS parser/cascade, computed-style resolution, layout/Skia painter, `@keyframes` interpolation, validator `KNOWN_CSS_PROPERTIES`, and automatic WPT activation via the `PROMOTE_ROADMAP_PROPERTY` ratchet).
3. **Explicitly exclude all 126 bleeding-edge / browser-draft, interactive-only, legacy, and non-visual properties** so engineering effort stays focused 100% on deterministic video creation.

---

## 1. Baseline Snapshot (Verified at `c2e4d10`)

- **WPT Tier-1 (`implemented`, 223 properties):** `8,341` extracted cases (`7,798` CSS + `543` interpolation) → `5,862` passing, `2,479` xfail:
  - `engine_bug`: **1,467** (`1,422` in `j2v-css` + `45` in `j2v-animation`) — of which **~382** are actually bleeding-edge/browser-draft WPT cases (`random()`, `random-item()`, `sibling-index()`, `shape()`, `anchor-size()`, `display: run-in`/`ruby-*`/`grid-lanes`, `contrast-color()`, `alpha(from ...)`, `container-type: scroll-state`/`anchored`, `flex-wrap: balance`, `url()` request modifiers, `cross-fade()`, `image-set()`). Reclassifying those in Phase 1 leaves **~1,085 real standard-CSS bugs**.
  - `serializer_gap`: **271** (mostly `grid-template-columns`/`rows` canonicalization).
  - `intentional_scope`: **647** (Oklab vs sRGB color midpoints, overshoot `at < 0 || at > 1`, etc.).
  - `unsupported_syntax`: **94**.
- **WPT Tier-2 (`roadmap`, 195 `❌` properties in `css-checklist.md` §0–§16):** `158` properties already have `4,649` locked WPT vectors ready to auto-activate the moment each property enters `KNOWN_CSS_PROPERTIES` (`PROMOTE_ROADMAP_PROPERTY` ratchet).

---

## 2. Exact Partition of Pending (`❌`) Properties (69 In-Scope vs. 126 Excluded = 195 Total)

### A. In-Scope Visual & Video-Creation Properties (69 Properties — Stable W3C / Baseline)

Every property below is cross-browser stable (Baseline) and directly enhances visual composition, typography, motion graphics, masking, or editorial video layouts:

| Phase | Domain | Count | Properties |
| :--- | :--- | ---: | :--- |
| **Phase 4** | Layout Shorthands, Logical Overflow, Pixel Sampling & Tables | 12 | `flex-flow`, `place-content`, `place-items`, `place-self`, `grid`, `grid-template`, `overflow-inline`, `overflow-block`, `container`, `word-wrap`, `image-rendering`, `empty-cells` |
| **Phase 5** | Individual Transforms & CSS Motion Path | 10 | `translate`, `scale`, `rotate`, `transform-box`, `offset`, `offset-path`, `offset-distance`, `offset-rotate`, `offset-anchor`, `offset-position` |
| **Phase 6** | Visual Typography, Variable Fonts & Kinetic Text Decoration | 19 | `font`, `font-stretch`, `font-width`, `font-kerning`, `font-variant`, `font-variant-caps`, `font-variant-ligatures`, `font-variation-settings`, `text-indent`, `text-align-last`, `text-decoration-line`, `text-underline-offset`, `text-underline-position`, `text-decoration-skip-ink`, `text-wrap-mode`, `text-wrap-style`, `white-space-collapse`, `tab-size`, `-webkit-text-fill-color` |
| **Phase 7** | Rich Backgrounds, Nine-Patch Borders & Composited Masks | 13 | `background-origin`, `background-position-x`, `background-position-y`, `border-image`, `border-image-source`, `border-image-slice`, `border-image-width`, `border-image-outset`, `border-image-repeat`, `mask-clip`, `mask-origin`, `mask-mode`, `mask-composite` |
| **Phase 8** | Editorial Lists, Counters & Multi-Column Layouts | 15 | `list-style`, `list-style-type`, `list-style-position`, `list-style-image`, `counter-reset`, `counter-increment`, `counter-set`, `columns`, `column-count`, `column-width`, `column-rule`, `column-rule-width`, `column-rule-style`, `column-rule-color`, `column-span` |
| **Total** | | **69** | *(+ upgrades to existing `⚠️` partial properties: `object-fit: scale-down`, `content: counter()`, `display`, `transform-style`, `text-wrap`)* |

### B. Explicitly Excluded Properties (126 Properties — Do NOT Implement)

Keep these in `unimplemented_properties` (if present in WPT vectors) and out of engine scope:

1. **Bleeding-Edge / Browser Drafts (78 properties — Level 4/5 drafts, unstable or single-engine):**
   - **CSS Anchor Positioning (8):** `anchor-name`, `anchor-scope`, `position-anchor`, `position-area`, `position-try`, `position-try-fallbacks`, `position-try-order`, `position-visibility`.
   - **CSS Borders 4 Corner Shapes (17):** `corner-shape`, `corner-top-shape`, `corner-right-shape`, `corner-bottom-shape`, `corner-left-shape`, `corner-top-left-shape`, `corner-top-right-shape`, `corner-bottom-right-shape`, `corner-bottom-left-shape`, `corner-block-start-shape`, `corner-block-end-shape`, `corner-inline-start-shape`, `corner-inline-end-shape`, `corner-start-start-shape`, `corner-start-end-shape`, `corner-end-start-shape`, `corner-end-end-shape`.
   - **CSS Box/Overflow/Images 4 Drafts (3):** `margin-trim`, `overflow-clip-margin`, `object-view-box`.
   - **CSS Masking 1/2 Unshipped Mask Border (7):** `mask-border`, `mask-border-mode`, `mask-border-outset`, `mask-border-repeat`, `mask-border-slice`, `mask-border-source`, `mask-border-width`.
   - **CSS Inline 3 / Multi-Col 2 Drafts (8):** `text-box`, `text-box-edge`, `text-box-trim`, `initial-letter`, `line-height-step`, `column-wrap`, `column-height`, `column-fill`.
   - **CSS Text 4 / CJK / Ruby / Vertical Writing / Hyphenation (22):** `text-autospace`, `text-spacing-trim`, `text-justify`, `text-decoration-skip`, `text-emphasis`, `text-emphasis-color`, `text-emphasis-position`, `text-emphasis-style`, `hanging-punctuation`, `hyphens`, `hyphenate-character`, `hyphenate-limit-chars`, `hyphenate-limit-lines`, `line-break`, `quotes`, `unicode-bidi`, `ruby-align`, `ruby-overhang`, `ruby-position`, `writing-mode`, `text-orientation`, `text-combine-upright`.
   - **CSS Fonts 4/5 Niche / Draft Properties (13):** `font-palette`, `font-language-override`, `font-size-adjust`, `font-optical-sizing`, `font-synthesis`, `font-synthesis-position`, `font-synthesis-small-caps`, `font-synthesis-style`, `font-synthesis-weight`, `font-variant-alternates`, `font-variant-east-asian`, `font-variant-emoji`, `font-variant-position`.
2. **Interactive / Browser Runtime / Float-Dependent / Non-Video Properties (23 properties):**
   - **CSS Transitions (6):** `transition`, `transition-behavior`, `transition-delay`, `transition-duration`, `transition-property`, `transition-timing-function` (J2V is stateless `frame = f(t)`; use `@keyframes` and scene/node transitions).
   - **Browser Lazy-Scroll / Layout Containment Hints (7):** `contain`, `content-visibility`, `contain-intrinsic-size`, `contain-intrinsic-width`, `contain-intrinsic-height`, `contain-intrinsic-inline-size`, `contain-intrinsic-block-size`.
   - **Float Layout & Float-Dependent Shapes (6):** `float`, `clear`, `box-decoration-break`, `shape-outside`, `shape-margin`, `shape-image-threshold`.
   - **Browser/Mobile Raster Hints (4):** `text-rendering`, `text-size-adjust`, `image-orientation`, `image-resolution`.
3. **Deprecated / Legacy / Non-Standard Vendor / SVG-Only (25 properties):**
   - **2009 Legacy Flexbox (8):** `box-align`, `box-direction`, `box-flex`, `box-flex-group`, `box-lines`, `box-ordinal-group`, `box-orient`, `box-pack`.
   - **Legacy / Non-Standard Vendor (13):** `clip`, `font-smooth`, `box-reflect`, `-webkit-box-reflect`, `-webkit-border-before`, `-webkit-mask-box-image`, `-webkit-mask-composite`, `-webkit-mask-position-x`, `-webkit-mask-position-y`, `-webkit-mask-repeat-x`, `-webkit-mask-repeat-y`, `background-repeat-x`, `background-repeat-y`.
   - **SVG-Only Marker Presentation Attributes (4):** `marker`, `marker-start`, `marker-mid`, `marker-end`.

*(Verify exact sum: `69 in-scope + 126 excluded = 195` total `❌` properties in `docs/plans/css-checklist.md` §0–§16.)*

---

## 3. Phase Schedule (Execute Strictly in Order)

| Phase | Document | Scope | Primary Crates | Status |
| :--- | :--- | :--- | :--- | :---: |
| **Phase 1** | [`phase-1.md`](./phase-1.md) | Bleeding-edge/draft `wpt_xfail.json` triage + Existing Bug Fixes: Box Model, Sizing, Positioning, Flex/Grid, Alignment & Display (`border-radius`, `aspect-ratio`, `flex`, `left/top/right/bottom`, `z-index`, `grid-auto-*`, `align-*`/`justify-*`, `outline-style`, `object-fit: scale-down`, `grid-template-*` serializer) | `j2v-types`, `j2v-css`, `j2v-layout`, `j2v-render` | [x] |
| **Phase 2** | [`phase-2.md`](./phase-2.md) | Existing Bug Fixes: Backgrounds, Colors, Masks, Clip-Path & Origins (`background-color: currentcolor`, `background-clip` lists, `background-repeat`/`mask-repeat` 2-value `space`/`round`, `background-size`/`mask-size`, `object-position`/`mask-position`/`transform-origin`/`perspective-origin`, standard `clip-path` + `calc()`, `gradient-position`, standard `color` validation) | `j2v-types`, `j2v-css`, `j2v-render` | [x] |
| **Phase 3** | [`phase-3.md`](./phase-3.md) | Existing Bug Fixes: Typography (`font-family`, `font-style: oblique`, `font-weight`, `font-size`, `font-feature-settings`, `font-variant-numeric`, `line-height`, `text-wrap`, `text-decoration`, `line-clamp`, `vertical-align`, `baseline-shift`, `content`) + `@keyframes` Animation Interpolation (`filter`/`backdrop-filter`, `transform` pairwise, `background-size`, `text-decoration-thickness`, `box-shadow`, `clip-path`) | `j2v-types`, `j2v-css`, `j2v-animation`, `j2v-render` | [x] |
| **Phase 4** | [`phase-4.md`](./phase-4.md) | Pending Visual Properties Batch 1 (12 props): `flex-flow`, `place-content`/`items`/`self`, `grid`, `grid-template`, `overflow-inline`/`block`, `container`, `word-wrap`, `image-rendering`, `empty-cells` | `j2v-types`, `j2v-css`, `j2v-render` | [x] |
| **Phase 5** | [`phase-5.md`](./phase-5.md) | Pending Visual Properties Batch 2 (10 props): Individual transforms (`translate`, `scale`, `rotate`, `transform-box`) + CSS Motion Path (`offset`, `offset-path`, `offset-distance`, `offset-rotate`, `offset-anchor`, `offset-position`) with `@keyframes` animation & Skia painting | `j2v-types`, `j2v-css`, `j2v-animation`, `j2v-render` | [ ] |
| **Phase 6** | [`phase-6.md`](./phase-6.md) | Pending Visual Properties Batch 3 (19 props): `font`, `font-stretch`/`width`, `font-kerning`, `font-variant`/`caps`/`ligatures`, `font-variation-settings`, `text-indent`, `text-align-last`, `text-decoration-line`, `text-underline-offset`/`position`, `text-decoration-skip-ink`, `text-wrap-mode`/`style`, `white-space-collapse`, `tab-size`, `-webkit-text-fill-color` | `j2v-types`, `j2v-css`, `j2v-animation`, `j2v-render` | [ ] |
| **Phase 7** | [`phase-7.md`](./phase-7.md) | Pending Visual Properties Batch 4 (13 props): `background-origin`, `background-position-x`/`y`, `border-image` (+ 5 longhands), `mask-clip`, `mask-origin`, `mask-mode`, `mask-composite` | `j2v-types`, `j2v-css`, `j2v-animation`, `j2v-render` | [ ] |
| **Phase 8** | [`phase-8.md`](./phase-8.md) | Pending Visual Properties Batch 5 (15 props): Editorial lists (`list-style`, `list-style-type`/`position`/`image`), CSS counters (`counter-reset`/`increment`/`set` + `content: counter()`), and multi-column layouts (`columns`, `column-count`/`width`, `column-rule*`, `column-span`) | `j2v-types`, `j2v-css`, `j2v-layout`, `j2v-render` | [ ] |
| **Phase 9** | [`phase-9.md`](./phase-9.md) | Final Conformance Verification, Visual Regression Tests (`j2v-render` + `tools/j2v-wpt`), `COVERAGE_REPORT.md` & `css-checklist.md` Sync, Docs/Skills Update & `scripts/selfcheck.sh` | `docs/`, `skills/`, `crates/j2v-render/tests/`, `tools/j2v-wpt/` | [ ] |

---

## 4. Non-Negotiable Engineering Invariants (Every Phase)

1. **Every New Property Must Actually Render (Not Parse-Only):**
   - A pending property is only marked `✅` and added to `KNOWN_CSS_PROPERTIES` once it is wired end-to-end: `Style` field (or shorthand expansion) → `for_each_style_field!` / `_assert_all_style_fields_listed` → `style_string.rs` / `j2v-css` → `computed.rs` → `j2v-layout` / `j2v-render` (and `j2v-animation` if animatable) → `serializer.rs` → promoted out of `unimplemented_properties`.
2. **Read-Only WPT Vectors (`wpt_vectors/*.json`):**
   - Never hand-edit `crates/j2v-css/tests/wpt_vectors/*.json` or `crates/j2v-animation/tests/wpt_vectors/*.json`.
   - Verify `git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/` after every phase.
   - Do not weaken `serializer.rs` tolerances or `#[should_panic]` canary tests.
3. **Zero New External Crates (`Cargo.lock` Locked):**
   - Verify `cargo check --workspace --locked` (or per-crate `--locked` where system ALSA/Skia libs are absent) after every phase.
4. **Zero Panics / `unsafe` in Non-Test Library Code (`AGENTS.md` §3):**
   - No `unwrap()`, `expect()`, `panic!()`, `todo!()`, or `unsafe` outside `#[cfg(test)]`.
   - Zero allocations or CSS string parsing inside `crates/j2v-render/src/painter.rs` hot loops; parse/resolve at load/computed time or cache per key.
5. **Preserve Serde & Example Compatibility:**
   - All new `Style` fields MUST use `#[serde(default, skip_serializing_if = "Option::is_none")]` and `camelCase` naming (with kebab-case aliases where needed) so existing JSON projects and `examples/*.json` stay 100% compatible.
6. **Pre-Build Doc Gate:**
   - Run `python3 scripts/check-docs.py` before every commit touching Markdown files.
