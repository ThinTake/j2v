# CSS Checklist — Every MDN/W3Schools Property & Animation vs. J2V

> **Purpose:** one tick-box inventory of *all J2V-relevant* standard CSS properties (MDN index) plus
> W3Schools-only legacy names, each marked with its current J2V status. Use it to plan
> CSS-engine work: ❌ rows worth implementing in a video renderer are the roadmap;
> Cleanup (2026-12-13): properties a deterministic offline video renderer cannot use —
> scrolling/snap/overscroll/scrollbars, pointer/interaction (`user-select`, `cursor`, …),
> print/paged fragmentation, view transitions — were deleted (99 rows). ❌ rows below are
> video-relevant gaps, i.e. the roadmap.
> SVG presentation/geometry properties (`fill`, `stroke`, `cx`, …) were likewise removed (38 rows,
> 2026-12-13): inside `<svg>` documents they are usvg/SMIL presentation attributes
> (`crates/j2v-render/src/svg.rs`, `svg_smil/`), and on `<shape>` they are node attrs —
> never J2V `Style` properties.
>
> **Sources (fetched 2026-12-13):** [MDN CSS property index](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties) —
> main alphabetical index, incl. its non-standard vendor section · [W3Schools CSS Reference](https://www.w3schools.com/cssref/index.php).
> W3Schools lists no standard property that MDN's index lacks (checked name-by-name);
> its legacy spellings (`word-wrap`, unprefixed `box-reflect`, `grid-*-gap`) are in §16.
>
> **Status rule:** ✅ = accepted *and* rendered. The test is membership in
> `KNOWN_CSS_PROPERTIES` (`crates/j2v-types/src/validator/fuzzy.rs`), whose doc-comment
> states it exactly matches the typed `Style` fields (`crates/j2v-types/src/style.rs`);
> semantics/value-subsets cross-checked against `docs/reference/css-styles.md`.
> ⚠️ = accepted but partial (note says how). Re-derive statuses from those two files
> before trusting this snapshot after engine changes.

## Legend

| Mark | Meaning |
| :--- | :--- |
| ✅ Supported | Typed `Style` field; parsed from objects, declaration strings, and stylesheets; rendered |
| ⚠️ Partial | Accepted with reduced values/semantics — read the note |
| ❌ Not implemented | No typed field; validator flags unknown style keys |
| 🔀 Alias | Legacy/alias spelling accepted for a supported property |

## At a glance

> **Excluded scope:** the remaining ❌ rows are the 126 properties explicitly excluded by the [CSS Visual Conformance plan §2B](css-visual-conformance/README.md) (bleeding-edge/draft, interactive-only, legacy, and non-visual properties). They are annotated `excluded (plan §2B)` below and stay in `unimplemented_properties`; do not schedule them without revisiting that plan.


- **416 rows total** — 273 ✅ supported · 17 ⚠️ partial · 126 ❌ not implemented.
- J2V accepts **292** camelCase style names (`KNOWN_CSS_PROPERTIES`), of which
  `maxLines` is J2V-only (alias of `line-clamp`) and `x`/`y` are J2V position aliases (not SVG geometry — see cleanup note above).
- Logical-property names (`marginInlineStart`, `insetBlock`, `borderStartStartRadius`, …) are expanded
  at load/computed-style time — no duplicate typed fields (see css-styles "CSS Logical Properties & RTL").

| § | Section | Rows | ✅ | ⚠️ | ❌ |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0 | Cascade, Custom Properties & Generated Content | 3 | 2 | 1 | 0 |
| 1 | Dimensions & Box Model | 19 | 14 | 0 | 5 |
| 2 | Margin, Padding, Gaps & Inset (incl. logical) | 33 | 32 | 0 | 1 |
| 3 | Positioning, Stacking & Anchor Positioning | 14 | 5 | 1 | 8 |
| 4 | Flexbox Layout | 25 | 17 | 0 | 8 |
| 5 | Grid Layout | 15 | 15 | 0 | 0 |
| 6 | Display, Visibility, Overflow, Float & Clear | 11 | 3 | 4 | 4 |
| 7 | Multi-Column Layout | 11 | 8 | 0 | 3 |
| 8 | Typography, Fonts & Text | 87 | 42 | 2 | 43 |
| 9 | Lists, Counters & Markers | 11 | 7 | 0 | 4 |
| 10 | Backgrounds, Borders, Outlines & Corner Shapes | 94 | 75 | 0 | 19 |
| 11 | Effects: Opacity, Filters, Blending, Masking, Clipping & Media Fit | 34 | 20 | 0 | 14 |
| 12 | Transforms, Perspective & Motion Path | 16 | 15 | 1 | 0 |
| 13 | Animation & Transition Properties | 16 | 8 | 2 | 6 |
| 14 | Containment, Container Queries & Content Visibility | 5 | 3 | 0 | 2 |
| 15 | Tables | 5 | 5 | 0 | 0 |
| 16 | Vendor-Prefixed, Legacy & W3Schools-Only Names | 17 | 2 | 6 | 9 |

Tick = reviewed against current engine. Untick when you change a status.

## 0 · Cascade, Custom Properties & Generated Content

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `--*` (custom properties) | ✅ | custom properties: `--*`/`var(--*)` with fallbacks, `:root` seeding, tree inheritance, `@property` registration |
| ☐ | `all` | ✅ | CSS-wide keywords on any property: `inherit`/`initial`/`unset`/`revert`/`revert-layer` |
| ☐ | `content` | ⚠️ | for `::before`/`::after` synthesis: quoted strings + `attr(name)` + `counter()`/`counters()` (CSS counters resolved at load time); `open-quote`/`close-quote`/`leaders()` etc. remain unsupported |

## 1 · Dimensions & Box Model

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `height` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `min-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `min-height` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `max-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `max-height` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `inline-size` | ✅ | logical property — expanded to physical `width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `block-size` | ✅ | logical property — expanded to physical `height` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `min-inline-size` | ✅ | logical property — expanded to physical `min-width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `min-block-size` | ✅ | logical property — expanded to physical `min-height` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `max-inline-size` | ✅ | logical property — expanded to physical `max-width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `max-block-size` | ✅ | logical property — expanded to physical `max-height` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `aspect-ratio` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `box-sizing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `contain-intrinsic-width` | ❌ | content-visibility ecosystem; sizes come from layout · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `contain-intrinsic-height` | ❌ | see `contain-intrinsic-width` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `contain-intrinsic-block-size` | ❌ | see `contain-intrinsic-width` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `contain-intrinsic-inline-size` | ❌ | see `contain-intrinsic-width` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `contain-intrinsic-size` | ❌ | see `contain-intrinsic-width` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 2 · Margin, Padding, Gaps & Inset (incl. logical)

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `margin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `margin-top` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `margin-right` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `margin-bottom` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `margin-left` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `margin-block` | ✅ | logical property — expanded to `margin-top`/`margin-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `margin-block-start` | ✅ | logical property — expanded to `margin-top` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `margin-block-end` | ✅ | logical property — expanded to `margin-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `margin-inline` | ✅ | logical property — resolved to `margin-left`/`margin-right` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `margin-inline-start` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `margin-inline-end` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `margin-trim` | ❌ | experimental; not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `padding` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `padding-top` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `padding-right` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `padding-bottom` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `padding-left` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `padding-block` | ✅ | logical property — expanded to `padding-top`/`padding-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `padding-block-start` | ✅ | logical property — expanded to `padding-top` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `padding-block-end` | ✅ | logical property — expanded to `padding-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `padding-inline` | ✅ | logical property — resolved to `padding-left`/`padding-right` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `padding-inline-start` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `padding-inline-end` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `gap` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); declaration strings accept the 2-value `<row-gap> <column-gap>` form |
| ☐ | `row-gap` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `column-gap` | ✅ | flex/grid gap (multi-column layout itself ❌, see §7) |
| ☐ | `inset` | ✅ | shorthand — expanded to `top`/`right`/`bottom`/`left` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `inset-block` | ✅ | logical property — expanded to `top`/`bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `inset-block-start` | ✅ | logical property — expanded to `top` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `inset-block-end` | ✅ | logical property — expanded to `bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `inset-inline` | ✅ | logical property — resolved to `left`/`right` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `inset-inline-start` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `inset-inline-end` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |

## 3 · Positioning, Stacking & Anchor Positioning

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `position` | ⚠️ | `static`/`relative`/`absolute`; `fixed` = viewport canvas; `sticky` ≡ `relative` (no scrolling) |
| ☐ | `top` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `right` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `bottom` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `left` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `z-index` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `anchor-name` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `anchor-scope` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-anchor` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-area` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-try` | ❌ | `@position-try` at-rule also skipped with diagnostic · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-try-fallbacks` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-try-order` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `position-visibility` | ❌ | anchor positioning not supported · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 4 · Flexbox Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `flex` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-basis` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-direction` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-flow` | ✅ | shorthand — expanded to `flex-direction`/`flex-wrap` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `flex-grow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-shrink` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-wrap` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `order` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `align-content` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `align-items` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `align-self` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `justify-content` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `justify-items` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `justify-self` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `place-content` | ✅ | shorthand — expanded to `align-content`/`justify-content` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `place-items` | ✅ | shorthand — expanded to `align-items`/`justify-items` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `place-self` | ✅ | shorthand — expanded to `align-self`/`justify-self` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `box-align` | ❌ | legacy 2009 flexbox; superseded by `align-items` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-direction` | ❌ | legacy 2009 flexbox; superseded by `flex-direction` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-flex` | ❌ | legacy 2009 flexbox; superseded by `flex-grow` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-flex-group` | ❌ | legacy 2009 flexbox; no equivalent · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-lines` | ❌ | legacy 2009 flexbox; superseded by `flex-wrap` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-ordinal-group` | ❌ | legacy 2009 flexbox; superseded by `order` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-orient` | ❌ | legacy 2009 flexbox; superseded by `flex-direction` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-pack` | ❌ | legacy 2009 flexbox; superseded by `justify-content` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 5 · Grid Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `grid` | ✅ | shorthand — expanded to `grid-template-*`/`grid-auto-*`/`gap` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `grid-area` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-auto-columns` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-auto-flow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-auto-rows` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-column` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-column-start` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-column-end` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-row` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-row-start` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-row-end` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-template` | ✅ | shorthand — expanded to `grid-template-rows`/`grid-template-columns`/`grid-template-areas` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `grid-template-areas` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-template-columns` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-template-rows` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |

## 6 · Display, Visibility, Overflow, Float & Clear

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `display` | ⚠️ | values subset: `flex` (default), `inline-flex`, `grid`, `inline-grid`, `block`, `flow-root`, `contents`, `inline`, `inline-block`, `list-item` (renders synthesized markers), `table`/`inline-table`/`table-row`/`table-cell`/`table-caption` family, `run-in`, `ruby` family, `none` (table/ruby layout semantics remain partial) |
| ☐ | `visibility` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `overflow` | ⚠️ | `visible`/`hidden`/`clip`/`scroll`/`auto` accepted; no scrollbars — `scroll`/`auto` clip like `hidden` |
| ☐ | `overflow-x` | ⚠️ | same as `overflow` |
| ☐ | `overflow-y` | ⚠️ | same as `overflow` |
| ☐ | `overflow-block` | ✅ | logical property — resolved to `overflow-y` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `overflow-inline` | ✅ | logical property — resolved to `overflow-x` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `overflow-clip-margin` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `clear` | ❌ | not exposed; no float context · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `float` | ❌ | not exposed; use flex/grid/block layout · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `box-decoration-break` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 7 · Multi-Column Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `columns` | ✅ | shorthand — expanded to `column-count`/`column-width` at parse time (`crates/j2v-types/src/style_string.rs`); multi-column layout via balanced grid tracks |
| ☐ | `column-count` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); number of multi-column tracks (balanced grid rows) |
| ☐ | `column-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); minimum column width driving auto-fill multicol tracks |
| ☐ | `column-fill` | ❌ | multi-column layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `column-span` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `all` children span every multi-column track |
| ☐ | `column-wrap` | ❌ | multi-column layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `column-height` | ❌ | multi-column layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `column-rule` | ✅ | shorthand — expanded to `column-rule-width`/`column-rule-style`/`column-rule-color` at parse time (`crates/j2v-types/src/style_string.rs`); rule painted centred in each column gap |
| ☐ | `column-rule-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); rule colour (defaults to `color`) |
| ☐ | `column-rule-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); rule line style (`none` paints nothing) |
| ☐ | `column-rule-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); rule thickness (`thin`/`medium`/`thick`/length) |

