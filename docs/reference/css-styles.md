# CSS Styles Reference

> **Agent summary:** 220 properties, camelCase in style objects (`fontSize`), kebab-case allowed in stylesheet strings. Shared classes via top-level `styles[]` + `attrs.class`. Layout = flexbox/grid + box model. Native CSS `@keyframes` and 12 built-in animation utility classes. Agents: prefer `j2v styles search "<prop>"` / `search_styles` over reading this whole file; `j2v docs show agent/css-styles` for the cheatsheet.

The J2V rendering engine features a native, high-throughput CSS styling pipeline powered by **Taffy** (Flexbox and CSS Grid layout calculation) and **Google Skia** (hardware-accelerated 2D/3D graphics, typography, shaders, blend modes, visual filters, and CSS keyframe animation evaluation).

Styles are declared on any node via `"style"` as either a JSON object or a standard CSS declaration string. All property names use **`camelCase`** identifiers matching Rust serde definitions (standard `kebab-case` aliases are also accepted at parse time, including inside declaration strings). The engine supports **220 CSS properties**, including full CSS animation lifecycle properties and `@keyframes`.

---

## Units and Relative Value Resolution

The computed style pass (`crates/j2v-types/src/computed.rs`) resolves all relative lengths into absolute pixels (`Points`) or percentages at project load time before layout and rendering occur.

### Supported Length Units

| Unit | Example | Resolves Against | Description |
| :--- | :--- | :--- | :--- |
| `px` / number | `24`, `"24px"` | Direct value | Absolute pixels. Bare numbers in JSON default to pixels. |
| `%` | `"50%"` | Containing block dimension | Layout lengths resolve against parent box dimensions. `fontSize` resolves against parent font size. `lineHeight` converts to a multiplier (`"120%"` → `1.2`). |
| `em` | `"1.5em"` | Node's computed font size | Resolves against the element's own computed `fontSize`. When used directly on `fontSize`, resolves against the **parent's** computed font size. |
| `rem` | `"2rem"` | Root font size | Resolves against `meta.rootFontSize` (default: **16px**). |
| `vw` | `"50vw"` | Project viewport width | Resolves against `meta.width` (`50vw` in 1920×1080 = `960px`). |
| `vh` | `"50vh"` | Project viewport height | Resolves against `meta.height` (`50vh` in 1920×1080 = `540px`). |
| `vmin` | `"10vmin"` | Viewport minimum | Resolves against `min(width, height)` (`10vmin` in 1080p = `108px`). |
| `vmax` | `"10vmax"` | Viewport maximum | Resolves against `max(width, height)` (`10vmax` in 1080p = `192px`). |
| `pt` | `"72pt"` | Absolute (CSS Values 4) | Points: `1pt = 96/72 px` (`72pt` = `96px`). |
| `pc` | `"6pc"` | Absolute | Picas: `1pc = 16px`. |
| `cm` | `"2.54cm"` | Absolute | `1cm = 96/2.54 px` (`2.54cm` = `96px` = `1in`). |
| `mm` | `"25.4mm"` | Absolute | `1mm = 96/25.4 px`. |
| `in` | `"1in"` | Absolute | Inches at the CSS reference pixel: `1in = 96px`. |
| `q` | `"101.6q"` | Absolute | Quarter-millimetres: `1q = 96/101.6 px` (`40q` = `1cm`). |
| `ch` | `"10ch"` | Font-relative | Advance width of the `0` glyph, approximated as `0.5em` (font metrics are approximated, not shaped). |
| `ex` | `"1ex"` | Font-relative | x-height, approximated as `0.5em` (same approximation as `ch`). |
| `lh` | `"1lh"` | Font-relative | The element's own line-height (falls back to `1.2 × fontSize`). |
| `rlh` | `"1rlh"` | Root font-relative | The root element's line-height. |

> [!NOTE]
> Absolute units convert at the CSS reference pixel (`1in = 96px`). `ch`/`ex` are approximations (`0.5em`) because the engine does not shape-measure those font metrics; prefer `em`/`rem` for precise typographic sizing.

### Math Functions: `calc()`, `min()`, `max()`, `clamp()` & CSS Values 4

Length and angle values (in style objects, declaration strings, stylesheets, and `@keyframes`) may use the CSS Values 4 math functions, evaluated once at load time before layout:

```json
{ "style": { "width": "calc(50vw - 32px)", "fontSize": "clamp(20px, 3vw, 48px)", "padding": "calc(2rem + 8px)" } }
{ "style": { "width": "calc(100% - 48px)", "left": "calc(50% - 200px)", "height": "clamp(200px, 50% - 20px, 400px)" } }
{ "style": { "width": "round(10px, calc(50vw / 3))", "transform": "rotate(calc(45deg + 0.25turn))" } }
```

