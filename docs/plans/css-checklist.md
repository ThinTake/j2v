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

- **416 rows total** — 203 ✅ supported · 18 ⚠️ partial · 195 ❌ not implemented.
- J2V accepts **223** camelCase style names (`KNOWN_CSS_PROPERTIES`), of which
  `maxLines` is J2V-only (alias of `line-clamp`) and `x`/`y` are J2V position aliases (not SVG geometry — see cleanup note above).
- Logical-property names (`marginInlineStart`, `insetBlock`, `borderStartStartRadius`, …) are expanded
  at load/computed-style time — no duplicate typed fields (see css-styles "CSS Logical Properties & RTL").

| § | Section | Rows | ✅ | ⚠️ | ❌ |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0 | Cascade, Custom Properties & Generated Content | 3 | 2 | 1 | 0 |
| 1 | Dimensions & Box Model | 19 | 14 | 0 | 5 |
| 2 | Margin, Padding, Gaps & Inset (incl. logical) | 33 | 32 | 0 | 1 |
| 3 | Positioning, Stacking & Anchor Positioning | 14 | 5 | 1 | 8 |
| 4 | Flexbox Layout | 25 | 13 | 0 | 12 |
| 5 | Grid Layout | 15 | 13 | 0 | 2 |
| 6 | Display, Visibility, Overflow, Float & Clear | 11 | 1 | 4 | 6 |
| 7 | Multi-Column Layout | 11 | 0 | 0 | 11 |
| 8 | Typography, Fonts & Text | 87 | 24 | 2 | 61 |
| 9 | Lists, Counters & Markers | 11 | 0 | 0 | 11 |
| 10 | Backgrounds, Borders, Outlines & Corner Shapes | 94 | 66 | 0 | 28 |
| 11 | Effects: Opacity, Filters, Blending, Masking, Clipping & Media Fit | 34 | 14 | 1 | 19 |
| 12 | Transforms, Perspective & Motion Path | 16 | 5 | 1 | 10 |
| 13 | Animation & Transition Properties | 16 | 8 | 2 | 6 |
| 14 | Containment, Container Queries & Content Visibility | 5 | 2 | 0 | 3 |
| 15 | Tables | 5 | 4 | 0 | 1 |
| 16 | Vendor-Prefixed, Legacy & W3Schools-Only Names | 17 | 0 | 6 | 11 |

Tick = reviewed against current engine. Untick when you change a status.

## 0 · Cascade, Custom Properties & Generated Content

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `--*` (custom properties) | ✅ | custom properties: `--*`/`var(--*)` with fallbacks, `:root` seeding, tree inheritance, `@property` registration |
| ☐ | `all` | ✅ | CSS-wide keywords on any property: `inherit`/`initial`/`unset`/`revert`/`revert-layer` |
| ☐ | `content` | ⚠️ | only for `::before`/`::after` synthesis: quoted strings + `attr(name)`; no `counter()`/`open-quote` etc. |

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
| ☐ | `contain-intrinsic-width` | ❌ | content-visibility ecosystem; sizes come from layout |
| ☐ | `contain-intrinsic-height` | ❌ | see `contain-intrinsic-width` |
| ☐ | `contain-intrinsic-block-size` | ❌ | see `contain-intrinsic-width` |
| ☐ | `contain-intrinsic-inline-size` | ❌ | see `contain-intrinsic-width` |
| ☐ | `contain-intrinsic-size` | ❌ | see `contain-intrinsic-width` |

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
| ☐ | `margin-trim` | ❌ | experimental; not exposed |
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
| ☐ | `anchor-name` | ❌ | anchor positioning not supported |
| ☐ | `anchor-scope` | ❌ | anchor positioning not supported |
| ☐ | `position-anchor` | ❌ | anchor positioning not supported |
| ☐ | `position-area` | ❌ | anchor positioning not supported |
| ☐ | `position-try` | ❌ | `@position-try` at-rule also skipped with diagnostic |
| ☐ | `position-try-fallbacks` | ❌ | anchor positioning not supported |
| ☐ | `position-try-order` | ❌ | anchor positioning not supported |
| ☐ | `position-visibility` | ❌ | anchor positioning not supported |