## 8 · Typography, Fonts & Text

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `direction` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `unicode-bidi` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `writing-mode` | ❌ | horizontal writing only; `direction: rtl` + logical props cover RTL · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `ruby-align` | ❌ | ruby layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `ruby-overhang` | ❌ | ruby layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `ruby-position` | ❌ | ruby layout not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font` | ✅ | shorthand — expanded to `font-family`/`font-size`/`font-weight`/`font-style`/`line-height` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `font-family` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-size-adjust` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-weight` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-stretch` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); percentage/numeric width axis forwarded to the paragraph font style |
| ☐ | `font-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); alias axis setter for the variable-font width axis |
| ☐ | `font-kerning` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); toggles the `kern` OpenType feature in paragraph shaping |
| ☐ | `font-feature-settings` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-variation-settings` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); variable-font axes applied via a cloned typeface served through a variation font collection |
| ☐ | `font-language-override` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-optical-sizing` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-palette` | ❌ | `@font-palette-values` also skipped with diagnostic · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-smooth` | ❌ | non-standard hint; not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-synthesis` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-synthesis-position` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-synthesis-small-caps` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-synthesis-style` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-synthesis-weight` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-variant` | ✅ | shorthand — expanded to `font-variant-caps`/`font-variant-ligatures`/`font-variant-numeric` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `font-variant-alternates` | ❌ | use `font-feature-settings` tags · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-variant-caps` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); mapped to OpenType features in paragraph shaping |
| ☐ | `font-variant-east-asian` | ❌ | use `font-feature-settings` tags · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-variant-emoji` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `font-variant-ligatures` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); mapped to OpenType `liga`/`clig` features in paragraph shaping |
| ☐ | `font-variant-numeric` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-variant-position` | ❌ | use `baseline-shift` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `letter-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `word-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `line-height` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `line-height-step` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `line-clamp` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-align` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-align-last` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); alignment of the last line of a block |
| ☐ | `text-indent` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); first-line indent applied as leading space-width units in paragraph shaping |
| ☐ | `text-justify` | ❌ | not exposed; `text-align: justify` (✅) is the available mode · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-overflow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-shadow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-transform` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-line` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); line set independent of the `text-decoration` shorthand |
| ☐ | `text-decoration-skip` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-decoration-skip-ink` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); decoration ink-skip behaviour in paragraph shaping |
| ☐ | `text-decoration-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-thickness` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-emphasis` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-emphasis-color` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-emphasis-position` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-emphasis-style` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-underline-offset` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); distance from the text baseline to the underline in paragraph shaping |
| ☐ | `text-underline-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); underline placement (`auto`/`alphabetic`/`under`/`from-font`) in paragraph shaping |
| ☐ | `text-wrap` | ⚠️ | `wrap`/`nowrap` modes plus `balance`/`pretty`/`stable` strategies; longhands `text-wrap-mode`/`text-wrap-style` are separate ✅ rows above |
| ☐ | `text-wrap-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `wrap`/`nowrap` longhand of `text-wrap` |
| ☐ | `text-wrap-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `balance`/`pretty`/`stable` longhand of `text-wrap` |
| ☐ | `text-autospace` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-box` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-box-edge` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-box-trim` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-combine-upright` | ❌ | vertical text not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-orientation` | ❌ | vertical text not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-rendering` | ❌ | hint only in browsers; shaping is HarfBuzz-fixed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-size-adjust` | ❌ | mobile viewport N/A; not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `text-spacing-trim` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `white-space` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `white-space-collapse` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); whitespace-collapse mode combined with `white-space` |
| ☐ | `word-break` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `overflow-wrap` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `hyphens` | ❌ | no hyphenation exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `hyphenate-character` | ❌ | no hyphenation exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `hyphenate-limit-chars` | ❌ | no hyphenation exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `hyphenate-limit-lines` | ❌ | no hyphenation exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `hanging-punctuation` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `vertical-align` | ⚠️ | table-cell alignment + inline keywords subset incl. `central`/`mathematical`; full inline formatting is partial (see css-styles §11) |
| ☐ | `baseline-shift` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `quotes` | ❌ | not exposed (`content` quote functions unsupported) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `tab-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); tab advance (`<number>` spaces or length) in paragraph shaping |
| ☐ | `initial-letter` | ❌ | drop caps not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `line-break` | ❌ | line-breaking rules not exposed (HarfBuzz defaults) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 9 · Lists, Counters & Markers

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `list-style` | ✅ | shorthand — expanded to `list-style-type`/`list-style-position`/`list-style-image` at parse time (`crates/j2v-types/src/style_string.rs`); markers synthesized into `li` content at load time |
| ☐ | `list-style-image` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `url(...)` marker image synthesized as a leading marker box |
| ☐ | `list-style-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `inside` markers inline with content, `outside` markers as a leading marker box |
| ☐ | `list-style-type` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); marker styles (disc/circle/square/decimal/…/string) synthesized for `li` at load time |
| ☐ | `counter-increment` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); applied in document order before `content: counter()` resolution |
| ☐ | `counter-reset` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); counter scope created in document order at load time |
| ☐ | `counter-set` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); sets the counter value before incrementing, in document order |
| ☐ | `marker` | ❌ | CSS `::marker` also never matches (no list markers rendered) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `marker-start` | ❌ | SVG attribute on `<svg>`/`<shape>` only, not `Style` (usvg/SMIL inside `<svg>` documents, not `Style`) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `marker-mid` | ❌ | SVG attribute only, not `Style` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `marker-end` | ❌ | SVG attribute only, not `Style` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 10 · Backgrounds, Borders, Outlines & Corner Shapes

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `background` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-blend-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-clip` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-image` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); background positioning area (`border-box`/`padding-box`/`content-box`) in the painter |
| ☐ | `background-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-position-x` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); horizontal background offset longhand |
| ☐ | `background-position-y` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); vertical background offset longhand |
| ☐ | `background-repeat` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-repeat-x` | ❌ | use `background-repeat` keywords `repeat-x`/`repeat-y` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `background-repeat-y` | ❌ | use `background-repeat` keywords (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `background-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-right` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-right-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-right-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-right-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-left` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-left-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-left-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-left-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-block` | ✅ | logical property — expanded to `border-top`/`border-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-color` | ✅ | logical property — expanded to `border-top-color`/`border-bottom-color` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-style` | ✅ | logical property — expanded to `border-top-style`/`border-bottom-style` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-width` | ✅ | logical property — expanded to `border-top-width`/`border-bottom-width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-start` | ✅ | logical property — expanded to `border-top` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-start-color` | ✅ | logical property — expanded to `border-top-color` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-start-style` | ✅ | logical property — expanded to `border-top-style` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-start-width` | ✅ | logical property — expanded to `border-top-width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-end` | ✅ | logical property — expanded to `border-bottom` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-end-color` | ✅ | logical property — expanded to `border-bottom-color` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-end-style` | ✅ | logical property — expanded to `border-bottom-style` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-block-end-width` | ✅ | logical property — expanded to `border-bottom-width` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `border-inline` | ✅ | logical property — resolved to `border-left`/`border-right` against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-color` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-style` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-width` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-start` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-start-color` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-start-style` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-start-width` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-end` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-end-color` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-end-style` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-inline-end-width` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-radius` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top-left-radius` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-top-right-radius` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom-right-radius` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-bottom-left-radius` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-start-start-radius` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-start-end-radius` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-end-start-radius` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-end-end-radius` | ✅ | logical property — resolved against `direction` in computed pass (`crates/j2v-types/src/computed.rs`) |
| ☐ | `border-image` | ✅ | shorthand — expanded to the five `border-image-*` longhands at parse time (`crates/j2v-types/src/style_string.rs`); nine-patch painting (url or gradient source) replaces styled borders |
| ☐ | `border-image-outset` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); expands the border-image area beyond the border box |
| ☐ | `border-image-repeat` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); edge tiling (`stretch`/`repeat`/`round`/`space`) |
| ☐ | `border-image-slice` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); source-image insets for the nine regions (with optional `fill`) |
| ☐ | `border-image-source` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `url(...)` image or gradient sliced into the nine-patch frame |
| ☐ | `border-image-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); painted border-image area widths |
| ☐ | `outline` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-offset` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `corner-shape` | ❌ | experimental (2025–26); use `border-radius` (+ logical corner radii ✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-block-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-block-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-inline-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-inline-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-start-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-start-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-end-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-end-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-top-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-bottom-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-top-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-top-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-bottom-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `corner-bottom-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 11 · Effects: Opacity, Filters, Blending, Masking, Clipping & Media Fit

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `opacity` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `isolation` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `box-shadow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `filter` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `backdrop-filter` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mix-blend-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `clip` | ❌ | legacy `rect()` clipping; use `clip-path` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `clip-path` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-image` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-repeat` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-type` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-clip` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); mask clip box per layer (`border-box`/`padding-box`/`content-box`/`no-clip`) |
| ☐ | `mask-composite` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); per-layer `add`/`subtract`/`intersect`/`exclude` compositing of multi-layer masks |
| ☐ | `mask-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); per-layer `alpha`/`luminance`/`match-source` mask interpretation |
| ☐ | `mask-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); mask reference box per layer |
| ☐ | `mask-border` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-mode` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-outset` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-repeat` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-slice` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-source` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `mask-border-width` | ❌ | not implemented · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `object-fit` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `fill`/`contain`/`cover`/`none`/`scale-down` (`scale-down` = `min(none, contain)`, never upscales) |
| ☐ | `object-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `object-view-box` | ❌ | not exposed; use `object-fit`/`object-position` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `image-rendering` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `pixelated`/`crisp-edges` sample nearest-neighbour, other values use smooth cubic sampling in the Skia painter |
| ☐ | `image-orientation` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `image-resolution` | ❌ | not exposed · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `shape-outside` | ❌ | text wrap-around shapes not implemented; use `clip-path` (✅) for clipping · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `shape-margin` | ❌ | not implemented (depends on `shape-outside`) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `shape-image-threshold` | ❌ | not implemented (depends on `shape-outside`) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 12 · Transforms, Perspective & Motion Path

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `transform` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `transform-box` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); selects the reference box `transform-origin` percentages resolve against |
| ☐ | `transform-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `transform-style` | ⚠️ | parsed into `Style.transform_style` (`flat`/`preserve-3d`) and accepted by validator, but currently a rendering no-op (not read by painter) |
| ☐ | `translate` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); individual transform composed `translate → rotate → scale → transform` about the transform origin |
| ☐ | `scale` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); individual transform composed `translate → rotate → scale → transform` |
| ☐ | `rotate` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); individual transform composed `translate → rotate → scale → transform` |
| ☐ | `perspective` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `perspective-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `backface-visibility` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `offset` | ✅ | shorthand — expanded to `offset-path`/`offset-distance`/`offset-rotate`/`offset-anchor`/`offset-position` at parse time (`crates/j2v-types/src/style_string.rs`); CSS Motion Path placement in the painter |
| ☐ | `offset-anchor` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); point of the element pinned to the path (`auto` = transform origin) |
| ☐ | `offset-distance` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); positions the element along `offset-path` by length or percentage of path length |
| ☐ | `offset-path` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `path()`/`rect()`/`xywh()` motion paths sampled by arc length in the painter |
| ☐ | `offset-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); ray origin offset for the motion path |
| ☐ | `offset-rotate` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `auto` aligns the element with the path tangent |

