# J2V HTML Page-Building Conformance — Master Plan

**Goal:** Upgrade J2V's HTML tag support from **31 `✅` · 50 `⚠️` · 23 `❌`** (104 page-building tags in [`docs/plans/html-checklist.md`](../html-checklist.md)) to **90 `✅` · 0 `⚠️` · 14 explicitly excluded `❌`** — giving every visual and video-creation HTML tag real UA stylesheet defaults, Inline Formatting Context (IFC) support, semantic attributes, Skia rendering, validator acceptance (`KNOWN_TAGS`), and deterministic visual tests, while explicitly excluding interactive-only, scripted, embedded-browsing, ruby, and bleeding-edge draft elements.

---

## 1. Baseline Snapshot (Verified at `18174ff`)

- **HTML Checklist (§0–§9, 104 tags):** `31 ✅` supported · `50 ⚠️` generic fallback (validator warns, UA semantics/attrs ignored) · `23 ❌` not rendered.
- **Current Engine Tag Registries:**
  - `KNOWN_TAGS` (`crates/j2v-types/src/validator/fuzzy.rs`): 59 tags (`31` HTML + `28` J2V-only).
  - `ua_text_defaults` (`crates/j2v-types/src/style.rs`): covers only `h1`–`h6`, `th`, `caption`, `strong`/`b`, `em`/`i`.
  - `INLINE_TAGS` (`crates/j2v-render/src/layout_bridge.rs`): 15 tags (`span`, `strong`, `b`, `em`, `i`, `u`, `s`, `code`, `kbd`, `mark`, `small`, `sub`, `sup`, `a`, `label`) — of which 12 are NOT yet in `KNOWN_TAGS` and most lack UA styling.
- **Existing `✅` Tags Needing Semantic Upgrades:** `<hr>` (no default rule height/stroke), `<ol>`/`<ul>`/`<li>` (missing `<ol start>`, `<ol reversed>` child-count seeding, `<ol type>`, `<li value>`, default list indentation), `<row>`/`<grid>` (J2V-only ergonomic defaults).

---

## 2. Exact Partition of the 73 Non-`✅` HTML Tags (59 In-Scope vs. 14 Excluded)

### A. In-Scope Visual & Video-Creation HTML Tags (59 Promoted Tags)

| Phase | Domain | Count | Tags Promoted (`⚠️`/`❌` → `✅`) |
| :--- | :--- | ---: | :--- |
| **Phase 1** | CSS Audit Fixes + Sectioning Landmarks & Block Text Content | 19 | `body`, `header`, `footer`, `main`, `section`, `article`, `aside`, `nav`, `hgroup`, `search`, `address`, `blockquote`, `figure`, `figcaption`, `dl`, `dt`, `dd`, `pre`, `menu` *(+ `<hr>`, `<ol>`/`<ul>`/`<li>` HTML attrs & UA defaults)* |
| **Phase 2** | Inline Text Semantics, IFC Breaks & Demarcating Edits | 25 | `a`, `abbr`, `b`, `bdi`, `bdo`, `br`, `cite`, `code`, `data`, `dfn`, `i`, `kbd`, `mark`, `q`, `s`, `samp`, `small`, `sub`, `sup`, `time`, `u`, `var`, `wbr`, `del`, `ins` |
| **Phase 3** | Static UI Chrome, Disclosure, Dialog & Gauges | 9 | `label`, `button`, `fieldset`, `legend`, `form`, `meter`, `details`, `summary`, `dialog` |
| **Phase 4** | Static Form-Control Visual Mockups (Video Demos & Explainers) | 6 | `input`, `textarea`, `select`, `option`, `optgroup`, `output` |
| **Total** | | **59** | **31 existing + 59 promoted = 90 `✅` supported** |

### B. Explicitly Excluded Tags (14 Tags — Do NOT Implement)

These 14 tags remain `❌` in `docs/plans/html-checklist.md` with an explicit `excluded (html-conformance §2B)` note:

1. **Ruby / East Asian Annotations (3):** `<ruby>`, `<rt>`, `<rp>` — paired with CSS `ruby-*` exclusion in [`css-visual-conformance/README.md`](../css-visual-conformance/README.md) §2B.
2. **Pointer Image Maps (2):** `<map>`, `<area>` — interactive hit-testing regions with no visual output in rendered video.
3. **Media Player Subtitle Tracks (1):** `<track>` — browser `<video>` player track metadata; J2V uses `<captions>` + timeline word-sync.
4. **Embedded Browsing Contexts & External Plugins (5):** `<iframe>`, `<embed>`, `<object>`, `<picture>`, `<source>` — no nested browser or plugin runtime; J2V authors place `<img>`, `<video>`, `<svg>`, or `<shader>` directly per scene.
5. **Scripted Imperative Canvas (1):** `<canvas>` — requires imperative JS Canvas2D/WebGL runtime; J2V uses `<svg>`, `<shape>`, `<shader>`, `<3d>`.
6. **Bleeding-Edge Draft / Interactive Autocomplete Children (2):** `<datalist>`, `<selectedcontent>` — browser autocomplete popups and customizable-`<select>` draft child elements.