## 4 · Flexbox Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `flex` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-basis` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-direction` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `flex-flow` | ❌ | no shorthand; use `flex-direction` + `flex-wrap` |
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
| ☐ | `place-content` | ❌ | no shorthand; use `align-content` + `justify-content` |
| ☐ | `place-items` | ❌ | no shorthand; use `align-items` + `justify-items` |
| ☐ | `place-self` | ❌ | no shorthand; use `align-self` + `justify-self` |
| ☐ | `box-align` | ❌ | legacy 2009 flexbox; superseded by `align-items` |
| ☐ | `box-direction` | ❌ | legacy 2009 flexbox; superseded by `flex-direction` |
| ☐ | `box-flex` | ❌ | legacy 2009 flexbox; superseded by `flex-grow` |
| ☐ | `box-flex-group` | ❌ | legacy 2009 flexbox; no equivalent |
| ☐ | `box-lines` | ❌ | legacy 2009 flexbox; superseded by `flex-wrap` |
| ☐ | `box-ordinal-group` | ❌ | legacy 2009 flexbox; superseded by `order` |
| ☐ | `box-orient` | ❌ | legacy 2009 flexbox; superseded by `flex-direction` |
| ☐ | `box-pack` | ❌ | legacy 2009 flexbox; superseded by `justify-content` |