## 13 · Animation & Transition Properties

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `animation` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-composition` | ⚠️ | `add`/`replace` for layered transform/opacity; other channels use last-declaring layer |
| ☐ | `animation-delay` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-direction` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-duration` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-fill-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-iteration-count` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-name` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `animation-play-state` | ⚠️ | `paused` disables evaluation (renders base style); no pause/resume timestamps |
| ☐ | `animation-timing-function` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `transition` | ❌ | CSS transitions not evaluated; use `@keyframes`/`animations[]` (speech-synced) or node/scene `transition{}` objects · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `transition-behavior` | ❌ | CSS transitions not evaluated (see `transition`) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `transition-delay` | ❌ | CSS transitions not evaluated; use `animation-delay`/`animations[].delay` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `transition-duration` | ❌ | CSS transitions not evaluated; use `animation-duration` · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `transition-property` | ❌ | CSS transitions not evaluated · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `transition-timing-function` | ❌ | CSS transitions not evaluated; easings apply via `animation-timing-function`/`easing` fields · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 14 · Containment, Container Queries & Content Visibility

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `contain` | ❌ | containment shorthand not a `Style` field; `container-type`/`-name` ✅ (see below) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `container` | ✅ | shorthand — expanded to `container-type`/`container-name` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `container-name` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `container-type` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `content-visibility` | ❌ | not exposed; every frame renders its nodes explicitly · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |

## 15 · Tables

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `border-collapse` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `caption-side` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `empty-cells` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); `hide` skips background/border painting for empty table cells |
| ☐ | `table-layout` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |

## 16 · Vendor-Prefixed, Legacy & W3Schools-Only Names

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `-webkit-box-reflect` | ❌ | reflections not rendered (mirror via duplicate node + transform if needed) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-border-before` | ❌ | use `border-block-start` (✅ logical) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-box-image` | ❌ | use `mask-image` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-composite` | ❌ | use plain `mask-composite` — also ❌ · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-position-x` | ❌ | use `mask-position` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-position-y` | ❌ | use `mask-position` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-repeat-x` | ❌ | use `mask-repeat` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-mask-repeat-y` | ❌ | use `mask-repeat` (✅) · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `-webkit-text-fill-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`); glyph fill colour override — `transparent` + `-webkit-text-stroke` paints hollow text |
| ☐ | `-webkit-text-stroke` | ⚠️ 🔀 | accepted alias of `text-stroke` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStroke` in JSON objects for validator) |
| ☐ | `-webkit-text-stroke-color` | ⚠️ 🔀 | accepted alias of `text-stroke-color` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStrokeColor` in JSON objects for validator) |
| ☐ | `-webkit-text-stroke-width` | ⚠️ 🔀 | accepted alias of `text-stroke-width` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStrokeWidth` in JSON objects for validator) |
| ☐ | `word-wrap` | ✅ | legacy alias — accepted spelling of `overflow-wrap` at parse time (`crates/j2v-types/src/style_string.rs`) |
| ☐ | `box-reflect` | ❌ | W3Schools unprefixed spelling of `-webkit-box-reflect`; also ❌ · **excluded (plan §2B)** — bleeding-edge/draft/legacy/non-video; intentionally not implemented |
| ☐ | `grid-gap` | ⚠️ 🔀 | legacy alias (accepted): ≡ `gap` |
| ☐ | `grid-row-gap` | ⚠️ 🔀 | legacy alias (accepted): ≡ `row-gap` |
| ☐ | `grid-column-gap` | ⚠️ 🔀 | legacy alias (accepted): ≡ `column-gap` |

## J2V-only style names (not in MDN/W3Schools index)

| ☐ | Style name | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `maxLines` | ✅ | J2V alias of `line-clamp` (typed `Style.max_lines`) |
| ☐ | `x` / `y` (on `Style`) | ✅ | J2V aliases of `left` / `top` — *not* SVG geometry `x`/`y` (usvg presentation attrs inside `<svg>` documents, not `Style`) |
| ☐ | `textStroke` / `textStrokeWidth` / `textStrokeColor` | ✅ | accepted spellings of the `-webkit-text-stroke*` family (§16) |
| ☐ | `gridGap` / `gridRowGap` / `gridColumnGap` | ⚠️ 🔀 | legacy aliases of `gap`/`row-gap`/`column-gap` (§16) |

## Animation & Transition Deep-Dive

Every CSS animation/transition/timeline property, plus how J2V's native motion systems map onto them.
Detail: `docs/reference/css-styles.md` §12, `docs/reference/animation-presets-easings.md`.

### CSS Animations Level 1 (`animation-*`, `@keyframes`)

| ☐ | Property / feature | J2V | Semantics |
| :---: | :--- | :---: | :--- |
| ☐ | `animation` (shorthand) | ✅ | comma-separated multi-animations; longhands cycle to list length |
| ☐ | `animation-name` | ✅ | must match an `@keyframes` rule, top-level `keyframes{}`, or a built-in `.animate-*` definition; unknown names warn in `j2v validate` and are skipped |
| ☐ | `animation-duration` | ✅ | `s`/`ms`/`f` (frames) forms |
| ☐ | `animation-timing-function` | ✅ | `linear`, `ease[-in|-out|-in-out]`, `cubic-bezier()`, `step-start`/`step-end`, `steps()`; J2V named easings + `spring()` also accepted (see Easing tables) |
| ☐ | `animation-delay` | ✅ | negative delays start mid-cycle |
| ☐ | `animation-iteration-count` | ✅ | number or `infinite` |
| ☐ | `animation-direction` | ✅ | `normal`/`reverse`/`alternate`/`alternate-reverse` |
| ☐ | `animation-fill-mode` | ✅ | `none`/`forwards`/`backwards`/`both` |
| ☐ | `animation-play-state` | ⚠️ | `paused` disables evaluation for that animation (renders base style); pause/resume timestamps are not tracked |
| ☐ | `animation-composition` | ⚠️ | `add` (default: transforms concatenate, opacities multiply) / `replace` (later layer wins) — transform/opacity layers only |
| ☐ | `@keyframes` | ✅ | in `project.styles`; `%`/`from`/`to` stops; omitted properties interpolate from nearest declaring stops, implicit 0%/100% from base style; `var(--*)`/`calc()` inside keyframes resolved per node |
| ☐ | `@starting-style` | ❌ | at-rule skipped with diagnostic (no entry transitions) |

**Animatable channels in `@keyframes`** (beyond transform/opacity fast path): `color`,
`backgroundColor`, `boxShadow`, `filter`, `backdropFilter`, `clipPath`, all border
colors/widths/radii, `outlineColor`/`outlineWidth`/`outlineOffset`, `letterSpacing`,
`wordSpacing`, `textShadow`, `textStrokeColor`/`textStrokeWidth`,
`textDecorationColor`/`textDecorationThickness`, `backgroundPosition`/`backgroundSize`,
`maskPosition`/`maskSize` (interpolated); `visibility`, `mixBlendMode`, border-style
family flip discretely at segment midpoint. **Limits:** paint-only — animated layout
properties (`border-width`, `letter-spacing`, …) do not re-run Taffy layout or re-shape
text; animated inherited values do not propagate to descendants; keyframe `em` resolves
against root font size. Animation time = node local time (deterministic, frame-accurate).

### CSS Transitions (`transition-*`) — not implemented as CSS

| ☐ | Property | J2V | Use instead |
| :---: | :--- | :---: | :--- |
| ☐ | `transition` | ❌ | node/scene `transition{}` objects (blend presets, §Scene transitions below) or `@keyframes` |
| ☐ | `transition-property` | ❌ | declare animated channels directly in keyframes/`animations[]` |
| ☐ | `transition-duration` | ❌ | `animation-duration`, `animations[].duration`, `animationIn/Out.duration` |
| ☐ | `transition-delay` | ❌ | `animation-delay`, `animations[].delay`, `animationIn/Out.delay` |
| ☐ | `transition-timing-function` | ❌ | `animation-timing-function`, any `easing` field |
| ☐ | `transition-behavior` | ❌ | — (discrete-flip keyframe channels cover the use case) |

### Individual transform & motion-path properties

| ☐ | Property | J2V | Use instead |
| :---: | :--- | :---: | :--- |
| ☐ | `translate` / `scale` / `rotate` | ✅ | individual transforms; compose `translate → rotate → scale → transform` about the transform origin |
| ☐ | `offset`, `offset-path`, `offset-distance`, `offset-position`, `offset-anchor`, `offset-rotate` | ✅ | CSS Motion Path placement along `offset-path` (timeline path placement and SVG `<animateMotion>`/`<mpath>` inside `<svg>` also remain available) |

### Easing / timing functions

| ☐ | Function / name | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `linear` | ✅ | CSS keyword |
| ☐ | `ease`, `ease-in`, `ease-out`, `ease-in-out` | ✅ | CSS keywords (`ease` = cubic-bezier(0.25, 0.1, 0.25, 1)) |
| ☐ | `cubic-bezier(x1, y1, x2, y2)` | ✅ | Newton-Raphson solver, CSS syntax |
| ☐ | `steps(n[, start\|end])`, `step-start`, `step-end` | ✅ | discrete progression |
| ☐ | `linear()` (progressive stops) | ❌ | CSS Values 5 easing function; use `cubic-bezier()`/named curves |
| ☐ | `spring(...)` (parameterized) | ✅ | **J2V extension**, not standard CSS: `spring(stiffness, damping, mass, velocity)` fills the animation window exactly |

Named easings accepted everywhere an `easing`/`animation-timing-function` is taken
(40 canonical names, `crates/j2v-types/src/easing.rs` `KNOWN_EASINGS`;
kebab-case spellings like `ease-out-cubic` also parse):

`linear`, `ease`, `easeIn`, `easeOut`, `easeInOut`, `easeInSine`, `easeOutSine`, `easeInOutSine`, `easeInQuad`, `easeOutQuad`, `easeInOutQuad`, `easeInCubic`, `easeOutCubic`, `easeInOutCubic`, `easeInQuart`, `easeOutQuart`, `easeInOutQuart`, `easeInQuint`, `easeOutQuint`, `easeInOutQuint`, `easeInExpo`, `easeOutExpo`, `easeInOutExpo`, `easeInCirc`, `easeOutCirc`, `easeInOutCirc`, `easeInBack`, `easeOutBack`, `easeInOutBack`, `easeInElastic`, `easeOutElastic`, `easeInOutElastic`, `easeInBounce`, `easeOutBounce`, `easeInOutBounce`, `spring`, `springSoft`, `springSnappy`, `springBouncy`, `springMolasses`.

### Built-in `.animate-*` utility classes (12)

| ☐ | Class | Shorthand | Effect |
| :---: | :--- | :--- | :--- |
| ☐ | ``.animate-spin`` | `spin 1s linear infinite` | 360° rotation |
| ☐ | ``.animate-ping`` | `ping 1s cubic-bezier(0, 0, 0.2, 1) infinite` | expanding radar pulse, fades out |
| ☐ | ``.animate-pulse`` | `pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite` | opacity breathing + slight scale |
| ☐ | ``.animate-bounce`` | `bounce 1s ease-in-out infinite` | vertical bounce |
| ☐ | ``.animate-float`` | `float 3s ease-in-out infinite` | vertical levitation (±16px) |
| ☐ | ``.animate-wiggle`` | `wiggle 1s ease-in-out infinite` | ±3° rotational tilt |
| ☐ | ``.animate-shake`` | `shake 0.8s ease-in-out infinite` | horizontal jitter (±10px) |
| ☐ | ``.animate-glow`` | `glow-pulse 2s ease-in-out infinite` | pulsing box-shadow highlight |
| ☐ | ``.animate-shimmer`` | `shimmer 2s linear infinite` | opacity pulse 0.4↔1.0 |
| ☐ | ``.animate-fade-in`` | `fadeIn 0.6s ease-out forwards` | one-shot fade in |
| ☐ | ``.animate-fade-out`` | `fadeOut 0.6s ease-in forwards` | one-shot fade out |
| ☐ | ``.animate-pop-in`` | `popIn 0.5s ease-out forwards` | opacity + scale pop-in |

### J2V-native animation presets (`animationIn` / `animationOut`)

71 accepted preset names incl. aliases (`KNOWN_ANIMATION_PRESETS` in
`validator/fuzzy.rs`); entrance and exit sets overlap — see
`docs/reference/animation-presets-easings.md` §3 for the per-preset formulas.
Plus the `typing`/`typewriter` deterministic character-reveal preset.

`fadeIn`, `fadeOut`, `fade`, `fadeInUp`, `fadeOutUp`, `slideInUp`, `slideOutUp`, `slideUp`, `fadeInDown`, `fadeOutDown`, `slideInDown`, `slideOutDown`, `slideDown`, `fadeInLeft`, `fadeOutLeft`, `slideInLeft`, `slideOutLeft`, `slideLeft`, `fadeInRight`, `fadeOutRight`, `slideInRight`, `slideOutRight`, `slideRight`, `scaleIn`, `scaleOut`, `scale`, `scaleInX`, `scaleOutX`, `scaleInY`, `scaleOutY`, `zoomIn`, `zoomOut`, `zoom`, `popIn`, `popOut`, `pop`, `dropIn`, `dropOut`, `drop`, `wipeInLeft`, `wipeInRight`, `wipeInUp`, `wipeInDown`, `wipeOutLeft`, `wipeOutRight`, `wipeOutUp`, `wipeOutDown`, `wipeIn`, `wipeOut`, `wipeLeft`, `wipeRight`, `wipeUp`, `wipeDown`, `wipe`, `circleIn`, `circleOut`, `circle`, `bounce`, `bounceIn`, `bounceOut`, `rotateIn`, `rotateOut`, `spin`, `flip`, `flipX`, `flipY`, `blur`, `blurIn`, `blurOut`, `typing`, `typewriter`.

### Scene transition presets (`scene.transition`, node `transition{}` blends)

29 names (`KNOWN_TRANSITION_PRESETS`):

`cut`, `fade`, `crossfade`, `dissolve`, `fadeToBlack`, `slideLeft`, `slideRight`, `slideUp`, `slideDown`, `wipeLeft`, `wipeRight`, `wipeUp`, `wipeDown`, `diagonalWipe`, `wipeDiagonal`, `blinds`, `pixelate`, `paintBrush`, `liquidStreaks`, `liquidDrops`, `glitch`, `glitchReveal`, `inkDrop`, `blockReveal`, `pageTurn`, `morph`, `zoomIn`, `zoomOut`, `shader`.

Bundled GL transitions (27 incl. aliases `circle`→`circlecrop`, `doom`→`doomScreen`) are
shipped shader presets selectable via `glTransition`/transition `preset` — full catalog in
`docs/reference/scene-transitions.md`, not repeated here.

### SVG SMIL animations (inside `<svg>`/`<img>` SVG documents)

| ☐ | Feature | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `<animate>`, `<animateTransform>`, `<animateColor>`, `<animateMotion>` (+`<mpath>`), `<set>` | ✅ | driven by the node's local clock; plan in `docs/plans/svg-smil-animation.md` (shipped) |
| ☐ | CSS `@keyframes` on SVG elements | ⚠️ | via the CSS engine on the `<svg>` node itself; SMIL is the in-document mechanism |

## At-Rules (for completeness — not properties)

Status from `crates/j2v-css/src/stylesheet.rs` rule walker (unsupported rules are skipped
with a `CssDiagnostic`, never a crash).

| ☐ | At-rule | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `@keyframes` | ✅ | compiled at load; see Animation deep-dive |
| ☐ | `@media` | ✅ | evaluated against `meta.width`/`meta.height` (`orientation`, `aspect-ratio`, min/max width/height) |
| ☐ | `@supports` | ✅ | declaration conditions checked against accepted properties (+custom props always parse) |
| ☐ | `@layer` | ✅ | layer order + `!important` inversion implemented |
| ☐ | `@container` | ⚠️ | size features only (`width`/`height`/`inline-size`/`block-size`); `style(...)` queries diagnosed & skipped |
| ☐ | `@property` | ✅ | custom-property registration (`syntax`/`inherits`/`initial-value` validated) |
| ☐ | `@charset` | ⚠️ | parsed & ignored (no encoding switching) |
| ☐ | `@font-face` | ❌ | skipped with diagnostic — fonts come from `meta`/system/registered bundles, not stylesheet `@font-face` |
| ☐ | `@page` | ❌ | skipped — paged media N/A |
| ☐ | `@counter-style` | ❌ | skipped — no generated counters |
| ☐ | `@namespace` | ❌ | skipped with diagnostic |
| ☐ | `@scope` | ❌ | skipped with diagnostic (selector matching covers scoping use cases) |
| ☐ | `@starting-style` | ❌ | skipped — no entry transitions |
| ☐ | `@view-transition` | ❌ | skipped — use scene `transition{}` |
| ☐ | `@position-try` | ❌ | skipped — anchor positioning unsupported |
| ☐ | `@import` | ❌ | skipped with diagnostic — inline all CSS in `project.styles` |
| ☐ | `@font-palette-values` | ❌ | skipped with diagnostic |
| ☐ | `@font-feature-values` | ❌ | skipped with diagnostic — use `font-feature-settings` |
| ☐ | `@custom-media` | ❌ | skipped with diagnostic |
| ☐ | `@viewport` | ❌ | skipped with diagnostic |
| ☐ | `@-moz-document` | ❌ | skipped with diagnostic |

## How to use / maintain this checklist

1. **Planning:** filter ❌ rows by section relevance to video (typography, backgrounds/borders,
   effects, transforms, animation). Scroll/pointer/print properties are excluded by
   design — re-add a row only if J2V gains that capability.
2. **Implementing a row:** add the typed field to `Style` (`crates/j2v-types/src/style.rs` +
   `for_each_style_field!`), add the camelCase name to `KNOWN_CSS_PROPERTIES`, wire layout/paint,
   then flip the row here and in `docs/reference/css-styles.md`. The validator list and the
   typed struct must stay in sync (compile-time assert in `style.rs` enforces the macro list).
3. **Re-verifying:** statuses were derived mechanically from `KNOWN_CSS_PROPERTIES` on
   2026-12-13 — re-run that comparison after engine changes; ⚠️ notes come from
   `docs/reference/css-styles.md` semantics, which win over this file on conflict.

---

*Snapshot generated 2026-12-13 from the MDN/W3Schools indexes above and J2V sources named in the header.*