*(Exact sum check: `31 existing ✅ + 59 promoted + 14 excluded = 104` page-building tags in `docs/plans/html-checklist.md`.)*

---

## 3. Phase Schedule (Execute Strictly in Order)

| Phase | Document | Scope | Primary Crates | Status |
| :--- | :--- | :--- | :--- | :---: |
| **Phase 1** | [`phase-1.md`](./phase-1.md) | Carryover CSS audit polish (`column-*` animatable flag, IFC text props, `column-span` rule clipping) + 19 sectioning/block HTML tags + `<hr>` UA rule + `<ol start/reversed/type>` & `<li value>` | `j2v-types`, `j2v-css`, `j2v-animation`, `j2v-layout`, `j2v-render` | [ ] |
| **Phase 2** | [`phase-2.md`](./phase-2.md) | 25 inline semantic & edit HTML tags (`<b>`, `<i>`, `<u>`, `<s>`, `<code>`, `<kbd>`, `<samp>`, `<mark>`, `<small>`, `<sub>`, `<sup>`, `<q>`, `<a>`, `<abbr>`, `<bdo dir>`, `<del>`, `<ins>`, `<br>`, `<wbr>`, etc.) unified across `ua_text_defaults`, `INLINE_TAGS` IFC, standalone painter, and `KNOWN_TAGS` | `j2v-types`, `j2v-css`, `j2v-render` | [ ] |
| **Phase 3** | [`phase-3.md`](./phase-3.md) | 9 visual UI chrome, gauge, disclosure & modal tags (`<label>`, `<button>`, `<fieldset>`/`<legend>` border cutout, `<form>`, `<meter>` Skia gauge, `<details open>`/`<summary>` triangle toggle, `<dialog open>`) | `j2v-types`, `j2v-css`, `j2v-layout`, `j2v-render` | [ ] |
| **Phase 4** | [`phase-4.md`](./phase-4.md) | 6 static form-control visual mockup tags (`<input>` text/password/checkbox/radio/range/color/button/submit, `<textarea>`, `<select>` + `<option>`/`<optgroup>`, `<output>`) rendered cleanly in Skia from `attrs` for SaaS/tutorial videos | `j2v-types`, `j2v-layout`, `j2v-render` | [ ] |
| **Phase 5** | [`phase-5.md`](./phase-5.md) | Skia pixel regression suite (`html_visual_conformance.rs`), `tools/j2v-wpt` HTML fixtures, `html-checklist.md` & `docs/reference/nodes/` & `docs/agent/` sync, `j2v skill install`, and full `scripts/selfcheck.sh` | `crates/j2v-render/tests/`, `tools/j2v-wpt/`, `docs/`, `skills/` | [ ] |

---

## 4. Non-Negotiable Engineering Invariants (Every Phase)

1. **Zero Backward-Compatibility Regressions on `examples/*.json`:**
   - Existing scenes use `<div>`, `<p>`, `<ul>`, `<ol>`, `<li>`, `<hr>`, `<row>`, `<grid>`, `<button>` with explicit styles. Every UA default MUST apply **only** when the corresponding author `Style` property is `None` (lowest cascade layer, below theme and author rules!).
2. **Zero New External Crates (`Cargo.lock` Locked):**
   - Verify `cargo check --workspace --locked` (or per-crate `--locked`) after every phase.
3. **Zero Panics / `unsafe` in Non-Test Library Code (`AGENTS.md` §3):**
   - No `unwrap()`, `expect()`, `panic!()`, `todo!()`, or `unsafe` outside `#[cfg(test)]`.
4. **Zero-Allocation Render Hot Path & Thread Safety:**
   - Do not clone `Node`/`Style`/`attrs` unconditionally in `crates/j2v-render/src/painter.rs`.
   - Hold `crate::fonts::font_lock()` around any new `SkParagraph` or typeface creation.
5. **Single Source of Truth for Tag Registries:**
   - Every promoted tag MUST be added to `KNOWN_TAGS` (`crates/j2v-types/src/validator/fuzzy.rs`), categorized in `crates/j2v-types/src/schema_spec.rs`, and covered by validator + rendering tests.
6. **Pre-Build Doc Integrity Gate:**
   - Run `python3 scripts/check-docs.py` before every commit touching Markdown files.
