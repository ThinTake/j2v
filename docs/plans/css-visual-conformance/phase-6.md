# Phase 6: Pending Visual Properties Batch 3 — Visual Typography, Variable Fonts & Kinetic Text Decoration (19 Properties)

**Prerequisites:** Phase 5 complete and green.  
**Goal:** Implement the 19 Baseline typography, variable-font, and kinetic text-decoration properties end-to-end across `j2v-types`, `j2v-css`, `j2v-animation`, and `j2v-render` (`SkParagraph` / HarfBuzz / Skia Typeface), activating **440+ pre-imported WPT vectors**.

---

## 1. Properties Implemented in Phase 6 (19 Total)

| Group | Properties (Count) | Pre-Imported WPT Vectors | Rendering Implementation in `j2v-render/src/text.rs` |
| :--- | :--- | ---: | :--- |
| **Font Shorthand & Width** | `font`, `font-stretch`, `font-width` (3) | 18 CSS + 10 interp | `font` shorthand decomposes `[style] [variant] [weight] [stretch] size[/line-height] family` (resetting omitted sub-properties to initial!). `font-stretch` (and CSS Fonts 4 alias `font-width`: `ultra-condensed`..`ultra-expanded` or `50%..200%`) maps directly to Skia `FontStyle::width()` (`skia_safe::font_style::Width`). |
| **OpenType Features & Variable Fonts** | `font-kerning`, `font-variant`, `font-variant-caps`, `font-variant-ligatures`, `font-variation-settings` (5) | 174 CSS | `font-kerning` (`auto`/`normal`/`none`) → HarfBuzz `"kern"` feature. `font-variant-caps` (`small-caps`/`all-small-caps`/`petite-caps`/`titling-caps`/`unicase`) → `"smcp"`/`"c2sc"`/`"pcap"`/`"titl"`/`"unic"` tags. `font-variant-ligatures` → `"liga"`/`"clig"`/`"dlig"`/`"hlig"`/`"calt"` tags. `font-variant` shorthand expands into `font-variant-ligatures` + `font-variant-caps` + `font-variant-numeric`. `font-variation-settings` (`"wght" 750, "wdth" 110`) → Skia `Typeface::clone_with_arguments` (cached by typeface + axes, holding `fonts::font_lock()`, zero per-frame allocations!). |
| **Paragraph Indentation & Alignment** | `text-indent`, `text-align-last`, `tab-size` (3) | 74 CSS + 15 interp | `text-indent` (`<length-percentage>`): insert a leading inline placeholder or first-line offset in `SkParagraph` (and `j2v-layout` text measurement). `text-align-last`: align final line when paragraph has >1 line (or single-line fallback). `tab-size` (`<number>` or `<length>`, inherited): expand `\t` tabs to `N` spaces / width before shaping in `text.rs`. |
| **Kinetic Text Decoration** | `text-decoration-line`, `text-underline-offset`, `text-underline-position`, `text-decoration-skip-ink` (4) | 178 CSS + 20 interp | `text-decoration-line` (`none` \| `[underline \|\| overline \|\| line-through]`, multi-flag!) unifies with `text-decoration` shorthand. `text-underline-offset` (`auto` \| `<length-percentage>`, animatable in `@keyframes`!) & `text-underline-position` (`auto` \| `from-font` \| `under` \| `left` \| `right`) control custom underline vertical offset in `text.rs` (draw crisp custom decoration stroke when non-default offset/position is set!). `text-decoration-skip-ink` (`auto` \| `none` \| `all`) toggles ink-skipping behavior. |
| **Whitespace & Wrap Longhands** | `text-wrap-mode`, `text-wrap-style`, `white-space-collapse` (3) | 74 CSS | Longhands of existing `text-wrap` (`wrap`/`nowrap` + `auto`/`balance`/`pretty`/`stable`) and `white-space` (`collapse`/`preserve`/`preserve-breaks`/`preserve-spaces`/`break-spaces`), synchronized bidirectionally with existing `Style.text_wrap` and `Style.white_space`! |
| **Outlined / Hollow Title Text** | `-webkit-text-fill-color` (1) | *(0 WPT; paired with `-webkit-text-stroke`)* | Inherited `<color>` (default `currentcolor`). When set in `text.rs`, overrides foreground fill paint color independently of `color` (e.g., `transparent` fill + colored `-webkit-text-stroke` for hollow kinetic captions!). |

---

## 2. Key Technical Constraints

1. **Thread Safety (`AGENTS.md` §3):** Any `Typeface::clone_with_arguments` for `font-variation-settings` MUST run while holding `crate::fonts::font_lock()`, and cache the resulting `Typeface` / `Paragraph` via existing caches (include `font_variation_settings`, `font_stretch`, `text_indent`, `text_underline_offset`, `text_fill_color`, `tab_size` in paragraph cache keys!).
2. **Inheritance (`computed.rs`):** Properly inherit all inherited typography properties: `font-stretch`/`font-width`, `font-kerning`, `font-variant-caps`, `font-variant-ligatures`, `font-variation-settings`, `text-indent`, `text-align-last`, `text-underline-offset`, `text-underline-position`, `text-decoration-skip-ink`, `text-wrap-mode`, `text-wrap-style`, `white-space-collapse`, `tab-size`, `-webkit-text-fill-color` (while `text-decoration-line` is NOT inherited!).
3. **Animatable Tracks (`j2v-animation`):** Wire interpolation for `font-stretch`, `text-indent`, `text-underline-offset`, and `tab-size` (unlocking 45 pre-imported interpolation WPT vectors!).
4. **WPT Promotion:** Add all 19 names to `KNOWN_CSS_PROPERTIES` and remove every present one from `unimplemented_properties` in both `wpt_xfail.json` and `wpt_interpolation_xfail.json`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Add unit tests in `j2v-types` / `j2v-css` for `font` shorthand decomposition, `font-variation-settings` axis parsing, `text-decoration-line` multi-flags, and `-webkit-text-fill-color` inheritance.
