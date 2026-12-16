# CSS Styles, Genre Surface Language & Layout Discipline

J2V uses Taffy Flexbox & CSS Grid for deterministic layout before Skia rasterization. Two equivalent forms:

```json
{"tag": "div", "style": {"display": "flex", "flexDirection": "row", "gap": "24px"}}
{"tag": "div", "style": "display: flex; flex-direction: row; gap: 24px;"}
```

**Casing rule:** style *objects* must be strictly camelCase (`fontSize`, `boxSizing`). Kebab-case (`font-size`) is valid only in the CSS *string* form — objects with kebab-case fail validation.

Units: `px`, bare number, `%`, `em/rem`, `vw/vh/vmin/vmax`, absolute `pt/pc/cm/mm/in/q` (`1in = 96px`), font-relative `ch/ex` (approximated `0.5em`) and `lh/rlh` (own/root line-height). Math (CSS Values 4, load-time): `calc()`, `min()`, `max()`, `clamp()`, `abs()`, `sign()`, `round()`, `mod()`, `rem()`, `pow()`, `sqrt()`, `hypot()`, `log()`, `exp()`, `sin()`, `cos()`, `tan()`, `asin()`, `acos()`, `atan()`, `atan2()`, and constants `pi`/`e` work anywhere a length/angle is expected (lengths convert to px first so units mix freely; on layout lengths `%` mixes with `px`/`rem`/`vw` too — `calc(100% - 48px)` resolves against the container via Taffy CalcArena, and `clamp(200px, 50% - 20px, 400px)` bounds a mixed expression; `/` needs a non-zero unitless divisor). Display/position: `display: block/flow-root` = real block layout when no flex props are set (omitted `display` stays vertical flex), `contents` = no box (children join the parent's formatting context), `inline`/`inline-block` flow inline in text containers; `position: fixed` anchors to the viewport canvas. Custom properties: `--token` / `var(--token, fallback)` with `:root` seeding, tree inheritance, and per-node overrides (§5). Colors: hex, `rgb()/rgba()`, `hsl()`, `oklab()/oklch()`, `color-mix()`, named colors.

## 1. The Full-Viewport Shell Invariant (Preventing Bottom/Right Dead Space)

Never place scene content using arbitrary `top: 90px` and `top: 380px` absolute coordinates that leave the lower 450px empty. Wrap every scene in a full-viewport root shell:

```json
{
  "tag": "div",
  "id": "scene-shell",
  "style": {
    "width": "100%",
    "height": "100%",
    "boxSizing": "border-box",
    "padding": "72px 112px",
    "display": "flex",
    "flexDirection": "column",
    "justifyContent": "spaceBetween",
    "gap": "28px"
  }
}
```

- **BOX-MODEL RULE**: Sizing defaults to `content-box`. **Never** combine `width: "100%"` or `height: "100%"` with `padding` unless you also set `"boxSizing": "border-box"`.
- **VERTICAL FILL RULE**: A `height: "100%"` shell with `justifyContent: "spaceBetween"` (Header + Visual Centerpiece Stage + Bottom Dock/Chyron) automatically balances the 1080p frame with zero dead-space deserts.

## 2. Genre-Specific Corner & Border Geometry (Don't Make Everything a Rounded SaaS Card!)

Different video genres require distinct structural geometry:

| Genre | Corner Radius (`borderRadius`) | Border & Surface Treatment |
| :--- | :--- | :--- |
| **`news-brief`** | **`0px` to `4px` (Sharp Broadcast)** | Solid ink/white plates, thick `8px–10px` left crimson bar (`#C8102E`), `4px` top/bottom rules. **Never use 20px–24px rounded corners in news!** |
| **`business-data`** | **`4px` to `8px` (Editorial Financial)** | Crisp `4px–6px` top accent rule (`borderTop: "6px solid #990F3D"`), `1px` warm hairline borders (`#E0C9B6`), zero glowing drop shadows. |
| **`recap-digest`** | **`8px` to `12px` (Swiss Magazine)** | Crisp `2px solid #111111` ink outlines on warm stone (`#F2EFE9`), offset hard shadow (`"6px 6px 0px #111111"`). |
| **`explainer`** | **`16px` to `20px` (Tactile Editorial)** | Warm paper card (`#FFFDF9`) on `#F5EFE6` ground with `2px solid #D8CEBE` border and warm terracotta/cobalt accents. |
| **`stem-lecture`** | **`12px` to `16px` (Chalkboard / Textbook)** | Subtle tonal chalkboard panel (`#1B372F` on `#122620`) with `2px solid #2E5A4E` or `borderLeft: "6px solid #F59E0B"`. |
| **`promo-launch` / `vertical-short`** | **`20px` to `28px` (Modern Bento / Poster)** | High-contrast Bento surfaces (`#FFFFFF` on `#F7F7F5` or `#1C1C20` on `#111113`). |

## 3. Geometric Spacing & Padding Scale

| Token | Value | Where to Use |
| :--- | :--- | :--- |
| **Micro** | `8px – 12px` | Kicker-to-headline gap, inline icon-to-label gap |
| **Compact** | `16px – 20px` | Title-to-subtitle gap, bullet list row gap |
| **Standard** | `24px – 32px` | Card internal gap, standard grid gap (9:16), form rows |
| **Group** | `36px – 48px` | Card internal padding (`36px 42px`), multi-column gap (16:9) |
| **Section** | `56px – 72px` | Split-stage column separation, outer top/bottom frame margin (16:9) |
| **Safe Margin** | `96px – 112px` | Outer left/right frame margin (16:9) |

- **Inline Text Separation**: Never place two `'span'` or `'text'` nodes inside a flex row without `"gap": "10px"` or a trailing space.

## 4. Kickers, Chyrons & Pill Badges (Never-Wrap & Never-Clip Rules)

### Option A: Clean Typographic Kicker (Recommended for Explainers, STEM & Business)
```json
{
  "tag": "p",
  "style": {
    "fontSize": "16px",
    "fontWeight": 700,
    "letterSpacing": "2px",
    "textTransform": "uppercase",
    "color": "${accent}"
  },
  "content": "ENERGY SYSTEMS · THERMAL STORAGE"
}
```

### Option B: Sharp Broadcast Tag (Recommended for `news-brief` & `recap-digest`)
```json
{
  "tag": "div",
  "style": {
    "alignSelf": "flex-start",
    "whiteSpace": "nowrap",
    "flexShrink": 0,
    "padding": "8px 18px",
    "backgroundColor": "#C8102E",
    "borderRadius": "2px",
    "fontSize": "16px",
    "fontWeight": 800,
    "letterSpacing": "2px",
    "color": "#FFFFFF"
  },
  "content": "BREAKING REPORT"
}
```

### Option C: Unbreakable Single-Line Pill Badge (Max 3 Words)
Whenever you render a rounded pill, you **MUST** include `"whiteSpace": "nowrap"`, `"flexShrink": 0`, and `"alignSelf": "flex-start"` (or `"center"`), and **never** set a fixed `width`:
```json
{
  "tag": "div",
  "style": {
    "alignSelf": "flex-start",
    "whiteSpace": "nowrap",
    "flexShrink": 0,
    "padding": "10px 22px",
    "backgroundColor": "${surfaceAlt}",
    "borderRadius": "9999px",
    "borderWidth": "1px",
    "borderStyle": "solid",
    "borderColor": "${border}",
    "fontSize": "16px",
    "fontWeight": 700,
    "color": "${text}"
  },
  "content": "VERIFIED BENCHMARK"
}
```

## 5. Variable Borders & Shared Stylesheets

- **VARIABLE BORDER GOTCHA**: Writing `"border": "2px solid ${border}"` fails shorthand variable matching. Always use explicit longhand properties when using `${...}` variables:
  ```json
  {
    "borderWidth": "2px",
    "borderStyle": "solid",
    "borderColor": "${border}"
  }
  ```
- **Shared Stylesheets (`"styles": [...]`)**: Keep `fontWeight` and `whiteSpace` in node `style: {}` objects rather than CSS strings to avoid validator warnings.
- **Selectors (Level 4, load-time only)**: `*`, tag, `.class`, `#id`, compounds, comma groups; combinators descendant / `>` / `+` / `~`; attributes `[attr]`, `[role="..."]`, `[data-featured="true"]` (matched against `attrs`); `:root`, `:empty`, `:first/last/only-child`, `:nth-child(odd|even|An+B)`, `:nth-last-child()`, `:nth-of-type()`, `:not()`, `:is()`, `:where()`, `:has(> .x)` / `:has(+ .x)` / `:has(~ .x)` / `:has(.x)` (relative selectors, incl. `:not(:has(...))`), and `:nth-child(An+B of S)` / `:nth-last-child(... of S)` filtering. Never rely on `:hover`/`:focus`/`:active` (no pointer state — diagnostic, never matches). `::before`/`::after` **are** supported as generated content (below).
- **Generated content (`::before` / `::after`)**: `.badge::before { content: "★ "; color: #f97316; }` synthesizes a virtual child (`span` for text, `div` for `content: ""`) at load time; `content: attr(data-prefix)` reads the origin's `attrs`, concatenations like `"[" attr(data-index) "] "` work, and `content: none` synthesizes nothing. Synthesized nodes never disturb `:first-child`/`:nth-child`/`:empty`, and pseudo rules never style the origin. Not synthesized on replaced tags (`img`, `video`, `svg`, `chart`, `3d`, `presenter`, …).
- **Logical properties & RTL**: set `"direction": "rtl"` on a container and descendants flip inline sides. Objects: `"marginInlineStart"`, `"paddingInline": "8px 16px"`, `"inlineSize"`/`"blockSize"`, `"insetInlineStart"`, `"borderStartStartRadius"`, `"textAlign": "start"` (→ right under RTL, left under LTR; `"end"` is the opposite). Stylesheets use kebab-case equivalents (`margin-inline-start`, `border-inline-start: 4px solid …`, `text-align: start`). Block-axis (`marginBlock`, `paddingBlockStart`, `insetBlock`) and sizes map the same in both directions; `var()` and mixed-unit `calc()` work inside logical values.
- **Nesting & at-rules**: `&` and implicit-descendant nesting (`.deck { & > .card { … } }`); `@media` against `meta.width`/`meta.height` (`orientation`, `aspect-ratio` included); `@supports (display: flex)`; `@layer base, theme;` (later layers beat earlier ones and unlayered rules regardless of specificity); `!important` beats inline styles and reverses layer order. All of this resolves once at load — zero per-frame cost.
- **`@property` / `@container`**: register custom properties (`@property --brand { syntax: "<color>"; inherits: false; initial-value: #2563eb; }` — a mismatched initial value is diagnosed and skipped); query container ancestors (`container-type: inline-size|size`, optional `container-name`, then `@container sidebar (min-width: 400px) { … }` — size features only, `style(...)` queries are skipped).
- **CSS-wide keywords**: any property (or `all: …`) may be `inherit`, `initial`, `unset`, `revert`, or `revert-layer` — e.g. `"color": "inherit"`, `"all": "unset"`, `".card { all: revert-layer; padding: 16px; }"` in a stylesheet. Resolved at load; `all` never touches `direction`.
- **Custom properties (`--*` / `var()`)**: put tokens on `:root` in a stylesheet (`:root { --brand: #2563eb; --gap: 24px; }`), use `var(--brand)` / `var(--gap)` in stylesheet rules, inline objects/strings, free-form values (`boxShadow`, `transform`), and `@keyframes`. Fallbacks nest: `var(--a, var(--b, #000))`. Override per node with `"--brand": "#f97316"` in its `style` — descendants inherit the override, siblings don't. (Distinct from `${var}` JSON template substitution.)
- **Math in styles**: `"width": "calc(50vw - 32px)"`, `"fontSize": "clamp(20px, 3vw, 48px)"`, `"padding": "calc(2rem + 8px)"` all evaluate at load time; same-class operands only, division by zero leaves the value unresolved instead of crashing. **Mixed-unit layout math** also works: `"width": "calc(100% - 48px)"` (952px inside a 1000px container), `"left": "calc(50% - 200px)"`, `"height": "clamp(200px, 50% - 20px, 400px)"` — the `%` part resolves against the containing block during layout (Taffy CalcArena), everything else at load. Full Values 4 set: `abs/sign/round/mod/rem/pow/sqrt/hypot/log/exp/sin/cos/tan/asin/acos/atan/atan2` + `pi`/`e`.
- **Layered backgrounds**: `"backgroundImage": "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)"` stacks layers over `backgroundColor` (first layer on top; commas inside gradients/`rgba()` never split). `backgroundSize`/`backgroundPosition` comma lists cycle per layer. Gradients/URLs/procedural patterns (`pattern:grid`, …) can mix freely in one stack. **Repeating gradients** tile their stop span: `"backgroundImage": "repeating-linear-gradient(45deg, #000 0px, #000 10px, #fff 10px, #fff 20px)"` (also `repeating-radial-gradient(…)`, `repeating-conic-gradient(…)`; `px` stops convert against the gradient line; a zero-span repeat fills solid with the last stop colour).

## 6. CSS Keyframe Animations & Built-in Utility Classes

J2V natively supports standard CSS animations via `@keyframes` rules and 12 built-in utility classes. Unlike `animationIn` (mount-only) or `animations[]` (speech-triggered mid-scene keyframes), CSS animations are ideal for **continuous looping ambient motion** (floating cards, pulsing badges, spinning indicators) with zero per-frame Rhai scripting overhead.

### 12 Built-in Utility Classes

Every J2V project includes a pre-compiled standard animation stylesheet. You can apply these classes immediately using `"attrs": { "class": "animate-float" }` without defining any `@keyframes`:

| Utility Class | Animation Shorthand | Visual Effect |
| :--- | :--- | :--- |
| `.animate-spin` | `spin 1s linear infinite` | 360° clockwise rotation (loaders, dials) |
| `.animate-ping` | `ping 1s cubic-bezier(0, 0, 0.2, 1) infinite` | Radar pulse expanding 1.0 → 2.0 and fading to 0 |
| `.animate-pulse` | `pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite` | Gentle opacity breathing (1.0 → 0.7 → 1.0) plus scale 1.0 → 1.05 → 1.0 |
| `.animate-bounce` | `bounce 1s ease-in-out infinite` | Vertical bounce (0 → -25% → 0) |
| `.animate-float` | `float 3s ease-in-out infinite` | Smooth vertical levitation (0 → -16px → 0) |
| `.animate-wiggle` | `wiggle 1s ease-in-out infinite` | Subtle rotational tilt (-3° to +3°) |
| `.animate-shake` | `shake 0.8s ease-in-out infinite` | Horizontal attention jitter (±10px) |
| `.animate-glow` | `glow-pulse 2s ease-in-out infinite` | Pulsing box-shadow highlight |
| `.animate-shimmer` | `shimmer 2s linear infinite` | Opacity pulse (0.4 → 1.0 → 0.4) |
| `.animate-fade-in` | `fadeIn 0.6s ease-out forwards` | One-shot opacity reveal |
| `.animate-fade-out` | `fadeOut 0.6s ease-in forwards` | One-shot opacity hide |
| `.animate-pop-in` | `popIn 0.5s ease-out forwards` | Opacity + scale pop-in (0.6 → 1.0) |

### Custom `@keyframes` in Project Stylesheets

Define custom keyframe rules directly in `project.styles`:

```json
{
  "styles": [
    "@keyframes badge-float { 0%, 100% { transform: translateY(0px); } 50% { transform: translateY(-8px); } }",
    ".floating-badge { animation: badge-float 2.5s ease-in-out infinite; }"
  ]
}
```

### Supported Animation CSS Properties

Both JSON camelCase objects and CSS declaration strings accept standard animation properties:
- `animation`: Composite shorthand (e.g., `"spin 2s linear infinite, glow 1s ease-in-out infinite"`).
- `animationName`: Name matching an `@keyframes` block.
- `animationDuration`: Loop duration (`"2s"`, `"1500ms"`).
- `animationTimingFunction`: Easing function (`linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`, `cubic-bezier(x1, y1, x2, y2)`, `steps(n)`).
- `animationDelay`: Start delay (supports negative delays like `"-1.5s"` to start mid-cycle).
- `animationIterationCount`: Number of repetitions (e.g., `3`, `"infinite"`).
- `animationDirection`: `"normal"`, `"reverse"`, `"alternate"`, `"alternate-reverse"`.
- `animationFillMode`: `"none"`, `"forwards"`, `"backwards"`, `"both"`.
- `animationPlayState`: `"running"`, `"paused"`.
- `animationComposition`: `"add"` (default — layered transforms concatenate, opacities multiply) or `"replace"` (later layers override earlier transform/opacity layers).

Keyframes can animate far more than transform/opacity: individual transforms (`translate`, `scale`, `rotate`), motion path (`offsetPath`, `offsetDistance`, `offsetRotate`, `offsetAnchor`, `offsetPosition`), colors (`color`, `backgroundColor`, `webkitTextFillColor`), `boxShadow`, borders (color/width/radius per side, `borderImageSlice`, `borderImageWidth`, `borderImageOutset`), `textShadow`, `letterSpacing`/`wordSpacing`, `fontStretch`, `textIndent`, `textUnderlineOffset`, `tabSize`, `textStroke*`, `textDecoration*`, `backgroundPosition`/`backgroundPositionX`/`backgroundPositionY`/`backgroundSize`, `maskPosition`/`maskSize`, `filter`/`backdropFilter`, `clipPath`, and multi-column tracks (`columnCount`, `columnWidth`, `columnRuleWidth`, `columnRuleColor`). `visibility`, `mixBlendMode`, and `borderStyle` flip discretely at the segment midpoint. Keyframe values may use `var(--token)` (resolved per animated node — put tokens on `:root`) and `calc()`/`clamp()`.

## 7. Visual CSS Properties (Layout, Motion, Type, Masks, Lists)

All properties below are fully rendered (parsed, cascaded, laid out, and painted — not parse-only). Full value tables live in `docs/reference/css-styles.md`; the Phase 9 pixel tests in `crates/j2v-render/tests/css_visual_conformance.rs` pin the behaviour.

- **Layout shorthands:** `flexFlow`, `placeContent`, `placeItems`, `placeSelf`, `grid`, `gridTemplate`, `container` (= `containerType` + `containerName`), logical `overflowInline`/`overflowBlock`, legacy alias `wordWrap` (= `overflowWrap`).
- **Individual transforms & motion path:** `translate`, `scale`, `rotate` compose in `translate → rotate → scale → offset-* → transform` order around the `transformOrigin` pivot; `transformBox` selects the reference box (`border-box` default). Motion path: `offsetPath` (`path("M 0 0 L 200 0")`), `offsetDistance` (`"50%"`), `offsetRotate` (`"auto"` follows the tangent), `offsetAnchor`, `offsetPosition`, plus the `offset` shorthand.
- **Typography:** `font` shorthand, `fontStretch`/`fontWidth`, `fontKerning`, `fontVariant`/`fontVariantCaps`/`fontVariantLigatures`, `fontVariationSettings` (e.g. `'"wght" 900'` on variable fonts such as Google Sans), `textIndent`, `textAlignLast`, `textDecorationLine`, `textUnderlineOffset`/`textUnderlinePosition`, `textDecorationSkipInk`, `textWrapMode`/`textWrapStyle`, `whiteSpaceCollapse`, `tabSize`. Hollow outlined display text: `"webkitTextFillColor": "transparent"` + `"textStroke": "3px #ff0000"`.
- **Backgrounds, borders & masks:** `backgroundOrigin`, `backgroundPositionX`, `backgroundPositionY`; nine-patch `borderImage` (`borderImageSource`, `borderImageSlice`, `borderImageWidth`, `borderImageOutset`, `borderImageRepeat` — gradient sources supported) replaces styled border painting; per-layer `maskClip`, `maskOrigin`, `maskMode`, and `maskComposite` (`"add, subtract"`, `"add, intersect"`) composite multi-layer masks (comma lists cycle per layer).
- **Lists, counters & columns:** `listStyle`, `listStyleType`, `listStylePosition`, `listStyleImage` (markers synthesized for `li`/`display: list-item`), `counterReset`, `counterIncrement`, `counterSet` with `content: counter(...)` step badges in `::before`, and multicol via `columns`, `columnCount`, `columnWidth`, `columnGap` with `columnRule` (`columnRuleWidth`, `columnRuleStyle`, `columnRuleColor`) painted in the gaps and `columnSpan: "all"` spanners.
- **Media & tables:** `imageRendering: "pixelated"` (nearest-neighbour; use for upscaled pixel sprites), `objectFit: "scale-down"` (never upscales), `emptyCells: "hide"` (empty table cells paint no background/border).

```json
{ "styles": [
    ".steps { counter-reset: step 0; } .step { counter-increment: step; } .step::before { content: counter(step) '. '; }"
  ],
  "nodes": [{ "tag": "div", "style": {
    "translate": "0px 12px", "rotate": "0deg",
    "borderImageSource": "linear-gradient(to right, #f43f5e, #8b5cf6)",
    "borderImageSlice": "30%", "borderImageWidth": "6px",
    "columnCount": "2", "columnGap": "24px", "columnRule": "2px solid #ff0000"
  } }] }
```

