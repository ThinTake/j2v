# Phase 2: Inline Text Semantics, IFC Line Breaks & Demarcating Edits (25 Promoted Tags)

**Prerequisites:** Phase 1 complete and green.  
**Goal:** Promote all **23** in-scope inline text semantic tags (§2, including `<br>` and `<wbr>`) and **2** edit demarcation tags (§6: `<del>`, `<ins>`) to `✅`, unifying UA defaults across **both** Inline Formatting Context (IFC) shared `SkParagraph` runs AND standalone text nodes.

---

## 1. Tags Promoted in Phase 2 (25 Total)

| Group | Tags (Count) | Exact UA Defaults & Visual Semantics |
| :--- | :--- | :--- |
| **Emphasis & Weight** | `b`, `i`, `cite`, `dfn`, `var` (5) | `<b>`: `font-weight: 700`. `<i>`, `<cite>`, `<dfn>`, `<var>`: `font-style: italic`. |
| **Code & Monospace** | `code`, `kbd`, `samp` (3) | `font-family: monospace`. For `<kbd>`, optional subtle UA keycap treatment only if appropriate — or keep pure UA `monospace` so author CSS styles cleanly without fighting unexpected borders! *(Recommended: pure HTML UA `font-family: monospace` for all three, matching browsers.)* |
| **Text Decoration & Highlight** | `u`, `s`, `del`, `ins`, `mark`, `a`, `abbr` (7) | `<u>`, `<ins>`: `text-decoration-line: underline`. `<s>`, `<del>`: `text-decoration-line: line-through`. `<mark>`: `background-color: #ffff00`, `color: #000000` (yellow highlighter!). `<a>`: `color: #0000ee`, `text-decoration-line: underline` (visual link styling; `href` non-interactive). `<abbr>`: `text-decoration-line: underline` + `text-decoration-style: dotted` when `attrs.title` is present. |
| **Sizing & Baseline** | `small`, `sub`, `sup` (3) | `<small>`: `font-size: 0.833em`. `<sub>`: `font-size: 0.833em`, `baseline-shift: -0.33em` (works BOTH inside IFC runs AND standalone!). `<sup>`: `font-size: 0.833em`, `baseline-shift: +0.33em` (works BOTH inside IFC runs AND standalone!). |
| **Quotations & Bidi** | `q`, `bdi`, `bdo`, `time`, `data` (5) | `<q>`: wrap rendered inline text with typographic `“` / `”` (or nested `‘` / `’` inside an outer `<q>`) when `content` is non-empty and author hasn't suppressed `::before`/`::after` quotes. `<bdo>`: read `attrs.dir` (`"ltr"` \| `"rtl"`) and set `style.direction` when unset (and emit Unicode RLO/LRO override `\u{202E}`/`\u{202D}` + PDF `\u{202C}` around text so SkParagraph visually reverses bidi text!). `<bdi>`: wrap in Unicode FSI `\u{2068}` + PDI `\u{2069}` for clean bidi isolation. `<time>` / `<data>`: inline semantic text passthrough. |
| **Line-Break Void Nodes** | `br`, `wbr` (2) | **`<br>` (`❌` → `✅`):** Inside IFC runs (`build_inline_run_items` in `layout_bridge.rs`), emit an `InlineRunItem::TextSpan` containing `"\n"` (hard line break in `SkParagraph`!). As a standalone block child, lay out with `height: line_height` (1 empty line). **`<wbr>` (`❌` → `✅`):** Inside IFC runs, emit `"\u{200B}"` (zero-width space soft break opportunity in HarfBuzz/SkParagraph!). |

---

## 2. Architectural Unification (Zero Duplicate Tag Lists)

1. **Expand `UaTextDefaults` (`crates/j2v-types/src/style.rs`):**
   Extend `UaTextDefaults` cleanly with optional UA defaults for:
   - `font_family: Option<&'static str>` (`"monospace"` for `code`/`kbd`/`samp`/`pre`)
   - `text_decoration_line: Option<TextDecorationLine>` (`underline` for `u`/`ins`/`a`/`abbr[title]`, `line-through` for `s`/`del`)
   - `text_decoration_style: Option<TextDecorationStyle>` (`dotted` for `abbr[title]`)
   - `color: Option<Color>` (`#000000` for `mark`, `#0000ee` for `a`)
   - `background_color: Option<Color>` (`#ffff00` for `mark`)
   - `baseline_shift_em: Option<f32>` (`-0.33` for `sub`, `+0.33` for `sup`)
   Apply these in `crates/j2v-types/src/computed.rs` ONLY when the corresponding field is `None` (author styles & CSS cascade always override!).
2. **Unify `INLINE_TAGS` (`crates/j2v-render/src/layout_bridge.rs`):**
   Include all 28 inline HTML tags:
   `span`, `strong`, `b`, `em`, `i`, `u`, `s`, `code`, `kbd`, `samp`, `mark`, `small`, `sub`, `sup`, `a`, `abbr`, `cite`, `dfn`, `var`, `q`, `time`, `data`, `bdi`, `bdo`, `del`, `ins`, `br`, `wbr`, `label`.
3. **Update `build_inline_run_items` (`layout_bridge.rs`) & `create_inline_paragraph` (`text.rs`):**
   - Handle `<br>` → `"\n"`, `<wbr>` → `"\u{200B}"`, `<q>` → opening/closing quotes, `<bdo dir="rtl|ltr">` → `\u{202E}`/`\u{202D}`..`\u{202C}`, `<bdi>` → `\u{2068}`..`\u{2069}`.
   - Handle nested inline children recursively (e.g. `<p>See <a href="#"><b>bold link</b></a><br/>next</p>`) so nested inline spans inherit parent inline styles cleanly!
4. **Update `KNOWN_TAGS` (`fuzzy.rs`) & `schema_spec.rs` & `painter.rs`:**
   - Register all 25 tags in `KNOWN_TAGS` and in `painter.rs`'s text content match arm (for standalone rendering with `content` or `attrs.text`).

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template --locked
cargo check -p j2v-render --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests verifying:
  - `ua_text_defaults` for `code`, `mark`, `small`, `sub`, `sup`, `u`, `s`, `del`, `ins`, `a`, `cite`, `var`.
  - Author styles override every UA default (e.g., `<mark style="background-color: cyan; color: white">`).
  - IFC `build_inline_run_items` emits `\n` for `<br>`, `\u{200B}` for `<wbr>`, quotes for `<q>`, and bidi controls for `<bdo dir="rtl">`.