## 5 · Grid Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `grid` | ❌ | no shorthand; use `grid-template-*`/`grid-auto-*`/`gap` longhands |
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
| ☐ | `grid-template` | ❌ | no shorthand; use `grid-template-columns`/`-rows`/`-areas` |
| ☐ | `grid-template-areas` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-template-columns` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `grid-template-rows` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |

## 6 · Display, Visibility, Overflow, Float & Clear

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `display` | ⚠️ | values subset: `flex` (default), `inline-flex`, `grid`, `inline-grid`, `block`, `flow-root`, `contents`, `inline`, `inline-block`, `list-item`, `table`/`inline-table`/`table-row`/`table-cell`/`table-caption` family, `run-in`, `ruby` family, `none` (table/ruby layout semantics remain partial) |
| ☐ | `visibility` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `overflow` | ⚠️ | `visible`/`hidden`/`clip`/`scroll`/`auto` accepted; no scrollbars — `scroll`/`auto` clip like `hidden` |
| ☐ | `overflow-x` | ⚠️ | same as `overflow` |
| ☐ | `overflow-y` | ⚠️ | same as `overflow` |
| ☐ | `overflow-block` | ❌ | use `overflow-y` |
| ☐ | `overflow-inline` | ❌ | use `overflow-x` |
| ☐ | `overflow-clip-margin` | ❌ | not exposed |
| ☐ | `clear` | ❌ | not exposed; no float context |
| ☐ | `float` | ❌ | not exposed; use flex/grid/block layout |
| ☐ | `box-decoration-break` | ❌ | not exposed |

## 7 · Multi-Column Layout

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `columns` | ❌ | multi-column layout not implemented |
| ☐ | `column-count` | ❌ | multi-column layout not implemented |
| ☐ | `column-width` | ❌ | multi-column layout not implemented |
| ☐ | `column-fill` | ❌ | multi-column layout not implemented |
| ☐ | `column-span` | ❌ | multi-column layout not implemented |
| ☐ | `column-wrap` | ❌ | multi-column layout not implemented |
| ☐ | `column-height` | ❌ | multi-column layout not implemented |
| ☐ | `column-rule` | ❌ | multi-column layout not implemented (`column-rule-break`/`-inset*`/`-visibility-items` sidebar props likewise) |
| ☐ | `column-rule-color` | ❌ | multi-column layout not implemented |
| ☐ | `column-rule-style` | ❌ | multi-column layout not implemented |
| ☐ | `column-rule-width` | ❌ | multi-column layout not implemented |

## 8 · Typography, Fonts & Text

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `direction` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `unicode-bidi` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `writing-mode` | ❌ | horizontal writing only; `direction: rtl` + logical props cover RTL |
| ☐ | `ruby-align` | ❌ | ruby layout not implemented |
| ☐ | `ruby-overhang` | ❌ | ruby layout not implemented |
| ☐ | `ruby-position` | ❌ | ruby layout not implemented |
| ☐ | `font` | ❌ | no shorthand; use `font-family`/`-size`/`-weight`/`-style`/`line-height` longhands |
| ☐ | `font-family` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-size-adjust` | ❌ | not exposed |
| ☐ | `font-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-weight` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-stretch` | ❌ | variable-font width axis not exposed (see also `font-width`) |
| ☐ | `font-width` | ❌ | variable-font width axis not exposed |
| ☐ | `font-kerning` | ❌ | not exposed; toggle via `font-feature-settings: "kern"` if needed |
| ☐ | `font-feature-settings` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-variation-settings` | ❌ | not exposed |
| ☐ | `font-language-override` | ❌ | not exposed |
| ☐ | `font-optical-sizing` | ❌ | not exposed |
| ☐ | `font-palette` | ❌ | `@font-palette-values` also skipped with diagnostic |
| ☐ | `font-smooth` | ❌ | non-standard hint; not exposed |
| ☐ | `font-synthesis` | ❌ | not exposed |
| ☐ | `font-synthesis-position` | ❌ | not exposed |
| ☐ | `font-synthesis-small-caps` | ❌ | not exposed |
| ☐ | `font-synthesis-style` | ❌ | not exposed |
| ☐ | `font-synthesis-weight` | ❌ | not exposed |
| ☐ | `font-variant` | ❌ | shorthand not exposed; use `font-variant-numeric` (✅) + `font-feature-settings` (✅) |
| ☐ | `font-variant-alternates` | ❌ | use `font-feature-settings` tags |
| ☐ | `font-variant-caps` | ❌ | use `text-transform` or `font-feature-settings` |
| ☐ | `font-variant-east-asian` | ❌ | use `font-feature-settings` tags |
| ☐ | `font-variant-emoji` | ❌ | not exposed |
| ☐ | `font-variant-ligatures` | ❌ | use `font-feature-settings` (`liga`/`clig` tags) |
| ☐ | `font-variant-numeric` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `font-variant-position` | ❌ | use `baseline-shift` (✅) |
| ☐ | `letter-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `word-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `line-height` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `line-height-step` | ❌ | not exposed |
| ☐ | `line-clamp` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-align` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-align-last` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `text-indent` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `text-justify` | ❌ | not exposed; `text-align: justify` (✅) is the available mode |
| ☐ | `text-overflow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-shadow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-transform` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-line` | ❌ | line set via `text-decoration` shorthand enum |
| ☐ | `text-decoration-skip` | ❌ | not exposed |
| ☐ | `text-decoration-skip-ink` | ❌ | not exposed |
| ☐ | `text-decoration-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-decoration-thickness` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `text-emphasis` | ❌ | not exposed |
| ☐ | `text-emphasis-color` | ❌ | not exposed |
| ☐ | `text-emphasis-position` | ❌ | not exposed |
| ☐ | `text-emphasis-style` | ❌ | not exposed |
| ☐ | `text-underline-offset` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `text-underline-position` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `text-wrap` | ⚠️ | modes `wrap`/`nowrap`/`balance`/`pretty`/`stable` (✅); sub-properties `text-wrap-mode`/`-style` are separate ❌ rows |
| ☐ | `text-wrap-mode` | ❌ | use `text-wrap` (⚠️) or `white-space` |
| ☐ | `text-wrap-style` | ❌ | use `text-wrap: balance|pretty|stable` |
| ☐ | `text-autospace` | ❌ | not exposed |
| ☐ | `text-box` | ❌ | not exposed |
| ☐ | `text-box-edge` | ❌ | not exposed |
| ☐ | `text-box-trim` | ❌ | not exposed |
| ☐ | `text-combine-upright` | ❌ | vertical text not implemented |
| ☐ | `text-orientation` | ❌ | vertical text not implemented |
| ☐ | `text-rendering` | ❌ | hint only in browsers; shaping is HarfBuzz-fixed |
| ☐ | `text-size-adjust` | ❌ | mobile viewport N/A; not exposed |
| ☐ | `text-spacing-trim` | ❌ | not exposed |
| ☐ | `white-space` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `white-space-collapse` | ❌ | whitespace mode via `white-space` (✅) |
| ☐ | `word-break` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `overflow-wrap` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `hyphens` | ❌ | no hyphenation exposed |
| ☐ | `hyphenate-character` | ❌ | no hyphenation exposed |
| ☐ | `hyphenate-limit-chars` | ❌ | no hyphenation exposed |
| ☐ | `hyphenate-limit-lines` | ❌ | no hyphenation exposed |
| ☐ | `hanging-punctuation` | ❌ | not exposed |
| ☐ | `vertical-align` | ⚠️ | table-cell alignment + inline keywords subset incl. `central`/`mathematical`; full inline formatting is partial (see css-styles §11) |
| ☐ | `baseline-shift` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `quotes` | ❌ | not exposed (`content` quote functions unsupported) |
| ☐ | `tab-size` | ❌ | not exposed on `Style` (terminal nodes handle tabs internally) |
| ☐ | `initial-letter` | ❌ | drop caps not implemented |
| ☐ | `line-break` | ❌ | line-breaking rules not exposed (HarfBuzz defaults) |

## 9 · Lists, Counters & Markers

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `list-style` | ❌ | no CSS marker styling; `ul`/`ol`/`li` are plain containers without generated bullets/numbers |
| ☐ | `list-style-image` | ❌ | no CSS marker styling |
| ☐ | `list-style-position` | ❌ | no CSS marker styling |
| ☐ | `list-style-type` | ❌ | no CSS marker styling |
| ☐ | `counter-increment` | ❌ | no generated counters (`content: counter()` unsupported) |
| ☐ | `counter-reset` | ❌ | no generated counters |
| ☐ | `counter-set` | ❌ | no generated counters |
| ☐ | `marker` | ❌ | CSS `::marker` also never matches (no list markers rendered) |
| ☐ | `marker-start` | ❌ | SVG attribute on `<svg>`/`<shape>` only, not `Style` (usvg/SMIL inside `<svg>` documents, not `Style`) |
| ☐ | `marker-mid` | ❌ | SVG attribute only, not `Style` |
| ☐ | `marker-end` | ❌ | SVG attribute only, not `Style` |

## 10 · Backgrounds, Borders, Outlines & Corner Shapes

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `background` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-blend-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-clip` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-image` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-origin` | ❌ | not exposed; `background-clip` (✅) covers the common case |
| ☐ | `background-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-position-x` | ❌ | use `background-position` shorthand (✅) |
| ☐ | `background-position-y` | ❌ | use `background-position` shorthand (✅) |
| ☐ | `background-repeat` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `background-repeat-x` | ❌ | use `background-repeat` keywords `repeat-x`/`repeat-y` (✅) |
| ☐ | `background-repeat-y` | ❌ | use `background-repeat` keywords (✅) |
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
| ☐ | `border-image` | ❌ | nine-patch border images not implemented |
| ☐ | `border-image-outset` | ❌ | not implemented |
| ☐ | `border-image-repeat` | ❌ | not implemented |
| ☐ | `border-image-slice` | ❌ | not implemented |
| ☐ | `border-image-source` | ❌ | not implemented |
| ☐ | `border-image-width` | ❌ | not implemented |
| ☐ | `outline` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-color` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-offset` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-style` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `outline-width` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `corner-shape` | ❌ | experimental (2025–26); use `border-radius` (+ logical corner radii ✅) |
| ☐ | `corner-block-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-block-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-inline-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-inline-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-start-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-start-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-end-start-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-end-end-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-top-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-bottom-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-top-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-top-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-bottom-right-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |
| ☐ | `corner-bottom-left-shape` | ❌ | not a typed `Style` field — accepted nowhere (validator warns on unknown style keys) |