- **`calc(<expr>)`** — arithmetic with `+`, `-`, `*`, `/`, parentheses, and nested math calls. `*`/`/` bind tighter than `+`/`-`. Supported units inside expressions: `px`, `em`, `rem`, `vw`, `vh`, `vmin`, `vmax`, `ch`, `ex`, `lh`, `rlh`, `pt`, `pc`, `cm`, `mm`, `in`, `q`, `%`, and the angle units `deg`/`rad`/`turn` (also `grad`), plus unitless numbers.
- **`min(a, b, …)` / `max(a, b, …)`** — smallest/largest of one or more arguments.
- **`clamp(min, preferred, max)`** — exactly three arguments; equivalent to `max(min, min(preferred, max))`.
- **CSS Values 4 numeric functions** (all evaluated at load time): `abs()`, `sign()`, `round()` (nearest / `round(down|up|to-zero, …)` with an optional step), `mod()`, `rem()`, `pow()`, `sqrt()`, `hypot()`, `log()` (optional base), `exp()`, and the trigonometric family `sin()`, `cos()`, `tan()`, `asin()`, `acos()`, `atan()`, `atan2()` (angle results are in the expression's angle class; `sin(90deg)` etc. all work).
- **Math constants:** `pi` and `e` are available as unitless numbers inside any math expression (e.g. `calc(2 * pi * 24px)`).

Type rules (enforced at evaluation; a mismatched expression is left unresolved rather than guessed):

- Length units are converted to pixels first, so `calc(50vw - 2rem + 1em)` mixes freely. **Mixed-unit layout lengths are supported**: on layout length properties (`width`, `height`, `min/max*`, `flexBasis`, `top/right/bottom/left`, `margin*`, `padding*`, `gap*`, border widths), `%` may combine with `px`/`em`/`rem`/`vw`/`vh` — e.g. `width: calc(100% - 48px)`, `left: calc(50% - 200px)`, `clamp(200px, 50% - 20px, 400px)`. The expression is kept as a percentage-plus-pixels affine value and resolved by Taffy (`CalcArena`/`CalcHandle`) against the containing block at layout time; inside a `1000px` container, `calc(100% - 48px)` is exactly `952px`. Angles (`deg`/`rad`/`turn`/`grad`) form their own class and cannot mix with lengths or numbers, except that a bare `0` may combine with a length.
- `+` and `-` require both operands to be the same class (lengths, percentages, angles, or numbers), with the mixed-unit layout-length exception above. `*` requires at least one side to be a unitless number. `/` requires the divisor to be a unitless, **non-zero** number — division by zero (including `calc(10px / (5 - 5))`) leaves the expression unresolved and never panics. `min()`/`max()`/`clamp()` arguments must all share one class (with the same mixed-unit layout exception).

`grid` track `minmax(...)` and viewport units named `vmin(`/`vmax(` are never mistaken for the `min(`/`max(` functions.

### Runtime Clock Variables & Element Bounds Helpers

Styles, stylesheets, `@keyframes`, and `animations[].properties.*.from|to`
may reference built-in CSS custom properties via `var(--j2v-*)`:

- Global default clock: `--j2v-time`, `--j2v-frame` (same as `current_time()` / `current_frame()`).
- Explicit: `--j2v-node-time`, `--j2v-node-frame`, `--j2v-dt`, `--j2v-progress`,
  `--j2v-duration`, `--j2v-scene-time`, `--j2v-scene-frame`, `--j2v-scene-duration`,
  `--j2v-global-time`, `--j2v-global-frame`, `--j2v-total-duration`,
  `--j2v-total-frames`, `--j2v-fps`.

Element geometry can be read with `el(id, prop[, fallback])` (Taffy layout box,
pre-transform) and `el-visual(id, prop[, fallback])` (post-transform AABB).
`prop` is one of `x|left|y|top|right|bottom|width|w|height|h|cx|center-x|centerx|cy|center-y|centery|local-x|localx|local-y|localy`.
Ids may be quoted or unquoted; `#id:subtarget` selectors are supported.

```json
{
  "style": {
    "transform": "translateX(calc(var(--j2v-time) * 100px))",
    "opacity": "var(--j2v-progress)",
    "left": "calc(el('card', 'right') + 20px)",
    "top": "el-visual('target', 'cy', 0)"
  }
}
```

Time-varying references and dynamic-target `el(...)` pre-bake into
`BakedNodeFrames`; static `el(...)` resolves once after layout.

### Free-Form String Normalization

Relative units used within complex string properties—such as `transform`, `boxShadow`, `border`, `filter`, `background`, and CSS Grid track definitions—are parsed and normalized into pixel values via a structured tokenizer (AST-based, not regex) prior to rendering:

```json
{
  "style": {
    "transform": "translate(2rem, 5vh) scale(1.1)",
    "boxShadow": "0 0.5rem 2rem rgba(0, 0, 0, 0.5)"
  }
}
```

Strings containing `url(...)` declarations (such as data URIs or file paths) are preserved without modification.

### Project-Wide Defaults

Configure root typography and color baselines in `meta`:

```json
{
  "meta": {
    "title": "Corporate Video",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "rootFontSize": "18px",
    "rootColor": "#f8fafc"
  }
}
```

- **`rootFontSize`**: Sets the baseline for `rem` calculations (number or pixel string; default: `16px`).
- **`rootColor`**: Sets the root inherited text color across the entire project (default: `#ffffff`).

---

## The CSS Cascade and Inheritance

Text styling properties cascade down the node tree according to standard CSS inheritance rules:

$$\text{!important inline} > \text{!important stylesheet (unlayered, then layers reversed)} > \text{Inline Node Style} > \text{Stylesheets (layer order, specificity, source order)} > \text{Brand Theme} > \text{Tag User-Agent Defaults} > \text{Inherited Parent Style} > \text{Root Default}$$

See [Global Stylesheets](#global-stylesheets-projectstyles) below for the full layer/`!important` precedence list.

### Dual Inline Style Format

```json
{ "tag": "div", "style": { "display": "flex", "gap": 16, "color": "#fff" } }
{ "tag": "div", "style": "display: flex; gap: 16px; color: #fff;" }
{ "tag": "div", "style": "color: oklch(0.7 0.15 250); border: 2px solid color-mix(in oklch, red 50%, blue)" }
```

Declaration strings are parsed at load time (lightningcss) into the same typed `Style`. `={{ ... }}` reactive values are hoisted to `frameExprs` and never block parsing — a declaration like `"opacity: ={{ x }};"` keeps its static siblings inline and defers only that property to per-frame baking. Template instances accept the same string form in overriding `style` (`<ui-card style="color: #fff;">` merges declaration-wise, caller wins).

### Global Stylesheets (`project.styles`)

```json
{ "styles": [".card { background-color: oklab(0.6 0.1 0.05); color: #fff; }", "h1 { color: oklch(0.75 0.15 250); }"] }
```

Supported selectors (Selectors Level 4, matched at load time via `parcel_selectors` against the node tree):

- Simple: `*`, `tag`, `.class`, `#id`, `tag.class`, `.a.b`, comma groups. Class source: `attrs.class` / `attrs.className`.
- Combinators: descendant (`".card h1"`), child (`".card > h1"`), adjacent sibling (`".card + .card"`), general sibling (`".card ~ .card"`).
- Attributes: `[attr]`, `[attr="value"]`, and the other match operators (`~=`, `[attr*="…"]`, etc.) against `attrs`, including engine attributes such as `[role="..."]` / `[surface="..."]`. Attribute values come from `attrs` (e.g. `"attrs": { "data-featured": "true" }` matches `[data-featured="true"]`).
- Structural pseudo-classes: `:root` (scene root nodes), `:empty` (no children and no text content), `:first-child`, `:last-child`, `:only-child`, `:nth-child(an+b)` (including `odd`/`even` and plain integers), `:nth-last-child()`, `:nth-of-type()`, `:nth-last-of-type()`, `:first-of-type()`, `:last-of-type()` / `:only-of-type()`.
- **`An+B of S` filtering:** `:nth-child(2n of .card)`, `:nth-last-child(odd of li)`, and the `of S` form on `:nth-of-type()` count only siblings matching selector `S` (combinators inside `S` are not supported).
- **Relational `:has()`:** `.card:has(> .icon)` (child scope), `.card:has(.icon)` (any descendant), `.lead:has(+ p)` (next sibling), `.lead:has(~ .tail)` (later sibling) — including `:not(:has(...))` and `:has()` nested in `:is()`/`:where()`. Matched at load time against the static node tree.
- Functional groups: `:not(...)`, `:is(...)`, `:where()` (specificity-free), including nested combinations.

Specificity is `(id, class/attribute/pseudo-class, tag)` then source order. `:where()` contributes zero specificity; `:is()`/`:not()` take the specificity of their most specific argument.

Unsupported and never matched statically (each emits a validator diagnostic and that selector is skipped; sibling selectors in the same comma group still apply):

- Interactive/dynamic pseudo-classes: `:hover`, `:focus`, `:active`, `:visited`, `:focus-visible`, checked/disabled states, etc. (J2V has no pointer/focus state at render time).
- Pseudo-elements other than `::before`/`::after`: `::first-line`, `::first-letter`, `::marker`, `::selection`, etc. never match. `::before` and `::after` are supported as generated content — see [Generated Content](#generated-content-before--after).

At-rules in stylesheets (all evaluated once at load time against `meta`):

- **CSS Nesting:** nested rules with `&` (`& > .card`, `&.active`) flatten to the parent selector; a nested selector without `&` is an implicit descendant (`".deck { .card { … } }"` ≡ `".deck .card"`).
- **`@media`:** evaluated against the project viewport — `width`/`height` features (`min-width`, `max-width`, `min-height`, …), `orientation` (`landscape` when `width >= height`), and `aspect-ratio` (range/interval forms included). Non-matching blocks are dropped entirely.
- **`@supports`:** declaration conditions such as `@supports (display: flex)` (and `not`/`and`/`or` combinations) are checked against properties the engine actually accepts; custom-property declarations (`--x: …`) always parse. Matching blocks are unwrapped in place.
- **`@layer`:** declare order once (`@layer base, theme;`) or in blocks (`@layer base { … }`). For normal declarations, earlier-declared layers lose to later layers, which lose to unlayered rules; layer order beats specificity (a low-specificity rule in `theme` overrides a high-specificity rule in `base`). Within one layer: `(specificity, source order)`.
- **`!important`:** author `!important` declarations beat inline `node.style`, and invert layer order — unlayered `!important` first, then layers in reverse declaration order (earlier-declared layer wins); within a layer, `(specificity, source order)`. `!important` inside an inline declaration string beats stylesheet `!important`.
- **`@property`:** registers a custom property with `syntax`, `inherits`, and `initial-value` (`@property --brand { syntax: "<color>"; inherits: false; initial-value: #2563eb; }`). A registration whose `initial-value` does not match `syntax` is skipped with a diagnostic. Non-inheriting registrations (seeded from the registration's initial value) never copy a parent's value; inheriting ones behave like ordinary custom properties.
- **`@container`:** size queries against a container ancestor (`container-type: inline-size` or `size`, optionally named with `container-name`): `@container sidebar (min-width: 400px) { … }`. Supported features are `width`/`height`/`inline-size`/`block-size` comparisons (`min-`/`max-`, range forms). `style(...)` container queries are diagnosed and skipped. An element's own size never satisfies its own query — only ancestors count.

Full cascade precedence (lowest → highest): UA tag defaults & inherited parent values → brand theme (`theme.surfaces`/`theme.roles`) → built-in `.animate-*` sheet → layered author rules → unlayered author rules → inline `node.style` → `!important` author rules (unlayered, then layers reversed) → `!important` inline declarations.

### CSS Custom Properties (`--*` & `var()`)

Declare design tokens once and reference them anywhere a value is expected; resolution happens at load time (never in the Skia render loop):

```css
:root { --brand: #2563eb; --accent: #f97316; --gap: 24px; }
.card { border-color: var(--brand); padding: var(--gap); }
```

- **`:root` seeding:** custom properties declared on `:root` in a stylesheet are seeded onto every scene-root node and inherit down the whole tree.
- **Tree inheritance & per-node overrides:** a node's own `--*` declarations (style object `"--pad": "24px"` or declaration string `"--pad: 24px; padding: var(--pad);"`) overlay the inherited map for that node and its descendants only; siblings keep the parent value. Custom property values may themselves reference other custom properties (`--pad: calc(var(--gap) * 2)` resolves recursively; reference cycles fall back or drop the declaration — never loop).
- **Fallbacks:** `var(--token, fallback)` uses the fallback when `--token` is undefined or cyclic; fallbacks may nest (`var(--a, var(--b, #000))`) and may contain commas inside functions (`var(--shadow, 0 2px 8px rgba(0,0,0,0.5))`). A `var()` with no usable value drops that declaration.
- **Where `var()` works:** inline style objects, inline declaration strings, global stylesheets, free-form strings (`boxShadow`, `transform`, `border`, gradients…), and inside `@keyframes` (resolved against each animated node's inherited custom properties, so one keyframe rule can theme per node — `:root` tokens are the common case).
- Custom properties are consumed by the computed-style pass and never serialized into the typed `Style`. `${var}` template substitution is a separate, earlier mechanism — don't confuse the two.

### CSS-Wide Keywords (`inherit`, `initial`, `unset`, `revert`, `revert-layer`, `all`)

Any property — in style objects, declaration strings, or stylesheet rules — may take a CSS-wide keyword value, resolved once at load time during the computed-style pass (case-insensitive):

- **`inherit`** — take the parent's computed value (also the default behaviour for inherited properties like `color`).
- **`initial`** — reset to the property's initial value.
- **`unset`** — `inherit` for inherited properties, `initial` otherwise.
- **`revert`** — roll back to the pre-author-stylesheet value: the tag UA default / theme / inherited value, ignoring author rules (works in stylesheet rules and inline styles).
- **`revert-layer`** — roll back to the value from the previous cascade layer (or the pre-layer origin when in the first layer). `all: revert-layer` rolls back every property the rule touched; in later inline styles it rolls back to the stylesheet-cascade result below the declaring layer.
- **`all: <keyword>`** — applies the keyword to every property at once (`all: unset`, `all: inherit`, …); a per-property declaration wins over `all`, and `all` never applies to `direction` (per spec).

```json
{ "style": { "color": "inherit", "marginTop": "unset" } }
{ "styles": [".card { all: revert-layer; padding: 16px; }"] }
```

### Generated Content (`::before` / `::after`)

Stylesheet rules may target `::before` and `::after` (single-colon `:before`/`:after` also work). At load time each matching pseudo-element with a usable `content` declaration is synthesized once as a virtual child node — `::before` at index `0`, `::after` at the end — and carries the pseudo rule's styles. The originating element never receives the pseudo rule's own styles.

```css
.badge::before { content: "★ "; color: #f97316; }
.card::after { content: ""; position: absolute; width: 4px; height: 100%; background-color: #2563eb; }
.tag::before { content: attr(data-prefix); }
```

- **`content` forms:** quoted strings (`"★ "`, `""` for a decorative box, `'—'`), `attr(name)` resolved from the originating node's `attrs`, and space-separated concatenations of strings and `attr(...)` (e.g. `"[" attr(data-index) "] "`). `content: none` / `content: normal` (or no `content`) synthesizes nothing.
- **Virtual node shape:** a `span` for non-empty text, a `div` for empty `content: ""` (sized by its own `width`/`height`); tagged `_pseudo: "before"|"after"` in `attrs`. Re-running the stylesheet cascade never duplicates it.
- **Selector isolation:** matching happens against the original tree, so synthesized nodes never affect `:first-child` / `:nth-child` / `:empty` results for real elements.
- **Replaced elements:** `::before`/`::after` are not synthesized on void/replaced tags (`img`, `image`, `video`, `svg`, `chart`, `lottie`, `3d`, `particles`, `narrator`, `presenter`, …).
- Generated nodes inherit like any child (parent `color`, `fontSize`, `--*` tokens) and may themselves use `var()`/`calc()`.

### CSS Logical Properties & RTL

Direction-aware logical properties resolve against the node's inherited `direction` (`"ltr"` default, `"rtl"` flips inline start/end). Direction-independent ones expand at parse time; direction-dependent ones (`*Inline*`, logical border radii, `textAlign: "start"|"end"`) are resolved in the computed-style pass — no duplicate logical fields exist on `Style`, and `var()`/mixed-unit `calc()` work inside them.

| Logical property (kebab / camelCase object) | LTR maps to | RTL maps to |
| :--- | :--- | :--- |
| `inline-size` / `inlineSize`, `min-`/`max-inline-size` | `width`, `min/max-width` | same |
| `block-size` / `blockSize`, `min-`/`max-block-size` | `height`, `min/max-height` | same |
| `inset` (1–4 values), `inset-block[-start|-end]` | `top/right/bottom/left`, `top/bottom` | same |
| `inset-inline[-start|-end]` | `left`/`right` | `right`/`left` |
| `margin-block`, `padding-block` (+`-start`/`-end`) | `margin-top/bottom`, `padding-top/bottom` | same |
| `margin-inline`, `padding-inline` (+`-start`/`-end`) | `margin-left/right`, `padding-left/right` | swapped |
| `border-block*`, `border-inline*` (+`-width`/`-style`/`-color`) | `border-top/bottom*`, `border-left/right*` | inline swapped |
| `border-start-start-radius` etc. (`borderStartStartRadius`, `borderStartEndRadius`, `borderEndStartRadius`, `borderEndEndRadius`) | `border-top-left-radius`, `border-top-right-radius`, `border-bottom-left-radius`, `border-bottom-right-radius` | inline swapped |
| `text-align: start` / `end` (`textAlign: "start"`) | `left` / `right` | `right` / `left` |

```css
/* stylesheet form */
.rtl-box { direction: rtl; }
.rtl-box .label { padding-inline-start: 24px; border-inline-start: 4px solid #2563eb; text-align: start; }
```

```json
{ "style": { "direction": "rtl", "marginInlineStart": "10px", "paddingInline": "8px 16px", "inlineSize": "calc(100% - var(--gutter))" } }
```

### Advanced Color (CSS Color 4 via linebender/color)

Supported: hex, legacy + modern `rgb(r g b / a)`, `hsl()`, `oklab()`, `oklch()`, `color(display-p3 ...)`, `color-mix(in oklch, ...)`, all 148 named colors (incl. `rebeccapurple`). Out-of-gamut channel values are clamped to sRGB per channel for Skia (hue may shift for extreme P3 colors; keep critical brand colors in-gamut). Example keyframe animation:

```json
{ "trigger": "0s", "duration": "2s", "colorSpace": "oklch", "hue": "shorter",
  "properties": { "color": { "from": "oklch(0.7 0.15 20)", "to": "oklch(0.7 0.15 280)" } } }
```

`colorSpace`: `"oklab"` (default), `"oklch"`, `"hsl"`. `hue`: `"shorter"` (default), `"longer"`, `"increasing"`, `"decreasing"`. Interpolation is gamma-accurate with premultiplied alpha (no dark fringing).

### Inherited Properties

The following properties automatically propagate to child nodes unless explicitly overridden:

- `color`
- `fontFamily`
- `fontSize`
- `fontWeight`
- `fontStyle`
- `lineHeight`
- `letterSpacing`
- `wordSpacing`
- `textAlign`
- `direction`
- `textTransform`
- `fontVariantNumeric`
- `fontFeatureSettings`
- `textShadow`
- `whiteSpace`
- `wordBreak`
- `overflowWrap`
- `visibility`

### Tag User-Agent (UA) Defaults

Heading and typographic elements specify default ratios relative to the parent font size:

| Tag | UA `fontSize` Ratio | UA `fontWeight` | UA `fontStyle` | UA `textAlign` |
| :--- | :--- | :--- | :--- | :--- |
| `h1` | `2.0em` (32px at 16px root) | `700` | Normal | Inherit |
| `h2` | `1.5em` (24px at 16px root) | `700` | Normal | Inherit |
| `h3` | `1.17em` (~18.7px) | `700` | Normal | Inherit |
| `h4` | `1.0em` (16px) | `700` | Normal | Inherit |
| `h5` | `0.83em` (~13.3px) | `700` | Normal | Inherit |
| `h6` | `0.67em` (~10.7px) | `700` | Normal | Inherit |
| `strong`, `b` | Inherit | `700` | Inherit | Inherit |
| `em`, `i` | Inherit | Inherit | `italic` | Inherit |
| `th` | Inherit | `700` | Inherit | `center` |
| `caption` | Inherit | Inherit | Inherit | `center` |

### Engine Node Isolation

Special engine-rendered nodes (`chart`, `kpi`, `rich-code`, `terminal`, `counter`, `progress`, `qrcode`, `math`, `typst`, `3d`, `lottie`, `ticker`, `callout`, `waveform`, `captions`) define their own internal typography defaults (for example, `ticker` defaults to 24px, `counter` to 32px / 700 bold). Inherited parent font metrics do not overwrite these defaults. Setting `fontSize` or `fontWeight` directly on the node explicitly overrides the internal preset.

---

## 1. Box Model & Dimensions

Controls width, height, aspect ratio, and sizing calculation models.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `width` | Length / Auto | `px`, `%`, `em`, `rem`, `vw`, `"auto"`; declaration strings also accept `"min-content"`, `"max-content"`, `"fit-content(...)"`, `"stretch"` (kept raw; layout reads them as `auto`) | `"auto"` | Box width constraint. Under the default `content-box` model this is the *content* width — padding and borders add on top (a `width: "500px"` box with `padding: "20px"` and a `2px` border paints `544px` wide). |
| `height` | Length / Auto | `px`, `%`, `em`, `rem`, `vh`, `"auto"` | `"auto"` | Box height constraint (same content-box rule as `width`). |
| `minWidth` | Length / Auto | `px`, `%`, `em`, `rem`, `vw`, `"auto"` | `"auto"` | Minimum box width boundary. |
| `minHeight` | Length / Auto | `px`, `%`, `em`, `rem`, `vh`, `"auto"` | `"auto"` | Minimum box height boundary. |
| `maxWidth` | Length / Auto | `px`, `%`, `em`, `rem`, `vw`, `"auto"` | `"auto"` | Maximum box width boundary. |
| `maxHeight` | Length / Auto | `px`, `%`, `em`, `rem`, `vh`, `"auto"` | `"auto"` | Maximum box height boundary. |
| `aspectRatio` | Float / String | `"16/9"`, `"16:9"`, `"1/1"`, `"4/3"`, `1.7778` | None | Enforces width-to-height ratio during layout. |
| `boxSizing` | Enum | `"content-box"`, `"border-box"` | `"content-box"` | Sizing model; `"border-box"` includes padding and borders in width/height. Default matches CSS: `width`/`height` set the content box and padding/borders grow the painted box. Never combine `width: "100%"` with horizontal `padding` under `content-box` — it overflows; switch to `"border-box"` for full-bleed padded panels. |

### Box Model Example

```json
{
  "tag": "div",
  "style": {
    "width": "640px",
    "aspectRatio": "16/9",
    "maxWidth": "90vw",
    "boxSizing": "border-box",
    "padding": "24px"
  }
}
```

---

## 2. Spacing & Margins

Controls inner padding, outer margins, and layout gaps.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `padding` | Shorthand | `"20px"`, `"10px 20px"`, `"10px 20px 15px 5px"` | `0` | Uniform or 2/4-value inset padding shorthand. |
| `paddingTop` | Length / % | Pixels, percentage, relative units | `0` | Top inner padding. |
| `paddingRight` | Length / % | Pixels, percentage, relative units | `0` | Right inner padding. |
| `paddingBottom`| Length / % | Pixels, percentage, relative units | `0` | Bottom inner padding. |
| `paddingLeft` | Length / % | Pixels, percentage, relative units | `0` | Left inner padding. |
| `margin` | Shorthand | `"auto"`, `0`, `"0 auto"`, `"24px"`, `"10px 20px"` | `0` | Uniform or 2/4-value outer margin. `"auto"` centers items. |
| `marginTop` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `0` | Top outer margin. |
| `marginRight` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `0` | Right outer margin. |
| `marginBottom`| Length / Auto | Pixels, percentage, relative units, `"auto"` | `0` | Bottom outer margin. |
| `marginLeft` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `0` | Left outer margin. |
| `gap` | Length / % | Pixels, percentage, relative units; declaration strings also accept the 2-value form `"10px 20%"` (`<row-gap> <column-gap>`, `normal` per axis) | `0` | Shorthand gap between flex items or grid tracks. |
| `rowGap` | Length / % | Pixels, percentage, relative units | `0` | Vertical spacing between rows. |
| `columnGap` | Length / % | Pixels, percentage, relative units | `0` | Horizontal spacing between columns. |
| `gridGap` | Length / % | Pixels, percentage, relative units | `0` | Alias for `gap`. |
| `gridRowGap` | Length / % | Pixels, percentage, relative units | `0` | Alias for `rowGap`. |
| `gridColumnGap` | Length / % | Pixels, percentage, relative units | `0` | Alias for `columnGap`. |

---

## 3. Layout & Flexbox

Declarative container layout powered by Taffy.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `display` | Enum | `"flex"`, `"inline-flex"`, `"grid"`, `"inline-grid"`, `"block"`, `"flow-root"`, `"contents"`, `"inline"`, `"inline-block"`, `"list-item"`, `"table"`, `"inline-table"`, `"table-row-group"`, `"table-header-group"`, `"table-footer-group"`, `"table-row"`, `"table-column-group"`, `"table-column"`, `"table-cell"`, `"table-caption"`, `"run-in"`, `"ruby"`, `"ruby-base"`, `"ruby-text"`, `"none"` | `"flex"` | Formatting context. Containers default to flex (an omitted `display` keeps the historical vertical-flex behaviour). `"block"`/`"flow-root"` use real block layout (auto width fill, vertical margin collapsing, `margin: 0 auto` centering) when no flex properties are set; with flex properties they stay flex for backwards compatibility. `"contents"` generates no box — children participate directly in the parent's formatting context. `"inline"`/`"inline-block"` flow inline inside a text container (sharing one line box with surrounding inline siblings and wrapping together). `"none"` removes from layout. |
| `flexDirection` | Enum | `"row"`, `"column"`, `"rowReverse"`, `"columnReverse"` | `"row"` | Direction of the main axis. |
| `flexWrap` | Enum | `"nowrap"`, `"wrap"`, `"wrapReverse"` | `"nowrap"` | Multi-line wrapping behavior. |
| `justifyContent`| Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"spaceEvenly"` | `"flexStart"` | Main-axis alignment of children. |
| `alignItems` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"stretch"` | Cross-axis alignment for all items in the container. |
| `alignSelf` | Enum | `"auto"`, `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"auto"` | Overrides container `alignItems` for an individual child. |
| `alignContent` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"spaceEvenly"`, `"stretch"` | `"stretch"` | Cross-axis alignment of multi-line tracks. |
| `flexGrow` | Float | Floating-point number $\ge 0.0$ | `0.0` | Factor distributing excess main-axis space. |
| `flexShrink` | Float | Floating-point number $\ge 0.0$ | `1.0` | Factor shrinking items when space is insufficient. |
| `flexBasis` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Initial main size before growing or shrinking. |
| `flex` | Shorthand | `"1"`, `"0 0 auto"`, `"1 1 200px"`, `1` | None | Combined shorthand for grow, shrink, and basis. |
| `order` | Integer | Signed integer (`-1`, `0`, `1`, `10`) | `0` | Controls visual display and layout sequence. |
| `flexFlow` | Shorthand | `"row wrap"`, `"column nowrap"` | None | Combined shorthand for `flexDirection` + `flexWrap`; expanded at parse time. |
| `placeContent` | Shorthand | `"center"`, `"space-between stretch"` | None | Combined shorthand for `alignContent` + `justifyContent`; expanded at parse time. |
| `placeItems` | Shorthand | `"center"`, `"start stretch"` | None | Combined shorthand for `alignItems` + `justifyItems`; expanded at parse time. |
| `placeSelf` | Shorthand | `"center"`, `"end auto"` | None | Combined shorthand for `alignSelf` + `justifySelf`; expanded at parse time. |

### Flexbox Example

```json
{
  "tag": "flex",
  "style": {
    "display": "flex",
    "flexDirection": "row",
    "justifyContent": "spaceBetween",
    "alignItems": "center",
    "gap": "20px",
    "padding": "32px",
    "width": "100%"
  }
}
```

---

## 4. CSS Grid Layout

Two-dimensional grid track layout and placement.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `gridTemplateColumns` | String | Track list: `"1fr 1fr"`, `"300px 1fr"`, `"repeat(3, 1fr)"`, `"repeat(auto-fit, minmax(200px, 1fr))"` | Explicit column track sizes. |
| `gridTemplateRows` | String | Track list: `"auto 1fr"`, `"repeat(2, 120px)"`, `"1fr 2fr"` | Explicit row track sizes. |
| `gridTemplateAreas` | String / Array | Row array `["header header", "sidebar content"]` or string `"\"header header\" \"sidebar content\""` | Named grid area mapping. |
| `gridArea` | String | Area name (`"header"`) or 4-line placement (`"1 / 1 / 3 / 3"`) | Assigns node to a named area or coordinate rectangle. |
| `gridColumn` | String | `"1 / span 2"`, `"span 2"`, `"1 / 3"`, `"2"` | Column start and span shorthand. |
| `gridRow` | String | `"1 / span 2"`, `"2"`, `"span 3"` | Row start and span shorthand. |
| `gridColumnStart` | Integer / String | Line index (`1`), `"span 2"`, `"auto"` | Grid column start boundary line. |
| `gridColumnEnd` | Integer / String | Line index (`3`), `"span 1"`, `"auto"` | Grid column end boundary line. |
| `gridRowStart` | Integer / String | Line index (`1`), `"span 2"`, `"auto"` | Grid row start boundary line. |
| `gridRowEnd` | Integer / String | Line index (`2`), `"span 1"`, `"auto"` | Grid row end boundary line. |
| `gridAutoColumns` | String | Track sizing list: `"auto"`, `"1fr"`, `"200px"` | Implicit column track dimensions. |
| `gridAutoRows` | String | Track sizing list: `"auto"`, `"1fr"`, `"150px"` | Implicit row track dimensions. |
| `gridAutoFlow` | Enum | `"row"`, `"column"`, `"rowDense"`, `"columnDense"` | Auto-placement packing algorithm. |
| `justifyItems` | Enum | `"start"`, `"center"`, `"end"`, `"stretch"`, `"baseline"` | Inline alignment of children inside their grid cells. |
| `justifySelf` | Enum | `"auto"`, `"start"`, `"center"`, `"end"`, `"stretch"`, `"baseline"` | Overrides container `justifyItems` on an individual child. |
| `grid` | Shorthand | Template + auto-flow + gap components | Combined grid shorthand; expanded to `gridTemplate*`/`gridAuto*`/`gap` at parse time. |
| `gridTemplate` | Shorthand | `"\"a a\" 80px / 1fr 1fr"`, `"none"` | Combined shorthand for `gridTemplateRows` + `gridTemplateColumns` + `gridTemplateAreas`; expanded at parse time. |

### Grid Example

```json
{
  "tag": "grid",
  "style": {
    "display": "grid",
    "gridTemplateColumns": "320px 1fr",
    "gridTemplateRows": "80px 1fr 60px",
    "gridTemplateAreas": [
      "header  header",
      "sidebar content",
      "footer  footer"
    ],
    "gap": "24px",
    "width": "100%",
    "height": "100%"
  },
  "children": [
    { "tag": "div", "style": { "gridArea": "header" } },
    { "tag": "div", "style": { "gridArea": "sidebar" } },
    { "tag": "div", "style": { "gridArea": "content" } },
    { "tag": "div", "style": { "gridArea": "footer" } }
  ]
}
```

---

## 5. Positioning & Coordinates

Controls whether elements follow the natural layout flow or are placed at absolute canvas coordinates.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `position` | Enum | `"static"`, `"relative"`, `"absolute"`, `"fixed"`, `"sticky"` | `"relative"` | Positioning context. `"absolute"` removes the node from layout flow. `"fixed"` anchors to the **viewport** (the `width × height` video canvas) regardless of nesting — `top`/`right`/`bottom`/`left` and `%` sizes resolve against the canvas. `"sticky"` behaves like `"relative"` (no scrolling in rendered frames). |
| `top` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Vertical offset from top edge of reference container. |
| `right` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Horizontal offset from right edge of reference container. |
| `bottom` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Vertical offset from bottom edge of reference container. |
| `left` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Horizontal offset from left edge of reference container. |
| `x` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Alias for `left`. |
| `y` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Alias for `top`. |
| `zIndex` | Integer | Signed integer (`-10` to `9999`) | `0` | Visual stacking order along the z-axis among sibling nodes. |
| `visibility` | Enum | `"visible"`, `"hidden"`, `"collapse"` | `"visible"` | `"hidden"` skips painting while preserving calculated layout dimensions. |
| `overflowInline` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Logical overflow; resolves to `overflowX`/`overflowY` against `direction` in the computed pass. |
| `overflowBlock` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Logical overflow; resolves against `direction` like `overflowInline`. |
| `container` | Shorthand | `"sidebar / inline-size"` | None | Combined shorthand for `containerType` + `containerName`; expanded at parse time. |

---

## 6. Typography & Text

Text shaping is executed via **HarfBuzz** and **Skia SkParagraph**, supporting multi-language scripts, OpenType font features, and multi-line kinetic typography.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `color` | Color | Hex (`"#ffffff"`), RGB (`"rgba(255,255,255,0.9)"`), named | Inherited | Text foreground fill color. Defaults to root color or `#ffffff`. |
| `fontSize` | Length | Pixels (`32`, `"32px"`), percentage, relative (`"2rem"`, `"4vh"`) | Inherited / 16px | Font glyph rasterization size. |
| `fontFamily` | String | Family name: `"Google Sans"`, `"Inter"`, `"Noto Sans Mono"` | Inherited / `"Google Sans"` | Font family name registered in the engine or system. |
| `fontWeight` | Weight | Numeric (`100`..`900`), named (`"normal"`, `"bold"`, `"bolder"`, `"lighter"`) | Inherited / 400 | Typographic weight (400 = regular, 700 = bold). |
| `fontStyle` | Enum | `"normal"`, `"italic"`, `"oblique"` | Inherited / `"normal"` | Font posture slant. |
| `lineHeight` | Length / Multiplier | Pixels (`"48px"`), multiplier (`1.4`), percentage (`"140%"`) | None | Distance between text baselines. Multipliers scale with font size. |
| `letterSpacing`| Length | Pixels (`"-0.5px"`, `"2px"`), relative units (`"0.05em"`) | `0` | Kerning adjustment between character glyphs. |
| `wordSpacing` | Length | Pixels (`"4px"`), relative units (`"0.2em"`) | `0` | Additional horizontal spacing between word boundaries. |
| `textAlign` | Enum | `"left"`, `"center"`, `"right"`, `"justify"`, `"start"`, `"end"` | Inherited / `"left"` | Horizontal text alignment. `"start"`/`"end"` resolve against inherited `direction` (`start` = left in LTR, right in RTL) — see [CSS Logical Properties](#css-logical-properties--rtl). |
| `direction` | Enum | `"ltr"`, `"rtl"` | Inherited / `"ltr"` | Primary script direction (Left-to-Right or Right-to-Left). |
| `textTransform`| Enum | `"none"`, `"uppercase"`, `"lowercase"`, `"capitalize"` | `"none"` | Dynamic glyph casing transform. |
| `whiteSpace` | Enum | `"normal"`, `"nowrap"`, `"pre"`, `"pre-wrap"`, `"pre-line"` | `"normal"` | Whitespace collapsing and line wrapping behavior. |
| `textWrap` | Enum | `"wrap"`, `"nowrap"`, `"balance"`, `"pretty"`, `"stable"` | `"wrap"` | Wrapping strategy (`"balance"` equalizes line lengths; `"stable"` avoids line-break shifts as content changes). |
| `textOverflow` | Enum | `"clip"`, `"ellipsis"` | `"clip"` | Truncation visual indicator when text overflows box bounds. |
| `lineClamp` | Integer | Positive integer (`1`, `2`, `3`) | None | Maximum visible lines before truncating with an ellipsis. |
| `maxLines` | Integer | Positive integer (`1`, `2`, `3`) | None | Alias for `lineClamp`. |
| `baselineShift`| Length | Pixels (`"-4px"`, `"6px"`), relative units | `0` | Vertical offset relative to baseline (subscript/superscript). |
| `textDecoration` | Enum | `"none"`, `"underline"`, `"line-through"`, `"overline"` | `"none"` | Typographic line decoration. |
| `textDecorationStyle` | Enum | `"solid"`, `"double"`, `"dotted"`, `"dashed"`, `"wavy"` | `"solid"` | Line pattern for text decoration. |
| `textDecorationColor` | Color | Any valid color string | Inherited `color` | Color of the text decoration line. |
| `textDecorationThickness` | Length | Pixels (`"2px"`, `1.5`) | Auto | Stroke thickness of the text decoration line. |
| `textStroke` | Shorthand | `"2px #000000"`, `"1px white"` (alias: `-webkit-text-stroke`) | None | Text glyph outline stroke width and color. |
| `textStrokeWidth` | Length | Pixels (`"2px"`, `1.5`) | `0` | Text outline stroke width. |
| `textStrokeColor` | Color | Any valid color string | Inherited `color` | Text outline stroke color. |
| `textShadow` | String | `"0 2px 8px rgba(0,0,0,0.8)"`, comma-delimited multiple shadows | None | Gaussian blur or drop shadow behind text glyphs. |
| `fontVariantNumeric` | Enum | `"normal"`, `"tabular-nums"`, `"proportional-nums"`, `"oldstyle-nums"`, `"lining-nums"`, `"diagonal-fractions"`, `"stacked-fractions"`, `"ordinal"`, `"slashed-zero"` | `"normal"` | OpenType numeric figure layout (use `"tabular-nums"` for tickers/counters). |
| `fontFeatureSettings` | String | OpenType tags: `"\"tnum\" 1, \"zero\" 1"`, `"\"ss01\" 1"` | None | Low-level OpenType feature switch string. |
| `wordBreak` | Enum | `"normal"`, `"break-all"`, `"keep-all"`, `"break-word"` | `"normal"` | Word break boundary rules. |
| `overflowWrap` | Enum | `"normal"`, `"break-word"`, `"anywhere"` | `"normal"` | Injects break opportunities into long unbroken tokens (e.g. URLs). |
| `wordWrap` | Enum | Same values as `overflowWrap` | `"normal"` | Legacy alias spelling of `overflowWrap`, accepted at parse time. |
| `font` | Shorthand | `"italic bold 24px/1.4 Inter"`, `"16px sans-serif"` | None | Font shorthand; expands to family/size/weight/style/line-height longhands at parse time. |
| `fontStretch` | Percentage | `"75%"`, `"125%"`, numeric keywords (`condensed`…`expanded`) | Inherited | Variable-font width axis forwarded to the paragraph font style. |
| `fontWidth` | Percentage / Enum | Same values as `fontStretch` | Inherited | Alias setter for the variable-font width axis. |
| `fontKerning` | Enum | `"normal"`, `"none"`, `"auto"` | `"normal"` | Toggles the `kern` OpenType feature (`"none"` disables kerning pairs). |
| `fontVariant` | Shorthand | `"small-caps tabular-nums"`, `"normal"` | None | Expands to `fontVariantCaps`/`fontVariantLigatures`/`fontVariantNumeric` at parse time. |
| `fontVariantCaps` | Enum | `"normal"`, `"small-caps"`, `"all-small-caps"`, `"petite-caps"`, `"unicase"`, `"titling-caps"` | Inherited | Caps variant mapped to OpenType features in paragraph shaping. |
| `fontVariantLigatures` | Enum | `"normal"`, `"none"`, `"common-ligatures"`, `"no-common-ligatures"`, `"discretionary-ligatures"`, `"historical-ligatures"` | Inherited | Ligature control mapped to `liga`/`clig` features in paragraph shaping. |
| `fontVariationSettings` | String | `"\"wght\" 900, \"wdth\" 90"`, `"normal"` | None | Variable-font axes. The cloned typeface is served through a variation font collection, so SkParagraph shaping uses the requested design coordinates. |
| `textIndent` | Length / % | Pixels (`"40px"`), percentage of containing block | `0` | First-line indent, applied as leading space-width units in paragraph shaping. |
| `textAlignLast` | Enum | `"auto"`, `"left"`, `"center"`, `"right"`, `"justify"`, `"start"`, `"end"` | Inherited (`textAlign`) | Alignment of the last (potentially short) line of a block. |
| `textDecorationLine` | Enum | `"none"`, `"underline"`, `"overline"`, `"line-through"` (space-separated combos) | `"none"` | Decoration line set independent of the `textDecoration` shorthand. |
| `textUnderlineOffset` | Length / `"auto"` | Pixels (`"4px"`), percentage | `"auto"` | Distance from the text baseline down to the underline. |
| `textUnderlinePosition` | Enum | `"auto"`, `"alphabetic"`, `"under"`, `"from-font"` | `"auto"` | Underline placement mode in paragraph shaping. |
| `textDecorationSkipInk` | Enum / `"auto"` | `"auto"`, `"none"`, `"all"`, `"ink"` | `"auto"` | Whether underlines skip descender ink in paragraph shaping. |
| `textWrapMode` | Enum | `"wrap"`, `"nowrap"` | `"wrap"` | Longhand of `textWrap` controlling whether wrapping occurs. |
| `textWrapStyle` | Enum | `"auto"`, `"balance"`, `"pretty"`, `"stable"` | `"auto"` | Longhand of `textWrap` selecting the line-breaking strategy. |
| `whiteSpaceCollapse` | Enum | `"collapse"`, `"preserve"`, `"preserve-breaks"`, `"break-spaces"` | Inherited (from `whiteSpace`) | Whitespace-collapsing mode combined with `whiteSpace`. |
| `tabSize` | Length / Number | Pixels (`"32px"`), space count (`4`) | `8` spaces | Tab advance in text nodes; tabs expand to the configured stop width. |
| `webkitTextFillColor` | Color | Any valid color, incl. `"transparent"` | Inherited `color` | Glyph fill override (CSS `-webkit-text-fill-color`). With `textStroke`, `"transparent"` paints hollow outlined text. |

### Typography Example

```json
{
  "tag": "h1",
  "content": "FINANCIAL UPDATE",
  "style": {
    "fontFamily": "Inter",
    "fontSize": "64px",
    "fontWeight": 900,
    "letterSpacing": "2px",
    "textTransform": "uppercase",
    "color": "#ffffff",
    "textStroke": "2px #0f172a",
    "textShadow": "0 8px 24px rgba(0, 0, 0, 0.75)",
    "fontVariantNumeric": "tabular-nums"
  }
}
```

### Lists, Counters & Multi-Column Layout

Generated content for editorial video layouts: `ul`/`ol` markers, CSS
counters (`counter-reset`/`counter-increment`/`counter-set` evaluated in
document order at load time, `content: counter(...)`/`counters(...)` in
`::before`/`::after`), and balanced multi-column tracks (children flow
across column tracks; `columnRule` paints a divider centred in each gap).

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `listStyle` | Shorthand | `"square inside"`, `"decimal"`, `"none"` | None | Expands to `listStyleType` + `listStylePosition` + `listStyleImage` at parse time. |
| `listStyleType` | String | `"disc"`, `"circle"`, `"square"`, `"decimal"`, `"lower-roman"`, `"upper-alpha"`, `"none"`, custom string | Inherited (UA: `disc`/`decimal`) | Marker style for `li`/`display: list-item`; synthesized into item content or a marker box at load time. |
| `listStylePosition` | Enum | `"outside"`, `"inside"` | `"outside"` | Marker placement relative to the item text. |
| `listStyleImage` | String | `"url(...)"`, `"none"` | `"none"` | Image marker, synthesized as a leading marker box. |
| `counterReset` | String | `"step 0"`, `"chapter 1, section 0"` | None | Creates/resets named counters in document order at load time. |
| `counterIncrement` | String | `"step"`, `"step 2"`, `"reversed(step)"` | None | Increments counters before `content: counter()` resolves. |
| `counterSet` | String | `"step 5"` | None | Sets counter values (before increments) in document order. |
| `columns` | Shorthand | `"2"`, `"200px"`, `"2 200px"` | None | Expands to `columnCount` + `columnWidth` at parse time. |
| `columnCount` | String / Integer | Positive integer (`2`), `"auto"` | `"auto"` | Number of balanced column tracks. |
| `columnWidth` | Length | Pixels (`"200px"`) | `"auto"` | Minimum column width; drives auto-fill tracks when `columnCount` is unset. |
| `columnRule` | Shorthand | `"2px solid #ff0000"`, `"none"` | None | Expands to `columnRuleWidth` + `columnRuleStyle` + `columnRuleColor` at parse time. |
| `columnRuleWidth` | String | `"thin"`, `"medium"`, `"thick"`, pixels | `"medium"` | Rule thickness in each column gap. |
| `columnRuleStyle` | Enum | Border styles (`"solid"`, `"dashed"`, …), `"none"` | `"none"` | Rule line style; `"none"` paints nothing. |
| `columnRuleColor` | Color | Any valid color | Inherited `color` | Rule colour. |
| `columnSpan` | Enum | `"none"`, `"all"` | `"none"` | `"all"` makes the item span every column track. |

---

## 7. Backgrounds, Surfaces & Shapes

Visual surfaces, solid colors, CSS gradients, procedural textures, and corner radii.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `backgroundColor` | Color | Hex, RGB, RGBA, named color | `transparent` | Solid color surface fill. |
| `background` | Shorthand | Color, gradient string, procedural pattern, or `url(...)` | None | Unified background fill shorthand. |
| `backgroundImage` | String | Comma-separated **layers**: `url(...)`, `linear-gradient(...)`, `radial-gradient(...)`, `conic-gradient(...)`, `repeating-*-gradient(...)`, procedural pattern | None | Background graphic, gradient, or procedural texture. Multiple layers stack (see Multi-Layer Backgrounds). |
| `backgroundSize` | String | `"cover"`, `"contain"`, `"auto"`, `"100% 100%"`, `"40px 40px"` — comma list cycles per layer | `"auto"` | Scaling applied to background graphic or pattern tiles. |
| `backgroundPosition` | String | `"center"`, `"top left"`, `"50% 50%"`, `"0 0"` — comma list cycles per layer | `"0 0"` | Coordinate offset of the background image. |
| `backgroundRepeat` | Enum | `"repeat"`, `"no-repeat"`, `"repeat-x"`, `"repeat-y"`, `"round"`, `"space"` | `"repeat"` | Tiling behavior for background textures. A repeat keyword inside a `background` shorthand layer applies to that layer. |
| `backgroundBlendMode` | Enum | Blend mode (e.g. `"overlay"`, `"screen"`, `"multiply"`) | None | Blends background graphic with `backgroundColor`. |
| `backgroundClip` | Enum | `"border-box"`, `"padding-box"`, `"content-box"`, `"text"` | `"border-box"` | Clipping boundary. When `"text"`, fills text glyphs with the background gradient/image. |
| `backgroundOrigin` | Enum | `"border-box"`, `"padding-box"`, `"content-box"` | `"border-box"` | Background positioning area; layers are positioned and sized against this box. |
| `backgroundPositionX` | String | `"left"`, `"20px"`, `"50%"` | `"0%"` | Horizontal background offset longhand (composes with `backgroundPositionY`). |
| `backgroundPositionY` | String | `"top"`, `"20px"`, `"50%"` | `"0%"` | Vertical background offset longhand. |
| `borderRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | `0` | Uniform curvature radius for all 4 corners. |
| `borderTopLeftRadius` | Length / % | Pixels, percentage | `0` | Curvature radius for top-left corner. |
| `borderTopRightRadius`| Length / % | Pixels, percentage | `0` | Curvature radius for top-right corner. |
| `borderBottomLeftRadius` | Length / % | Pixels, percentage | `0` | Curvature radius for bottom-left corner. |
| `borderBottomRightRadius`| Length / % | Pixels, percentage | `0` | Curvature radius for bottom-right corner. |
| `boxShadow` | String | `"0 8px 32px rgba(0,0,0,0.4)"`, inset shadows (`"inset 0 1px 0 rgba(255,255,255,0.2)"`) | None | Drop shadows with x/y offset, blur, spread, and color. |
| `opacity` | Float | `0.0` (transparent) to `1.0` (opaque); declaration strings also accept a percentage (`"50%"` → `0.5`) | `1.0` | Node and subtree composite alpha transparency. Out-of-range values clamp to `[0, 1]` at computed-value time. |
| `overflow` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Shorthand clipping child content outside box bounds. |
| `overflowX` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Horizontal clipping behavior. |
| `overflowY` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Vertical clipping behavior. |

### Supported CSS Gradients

- **Linear**: `linear-gradient(135deg, #3b82f6 0%, #8b5cf6 50%, #ec4899 100%)` or `linear-gradient(to right, #000, #fff)`
- **Radial**: `radial-gradient(circle at 50% 50%, rgba(59,130,246,0.5), transparent 70%)`
- **Conic**: `conic-gradient(from 0deg at 50% 50%, #f43f5e, #8b5cf6, #3b82f6, #f43f5e)`
- **Repeating**: `repeating-linear-gradient(45deg, #000 0px, #000 10px, #fff 10px, #fff 20px)`, `repeating-radial-gradient(...)`, and `repeating-conic-gradient(...)` tile the stop span `[first stop, last stop]` across the whole gradient (stop positions may be `%`, angles, or `px` lengths — `px` converts against the gradient-line length). A zero-span repeating gradient (all stops at one position) fills solid with the last stop's colour.

### Multi-Layer Backgrounds

`backgroundImage` (and comma layers in the `background` shorthand) stack like CSS: `backgroundColor` paints first (bottom-most), then layers paint **back-to-front — the last layer first, the first layer on top**. Commas inside gradients/`rgba()`/quoted URLs never split layers. `backgroundSize` and `backgroundPosition` accept comma lists that cycle per layer (`backgroundSize: "40px 40px, cover"`); each layer may be a gradient, a `url(...)` image, or a procedural pattern:

```json
{ "style": {
  "backgroundColor": "#0000ff",
  "backgroundImage": "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)",
  "backgroundSize": "100% 100%, 40px 40px"
} }
```

The example blends translucent red over blue into purple. The same stacking applies to scene/project backgrounds.

### Procedural Background Patterns

J2V includes high-performance procedural vector patterns rendered directly on the GPU/CPU without disk or network I/O:

| Pattern Key | Description | Typical Use Case |
| :--- | :--- | :--- |
| `"pattern:grid"` or `"grid"` | 40×40px crisp grid lines with center crosshairs | HUD displays, engineering views, dashboards |
| `"pattern:blueprint"` or `"blueprint"` | 50×50px cyan architectural grid with major/minor lines | Technical diagrams, blueprints, architectural presentations |
| `"pattern:dots"` or `"dots"` | 24×24px dot matrix array | Modern UI backdrops, SaaS card backgrounds |
| `"pattern:stripes"` or `"stripes"` | 32×32px 45-degree diagonal hazard/accent stripes | Warning ribbons, accent bars, progress trackers |
| `"pattern:checkerboard"` or `"checkerboard"` | 32×32px alpha transparency checkerboard | Transparency testing, graphic design overlays |

Patterns accept optional parameterized styling — `pattern:dots(color, radius, size)`, `pattern:grid(color, strokeWidth, size)`, `pattern:stripes(color, strokeWidth, size)`, `pattern:checkerboard(color, size)` — with any valid color string (named, hex, `rgb()`/`rgba()`). The full token including `rgba(...)` args with spaces/commas is preserved, e.g. `"pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)"`. Combine with `backgroundColor` for a tinted ground plus pattern overlay; for scenes, set the project background to the base color and the scene background to the pattern (translucent patterns composite over the project background).

---

## 8. Borders & Outlines

Borders render inside the border box and join seamlessly around rounded corners. Outlines render outside the box boundary without altering layout geometry.

> [!TIP]
> **Shorthand Decomposition & Variable Interpolation**: Composite shorthands (`border`, `outline`, and directional borders like `borderTop`) automatically decompose into their constituent width, style, and color components during AST computation. You can use variable interpolation directly inside composite strings: `"border": "2px solid ${accentColor}"`. Furthermore, vector nodes like `<svg>` and `<shape>` support dynamic `currentColor` inheritance from the node's CSS `color`.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `border` | Shorthand | `"2px solid #3b82f6"`, `"1px dashed rgba(255,255,255,0.3)"` | None | Uniform border width, style, and color shorthand. |
| `borderWidth` | Length | Pixels (`2`, `"2px"`), relative units | `0` | Uniform border stroke thickness. |
| `borderStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"`, `"hidden"` | `"solid"` | Uniform stroke pattern. |
| `borderColor` | Color | Any valid color string | Inherited | Uniform border stroke color. |
| `borderTop`, `borderRight`, `borderBottom`, `borderLeft` | Shorthand | `"2px solid #3b82f6"` | None | Side-specific border shorthand. |
| `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth` | Length | Pixels, relative units | `0` | Side-specific stroke thickness. |
| `borderTopStyle`, `borderRightStyle`, `borderBottomStyle`, `borderLeftStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"` | `"solid"` | Side-specific border pattern. |
| `borderTopColor`, `borderRightColor`, `borderBottomColor`, `borderLeftColor` | Color | Any valid color string | Inherited | Side-specific border color. |
| `outline` | Shorthand | `"2px solid #60a5fa"` | None | Shorthand for outline width, style, and color. |
| `outlineWidth` | Length | Pixels, relative units | `0` | Outline stroke thickness. |
| `outlineStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"` | `"solid"` | Outline stroke pattern. |
| `outlineColor` | Color | Any valid color string | Inherited | Outline stroke color. |
| `outlineOffset`| Length | Pixels (`4`, `"-2px"`), relative units | `0` | Offset gap between box border edge and outline ring. |
| `borderImage` | Shorthand | `"linear-gradient(to right, red, blue) 30% / 10px stretch"`, `"url(frame.png) 30% / 10px / 0 repeat"` | None | Nine-patch border shorthand: `source slice / width / outset repeat`; expands to the longhands below at parse time and replaces styled border painting. |
| `borderImageSource` | String | `url(...)`, gradient, `"none"` | `"none"` | Source image or gradient sliced into the nine regions. |
| `borderImageSlice` | String | Percentages/lengths (`"30%"`, `"33% 33%"`), optional `fill` | `"100%"` | Source insets for the corners/edges. |
| `borderImageWidth` | String | Lengths/percentages/`auto` (`"10px"`, `"1"`) | `"1"` | Painted border-image widths (`auto` uses the border width). |
| `borderImageOutset` | String | Lengths/numbers (`"0"`, `"4px"`, `2`) | `"0"` | Expands the border-image area beyond the border box; numbers multiply the border-image width. |
| `borderImageRepeat` | String | `"stretch"`, `"repeat"`, `"round"`, `"space"` (one or two keywords) | `"stretch"` | Edge tiling along the horizontal/vertical axes. |

---

## 9. Transforms, Pivots & 3D Depth

Supports 2D and 3D affine matrix transformations and true projective perspective depth.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `transform` | String | Transform function chain (see list below) | None | CSS transformation matrix operations. |
| `transformOrigin` | String | `"center center"`, `"top left"`, `"50% 100%"`, `"200px 100px"` | `"50% 50%"` | Pivot anchor point for rotations, skews, and scales. |
| `perspective` | Length / Number | Pixels (`800`, `"1000px"`), number (`1200`) | None | Distance from camera to z=0 plane for 3D depth foreshortening. |
| `perspectiveOrigin` | String | `"50% 50%"`, `"center center"`, `"30% 40%"` | `"50% 50%"` | Vanishing point position for perspective rays. |
| `backfaceVisibility`| Enum | `"visible"`, `"hidden"` | `"visible"` | When `"hidden"`, surface is culled when rotated away from camera. |
| `transformStyle` | Enum | `"flat"`, `"preserve-3d"` | `"flat"` | Preserves 3D spatial coordinate planes for child elements. |
| `translate` | String | `"30px 10px"`, `"50%"`, `"none"` | `"none"` | Individual translate property; composes before `rotate`/`scale`/`transform`. Percentages resolve against the reference box. |
| `rotate` | String | `"45deg"`, `"0.25turn"`, `"x 20deg"`, `"none"` | `"none"` | Individual rotation property (axis + angle forms supported). |
| `scale` | String | `"1.5"`, `"2 0.5"`, `"150%"`, `"none"` | `"none"` | Individual scale property (one to three numeric/percentage components). |
| `transformBox` | Enum | `"border-box"`, `"padding-box"`, `"content-box"`, `"fill-box"`, `"view-box"`, `"stroke-box"`, `"margin-box"` | `"border-box"` | Reference box for `transformOrigin` percentages and individual-transform percentage resolution. |

### Supported Transform Functions

- **Translation**: `translate(x, y)`, `translateX(x)`, `translateY(y)`, `translateZ(z)`, `translate3d(x, y, z)`
- **Rotation**: `rotate(angle)`, `rotateX(angle)`, `rotateY(angle)`, `rotateZ(angle)`, `rotate3d(x, y, z, angle)` (supports `deg`, `rad`, `turn`)
- **Scaling**: `scale(x, y)`, `scaleX(x)`, `scaleY(y)`, `scaleZ(z)`, `scale3d(x, y, z)`
- **Skewing**: `skew(x, y)`, `skewX(angle)`, `skewY(angle)`
- **Matrix**: `matrix(a, b, c, d, e, f)`, `matrix3d(...)`

### Individual Transforms & CSS Motion Path

`translate`, `rotate`, and `scale` compose in CSS Transforms 2 order —
`translate → rotate → scale → offset-* → transform` — wrapped once by the
`transform-origin` pivot (resolved against the `transform-box` reference
box) and then by any `perspective`. The `offset-*` properties place the
element on a motion path by arc length:

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `offsetPath` | String | `path("M 0 0 L 200 0")`, `rect(...)`, `xywh(...)`, `"none"` | `"none"` | Motion path geometry in the reference box; sampled by arc length (cached lookup tables, never re-parsed per frame). |
| `offsetDistance` | String | Length/percentage (`"50%"`, `"120px"`) | `"0%"` | Position along the path (percentage of total path length). |
| `offsetRotate` | String | `"auto"`, `"auto 45deg"`, `"20deg"`, `"reverse"` | `"auto"` | Element orientation: `auto` aligns with the path tangent, optionally plus a fixed angle. |
| `offsetAnchor` | String | `"auto"`, `"center"`, percentages/lengths | `"auto"` (= transform origin) | Point of the element pinned to the path. |
| `offsetPosition` | String | Position (`"center"`, `"20px 40px"`) | `auto` | Ray origin the path is offset from within the reference box. |
| `offset` | Shorthand | `path("...") 50% auto` components | None | Shorthand expanding to the five `offset-*` longhands at parse time. |

### 3D Card Example

```json
{
  "tag": "div",
  "style": {
    "perspective": 1000,
    "perspectiveOrigin": "50% 50%",
    "transform": "rotateY(-25deg) rotateX(15deg) scale(0.95)",
    "transformOrigin": "center center",
    "backfaceVisibility": "hidden"
  }
}
```

---

## 10. Cinematic FX, Blends, Masks & Clipping

Professional compositing filters, glassmorphic backdrop blurs, layer blend modes, and vector shape masks.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `filter` | String | Filter function sequence (e.g. `"blur(12px) brightness(1.2)"`) | None | Visual post-processing applied to the rendered node. |
| `backdropFilter` | String | Filter function sequence (e.g. `"blur(20px) saturate(180%)"`) | None | Visual filter applied to content behind the element (glassmorphism). |
| `mixBlendMode` | Enum | See blend mode table below | `"normal"` | Compositing formula blending element pixels with background layers. |
| `isolation` | Enum | `"auto"`, `"isolate"` | `"auto"` | Creates an isolated stacking context containing blend mode operations. |
| `objectFit` | Enum | `"fill"`, `"contain"`, `"cover"`, `"none"`, `"scale-down"` | `"cover"` | Sizing behavior for `video` and `img` nodes inside bounds. `"scale-down"` is `min(none, contain)`: the image never upscales beyond its natural size. |
| `objectPosition` | String | `"center"`, `"top left"`, `"50% 20%"`, `"bottom right"` | `"center"` | Focal point alignment for scaled/cropped media. |
| `imageRendering` | Enum | `"auto"`, `"smooth"`, `"high-quality"`, `"pixelated"`, `"crisp-edges"` | `"auto"` | Image sampling: `pixelated`/`crisp-edges` use nearest-neighbour (crisp blocks when upscaling sprites); the smooth values use Mitchell cubic resampling. |
| `clipPath` | String | Shape functions: `circle()`, `ellipse()`, `inset()`, `polygon()`, `path()` | None | Restricts rasterization area to a geometric boundary. |
| `mask` / `maskImage` | String | `url(...)`, `linear-gradient(...)`, or procedural pattern | None | Mask layer modulating transparency. |
| `maskSize` | String | `"cover"`, `"contain"`, `"100% 100%"`, `"40px 40px"` | `"auto"` | Scaling applied to the mask graphic. |
| `maskPosition` | String | `"center"`, `"50% 50%"`, `"top left"` | `"0 0"` | Coordinate offset of the mask graphic. |
| `maskRepeat` | Enum | `"no-repeat"`, `"repeat"`, `"repeat-x"`, `"repeat-y"` | `"repeat"` | Tiling behavior for mask graphics. |
| `maskType` | Enum | `"alpha"`, `"luminance"` | `"alpha"` | Transparency mode: `"alpha"` uses channel opacity; `"luminance"` uses Rec. 709 luma. |
| `maskClip` | String | `"border-box"`, `"padding-box"`, `"content-box"`, `"no-clip"` (comma list per layer) | `"border-box"` | Clips each mask layer to its clip box before compositing. |
| `maskOrigin` | String | `"border-box"`, `"padding-box"`, `"content-box"` (comma list per layer) | `"border-box"` | Reference box each mask layer is positioned/sized against. |
| `maskMode` | String | `"alpha"`, `"luminance"`, `"match-source"` (comma list per layer) | `"match-source"` | Per-layer mask interpretation; overrides `maskType` for that layer. |
| `maskComposite` | String | `"add"`, `"subtract"`, `"intersect"`, `"exclude"` (comma list per layer) | `"add"` | Composites each layer into the accumulated mask (`subtract` = destination-out, `intersect` = source-in), enabling multi-layer mask wipes. |

### Supported `filter` and `backdropFilter` Functions

- `blur(px)`: Gaussian blur (e.g. `blur(16px)`).
- `brightness(amount)`: Multiplier (e.g. `brightness(1.2)`).
- `contrast(amount)`: Multiplier (e.g. `contrast(1.3)`).
- `drop-shadow(dx dy blur color)`: Drop shadow (e.g. `drop-shadow(0 8px 16px rgba(0,0,0,0.5))`).
- `grayscale(amount)`: Scale `0.0` to `1.0` or percentage (e.g. `grayscale(100%)`).
- `hue-rotate(deg)`: Degree rotation on the color wheel (e.g. `hue-rotate(90deg)`).
- `invert(amount)`: Color inversion (e.g. `invert(100%)`).
- `saturate(amount)`: Saturation multiplier (e.g. `saturate(1.8)`).
- `sepia(amount)`: Warm sepia tone conversion (e.g. `sepia(0.7)`).

### Supported `mixBlendMode` Values

- `normal`
- `multiply`
- `screen`
- `overlay`
- `darken`
- `lighten`
- `color-dodge`
- `color-burn`
- `hard-light`
- `soft-light`
- `difference`
- `exclusion`
- `hue`
- `saturation`
- `color`
- `luminosity`
- `plus-lighter`

### Supported `clipPath` Functions

- `circle(50% at 50% 50%)`
- `ellipse(40% 50% at 50% 50%)`
- `inset(10px round 16px)`
- `polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)`
- `path("M 0 0 L 100 0 L 50 100 Z")`

### Glassmorphism Card Example

```json
{
  "tag": "div",
  "style": {
    "width": "480px",
    "padding": "32px",
    "borderRadius": "24px",
    "background": "linear-gradient(135deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0.03))",
    "border": "1px solid rgba(255, 255, 255, 0.2)",
    "backdropFilter": "blur(24px) saturate(160%)",
    "boxShadow": "0 24px 48px rgba(0, 0, 0, 0.4)"
  }
}
```

---

## 11. HTML Tables Presentation

Properties configuring table structure elements (`table`, `thead`, `tbody`, `tr`, `th`, `td`).

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `verticalAlign` | Enum | `"baseline"`, `"top"`, `"middle"`, `"bottom"`, `"sub"`, `"super"`, `"text-top"`, `"text-bottom"`, `"central"`, `"mathematical"` | `"baseline"` | Vertical alignment of cell content inside `td` / `th`. |
| `borderCollapse`| Enum | `"collapse"`, `"separate"` | `"separate"` | Whether adjacent table cell borders merge or remain distinct. |
| `borderSpacing` | Length | Pixels (`8`, `"8px"`), relative units | `0` | Gap spacing between cells when `borderCollapse: "separate"`. |
| `tableLayout` | Enum | `"auto"`, `"fixed"` | `"auto"` | Algorithm calculating column widths and table geometry. |
| `captionSide` | Enum | `"top"`, `"bottom"` | `"top"` | Stacking position of the `caption` node relative to the table body. |
| `emptyCells` | Enum | `"show"`, `"hide"` | `"show"` | `"hide"` skips background/border painting for empty cells (the cell still occupies its grid slot). |

---

## 12. CSS Keyframe Animations & Animation Properties

The J2V CSS engine provides native, high-performance evaluation for CSS Animations Level 1, supporting `@keyframes` rules declared in project stylesheets (`project.styles`) and 9 animation CSS properties.

During rendering, CSS animations are evaluated inside `j2v-render::painter`:
- Transform and opacity animations use a dedicated fast path that does not clone the node's `Style`. Animation specs are parsed once per node/frame and reused.
- Keyframes that animate styling channels (color, shadow, filter, border, etc.) clone the `Style` for the styling evaluator. Transform and opacity are evaluated only by the dedicated fast path, so a keyframe that animates both `color` and `opacity` applies each channel exactly once.
- Animation time synchronizes directly to the node's local active timeline duration ($t_{\text{local}} = t_{\text{global}} - t_{\text{start}}$).
- When a property is omitted from a keyframe stop, it is interpolated from the nearest stops that declare it; omitted first/last stops use the element's underlying style as implicit `0%`/`100%` stops.

### Animation Properties

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `animation` | String | Shorthand (e.g. `"spin 1s linear infinite"`) | `""` | Composite animation shorthand supporting comma-separated multi-animations. |
| `animationName` | String | Keyframes rule identifier (e.g. `"spin"`, `"bounce"`) | `""` | Identifies one or more `@keyframes` rules to execute. |
| `animationDuration` | String | Time with unit (`"1s"`, `"800ms"`, `"45f"`) | `"0s"` | Duration of a single animation cycle. |
| `animationTimingFunction`| String | CSS timing curve | `"ease"` | Pacing curve (`"linear"`, `"ease"`, `"ease-in"`, `"ease-out"`, `"ease-in-out"`, `"cubic-bezier(x1,y1,x2,y2)"`, `"step-start"`, `"step-end"`, `"steps(n)"`). |
| `animationDelay` | String | Time with unit (`"0.5s"`, `"-1.5s"`) | `"0s"` | Delay before execution begins. Negative delays advance the initial animation state immediately at $t = 0s$. |
| `animationIterationCount`| String / Number | Positive number or `"infinite"` | `1` | Number of cycle iterations. |
| `animationDirection` | Enum | `"normal"`, `"reverse"`, `"alternate"`, `"alternate-reverse"` | `"normal"` | Direction sequence across repeated iterations. |
| `animationFillMode` | Enum | `"none"`, `"forwards"`, `"backwards"`, `"both"` | `"none"` | Property values applied before the delay period and after the final cycle. |
| `animationPlayState` | Enum | `"running"`, `"paused"` | `"running"` | `paused` currently disables evaluation for that animation (renders the base style); deterministic pause/resume timestamps are not tracked yet. |
| `animationComposition` | Enum | `"add"`, `"replace"` (CSS: `animation-composition`) | `"add"` | How layered animations combine. `"add"` (default) keeps the historical J2V behavior: opacity multiplies and transforms concatenate across layers. `"replace"` makes a later layer override earlier layers' transform/opacity instead of composing with them. Unknown values fall back to `"add"`. |

### `@keyframes` Declaration Syntax

Keyframe rules can be declared inside `project.styles` strings using standard CSS syntax:

```css
@keyframes float {
  0%, 100% {
    transform: translateY(0px);
  }
  50% {
    transform: translateY(-10px);
  }
}

@keyframes ping {
  0% {
    transform: scale(1.0);
    opacity: 1.0;
  }
  75%, 100% {
    transform: scale(2.0);
    opacity: 0.0;
  }
}
```

Keyframe rules are parsed once at project load time by the `j2v-css` `@keyframes` scanner (declaration bodies use `lightningcss`), indexed by rule name, and resolved into `ResolvedProject.keyframes`.

### Comma-Separated Multi-Animations

Nodes can run multiple animations concurrently via comma-separated shorthand or longhand lists:

```json
{
  "tag": "div",
  "style": {
    "animation": "spin 3s linear infinite, glow 1.5s ease-in-out infinite alternate"
  }
}
```

When longhand properties contain fewer comma items than `animation-name`, values repeat cyclically to match the animation list length, in accordance with CSS Animations Level 1 specification.

Layered animations are composed deterministically: opacity values from each layer are multiplied and transform values are concatenated in list order. Styling channels (color, shadows, filters, etc.) use the last animation in the list that declares them. Transform/opacity are handled by a dedicated single pass, so a keyframe that animates both `color` and `opacity` never applies opacity twice. Setting `animation-composition: replace` (camelCase `animationComposition`) on the node makes later layers replace, rather than compose with, earlier transform/opacity layers.

Keyframe values may use `var(--token)` and math functions: `:root` custom properties (and the animated node's own inherited custom properties) are substituted when the keyframes are applied to that node, so a shared rule like `@keyframes float { 50% { border-top-color: var(--accent); } }` themes per node. `calc()`/`clamp()` etc. inside keyframe declarations are evaluated against the project context at load time.

Animatable properties in `@keyframes` go well beyond `transform`/`opacity`:

- **Transform/opacity fast path:** `transform`, `opacity`.
- **Paint channels (interpolated):** `color`, `backgroundColor`, `boxShadow`, `filter`, `backdropFilter`, `clipPath`, all border colors (`borderColor`, `borderTopColor`, …) and widths, all border radii, `outlineColor`/`outlineWidth`/`outlineOffset`, `letterSpacing`, `wordSpacing`, `textShadow`, `textStrokeColor`/`textStrokeWidth`, `textDecorationColor`/`textDecorationThickness`, `backgroundPosition`/`backgroundSize`, `maskPosition`/`maskSize`.
- **Discrete channels (flip at the midpoint, `t >= 0.5`):** `visibility`, `mixBlendMode`, `borderStyle` family — these have no meaningful in-between value and switch abruptly at the halfway point of the segment.

### Current limitations

- **Paint-only channels:** Animated `border-width`, `letter-spacing`, and other layout-affecting properties are applied at paint time. They do not trigger a new Taffy layout pass or re-shape paragraph text.
- **Inheritance:** Animated inheritable properties (for example `color` on a container) do not propagate to descendants; inheritance is resolved at load time. Animate the descendant directly when needed.
- **Units:** Keyframe transforms and supported length strings resolve `px`, `%`, unitless numbers, and project-relative `em`/`rem`/`vw`/`vh`/`vmin`/`vmax`. Keyframes are shared across nodes, so `em` is resolved against the project root font size; use `px` or `%` when a value must scale with each element.
- **Paused:** `animation-play-state: "paused"` disables evaluation of that animation for deterministic rendering; pause/resume timestamps are not tracked.
- **Unknown names:** An animation whose name has no matching `@keyframes`, top-level `keyframes{}` entry, or built-in definition is skipped. `j2v validate` emits a warning with the node/selector path.
- **Composition:** `animation-composition: add|replace` is supported (see above); scroll-driven animation timelines are not.
- **Tables / compare:** CSS animations apply to table sections, rows, cells, captions, and compare-panel children. Layout is still computed from the base style, matching the paint-only rule above.

### 12 Built-in Utility Classes

J2V includes a pre-compiled standard library of 12 animation utility classes, available to all nodes via `"attrs": { "class": "animate-..." }` without declaring `@keyframes`:

| Class Name | Animation Preset Shorthand | Typical Use Case |
| :--- | :--- | :--- |
| `.animate-spin` | `spin 1s linear infinite` | Activity indicators, rotating gears, continuous radial spinners. |
| `.animate-ping` | `ping 1s cubic-bezier(0, 0, 0.2, 1) infinite` | Expanding radar pings, alert pings, live beacon markers. |
| `.animate-pulse` | `pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite` | Subtle breathing attention lights, pulsating skeleton loaders. |
| `.animate-bounce` | `bounce 1s ease-in-out infinite` | Downward pointing callout arrows, playful bouncing notifications. |
| `.animate-float` | `float 3s ease-in-out infinite` | Levitating product cards, ambient floating badges, gentle bobbing (0 → -16px → 0). |
| `.animate-wiggle` | `wiggle 1s ease-in-out infinite` | Shaking bells, rotational attention tilts, vibrating indicators. |
| `.animate-shake` | `shake 0.8s ease-in-out infinite` | Error shakes, horizontal warning tremors (±10px), high-urgency badges. |
| `.animate-glow` | `glow-pulse 2s ease-in-out infinite` | Ambient luminous box-shadow pulsation. |
| `.animate-shimmer` | `shimmer 2s linear infinite` | Continuous opacity pulse (0.4 → 1.0 → 0.4) for loading surfaces. |
| `.animate-fade-in` | `fadeIn 0.6s ease-out forwards` | One-shot entrance opacity transition. |
| `.animate-fade-out`| `fadeOut 0.6s ease-in forwards` | One-shot exit opacity transition. |
| `.animate-pop-in` | `popIn 0.5s ease-out forwards` | Opacity + scale pop-in (0.6 → 1.0) for badges and modals. |