## 11 · Effects: Opacity, Filters, Blending, Masking, Clipping & Media Fit

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `opacity` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `isolation` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `box-shadow` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `filter` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `backdrop-filter` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mix-blend-mode` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `clip` | ❌ | legacy `rect()` clipping; use `clip-path` (✅) |
| ☐ | `clip-path` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-image` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-size` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-repeat` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-type` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `mask-clip` | ❌ | not exposed; `mask`/`mask-image`/`-size`/`-position`/`-repeat`/`-type` are ✅ |
| ☐ | `mask-composite` | ❌ | not exposed (also `-webkit-mask-composite` ❌) |
| ☐ | `mask-mode` | ❌ | use `mask-type` (✅) |
| ☐ | `mask-origin` | ❌ | not exposed |
| ☐ | `mask-border` | ❌ | not implemented |
| ☐ | `mask-border-mode` | ❌ | not implemented |
| ☐ | `mask-border-outset` | ❌ | not implemented |
| ☐ | `mask-border-repeat` | ❌ | not implemented |
| ☐ | `mask-border-slice` | ❌ | not implemented |
| ☐ | `mask-border-source` | ❌ | not implemented |
| ☐ | `mask-border-width` | ❌ | not implemented |
| ☐ | `object-fit` | ⚠️ | `fill`/`contain`/`cover`/`none`; no `scale-down` |
| ☐ | `object-position` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `object-view-box` | ❌ | not exposed; use `object-fit`/`object-position` |
| ☐ | `image-rendering` | ❌ | not exposed; Skia sampling is fixed |
| ☐ | `image-orientation` | ❌ | not exposed |
| ☐ | `image-resolution` | ❌ | not exposed |
| ☐ | `shape-outside` | ❌ | text wrap-around shapes not implemented; use `clip-path` (✅) for clipping |
| ☐ | `shape-margin` | ❌ | not implemented (depends on `shape-outside`) |
| ☐ | `shape-image-threshold` | ❌ | not implemented (depends on `shape-outside`) |

## 12 · Transforms, Perspective & Motion Path

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `transform` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `transform-box` | ❌ | not exposed; `transform-origin` % resolve against the reference box |
| ☐ | `transform-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `transform-style` | ⚠️ | parsed into `Style.transform_style` (`flat`/`preserve-3d`) and accepted by validator, but currently a rendering no-op (not read by painter) |
| ☐ | `translate` | ❌ | individual transform property unsupported; use `transform: translate(...)` |
| ☐ | `scale` | ❌ | individual transform property unsupported; use `transform: scale(...)` |
| ☐ | `rotate` | ❌ | individual transform property unsupported; use `transform: rotate(...)` |
| ☐ | `perspective` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `perspective-origin` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `backface-visibility` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `offset` | ❌ | CSS motion path unsupported; use timeline path placement / SVG SMIL `<animateMotion>` instead |
| ☐ | `offset-anchor` | ❌ | CSS motion path unsupported |
| ☐ | `offset-distance` | ❌ | CSS motion path unsupported |
| ☐ | `offset-path` | ❌ | CSS motion path unsupported |
| ☐ | `offset-position` | ❌ | CSS motion path unsupported |
| ☐ | `offset-rotate` | ❌ | CSS motion path unsupported |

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
| ☐ | `transition` | ❌ | CSS transitions not evaluated; use `@keyframes`/`animations[]` (speech-synced) or node/scene `transition{}` objects |
| ☐ | `transition-behavior` | ❌ | CSS transitions not evaluated (see `transition`) |
| ☐ | `transition-delay` | ❌ | CSS transitions not evaluated; use `animation-delay`/`animations[].delay` |
| ☐ | `transition-duration` | ❌ | CSS transitions not evaluated; use `animation-duration` |
| ☐ | `transition-property` | ❌ | CSS transitions not evaluated |
| ☐ | `transition-timing-function` | ❌ | CSS transitions not evaluated; easings apply via `animation-timing-function`/`easing` fields |

## 14 · Containment, Container Queries & Content Visibility

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `contain` | ❌ | containment shorthand not a `Style` field; `container-type`/`-name` ✅ (see below) |
| ☐ | `container` | ❌ | no shorthand; use `container-type` + `container-name` (✅) |
| ☐ | `container-name` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `container-type` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `content-visibility` | ❌ | not exposed; every frame renders its nodes explicitly |

## 15 · Tables

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `border-collapse` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `border-spacing` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `caption-side` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |
| ☐ | `empty-cells` | ❌ | not exposed on table nodes |
| ☐ | `table-layout` | ✅ | typed `Style` field (`crates/j2v-types/src/style.rs`) |

## 16 · Vendor-Prefixed, Legacy & W3Schools-Only Names

| ☐ | Property | J2V | Notes |
| :---: | :--- | :---: | :--- |
| ☐ | `-webkit-box-reflect` | ❌ | reflections not rendered (mirror via duplicate node + transform if needed) |
| ☐ | `-webkit-border-before` | ❌ | use `border-block-start` (✅ logical) |
| ☐ | `-webkit-mask-box-image` | ❌ | use `mask-image` (✅) |
| ☐ | `-webkit-mask-composite` | ❌ | use plain `mask-composite` — also ❌ |
| ☐ | `-webkit-mask-position-x` | ❌ | use `mask-position` (✅) |
| ☐ | `-webkit-mask-position-y` | ❌ | use `mask-position` (✅) |
| ☐ | `-webkit-mask-repeat-x` | ❌ | use `mask-repeat` (✅) |
| ☐ | `-webkit-mask-repeat-y` | ❌ | use `mask-repeat` (✅) |
| ☐ | `-webkit-text-fill-color` | ❌ | not exposed; `background-clip: text` (✅) covers gradient text |
| ☐ | `-webkit-text-stroke` | ⚠️ 🔀 | accepted alias of `text-stroke` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStroke` in JSON objects for validator) |
| ☐ | `-webkit-text-stroke-color` | ⚠️ 🔀 | accepted alias of `text-stroke-color` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStrokeColor` in JSON objects for validator) |
| ☐ | `-webkit-text-stroke-width` | ⚠️ 🔀 | accepted alias of `text-stroke-width` (✅) in CSS stylesheets, declaration strings, and serde JSON (prefer `textStrokeWidth` in JSON objects for validator) |
| ☐ | `word-wrap` | ❌ | legacy name; use `overflow-wrap` (✅) |
| ☐ | `box-reflect` | ❌ | W3Schools unprefixed spelling of `-webkit-box-reflect`; also ❌ |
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

### Individual transform & motion-path properties — not implemented as CSS

| ☐ | Property | J2V | Use instead |
| :---: | :--- | :---: | :--- |
| ☐ | `translate` / `scale` / `rotate` | ❌ | `transform: translate()/scale()/rotate()` function chains |
| ☐ | `offset`, `offset-path`, `offset-distance`, `offset-position`, `offset-anchor`, `offset-rotate` | ❌ | timeline motion-path placement; SVG `<animateMotion>`/`<mpath>` inside `<svg>` |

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
