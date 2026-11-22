# CSS Styles Reference

> **Agent summary:** 165+ properties, camelCase in style objects (`fontSize`), kebab-case allowed in stylesheet strings. Shared classes via top-level `styles[]` + `attrs.class`. Layout = flexbox/grid + box model. Native CSS `@keyframes` and 12 built-in animation utility classes. Agents: prefer `j2v styles search "<prop>"` / `search_styles` over reading this whole file; `j2v docs show agent/css-styles` for the cheatsheet.

The J2V rendering engine features a native, high-throughput CSS styling pipeline powered by **Taffy** (Flexbox and CSS Grid layout calculation) and **Google Skia** (hardware-accelerated 2D/3D graphics, typography, shaders, blend modes, visual filters, and CSS keyframe animation evaluation).

Styles are declared on any node via `"style"` as either a JSON object or a standard CSS declaration string. All property names use **`camelCase`** identifiers matching Rust serde definitions (standard `kebab-case` aliases are also accepted at parse time, including inside declaration strings). The engine supports **165+ CSS properties**, including full CSS animation lifecycle properties and `@keyframes`.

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

> [!IMPORTANT]
> Units such as `ch`, `ex`, `pt`, `pc`, `cm`, `mm`, and `in` are **not supported**. Supplying these units triggers a validation error with an exact RFC 6902 JSON Pointer path.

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

$$\text{Inline Node Style} > \text{Stylesheets (specificity, source order)} > \text{Tag User-Agent Defaults} > \text{Inherited Parent Style} > \text{Root Default}$$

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

Supported selectors: `*`, `tag`, `.class`, `#id`, `tag.class`, `.a.b`, descendant (`".card h1"`) and child (`".card > h1"`), comma groups. Class source: `attrs.class` / `attrs.className`. Specificity `(id, class, tag)` then source order; inline styles always win. Pseudo-classes, attributes, and sibling combinators are skipped with validator warnings.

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
| `width` | Length / Auto | `px`, `%`, `em`, `rem`, `vw`, `"auto"` | `"auto"` | Box width constraint. Under the default `content-box` model this is the *content* width — padding and borders add on top (a `width: "500px"` box with `padding: "20px"` and a `2px` border paints `544px` wide). |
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
| `gap` | Length / % | Pixels, percentage, relative units | `0` | Shorthand gap between flex items or grid tracks. |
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
| `display` | Enum | `"flex"`, `"grid"`, `"block"`, `"none"` | `"flex"` | Formatting context. Containers default to flex. `"none"` removes from layout. |
| `flexDirection` | Enum | `"row"`, `"column"`, `"rowReverse"`, `"columnReverse"` | `"row"` | Direction of the main axis. |
| `flexWrap` | Enum | `"nowrap"`, `"wrap"`, `"wrapReverse"` | `"nowrap"` | Multi-line wrapping behavior. |
| `justifyContent`| Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"spaceEvenly"` | `"flexStart"` | Main-axis alignment of children. |
| `alignItems` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"stretch"` | Cross-axis alignment for all items in the container. |
| `alignSelf` | Enum | `"auto"`, `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"auto"` | Overrides container `alignItems` for an individual child. |
| `alignContent` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"stretch"` | `"stretch"` | Cross-axis alignment of multi-line tracks. |
| `flexGrow` | Float | Floating-point number $\ge 0.0$ | `0.0` | Factor distributing excess main-axis space. |
| `flexShrink` | Float | Floating-point number $\ge 0.0$ | `1.0` | Factor shrinking items when space is insufficient. |
| `flexBasis` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Initial main size before growing or shrinking. |
| `flex` | Shorthand | `"1"`, `"0 0 auto"`, `"1 1 200px"`, `1` | None | Combined shorthand for grow, shrink, and basis. |
| `order` | Integer | Signed integer (`-1`, `0`, `1`, `10`) | `0` | Controls visual display and layout sequence. |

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
| `position` | Enum | `"relative"`, `"absolute"` | `"relative"` | Positioning context. `"absolute"` removes the node from layout flow. |
| `top` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Vertical offset from top edge of reference container. |
| `right` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Horizontal offset from right edge of reference container. |
| `bottom` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Vertical offset from bottom edge of reference container. |
| `left` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Horizontal offset from left edge of reference container. |
| `x` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Alias for `left`. |
| `y` | Length / Auto | Pixels, percentage, relative units, `"auto"` | `"auto"` | Alias for `top`. |
| `zIndex` | Integer | Signed integer (`-10` to `9999`) | `0` | Visual stacking order along the z-axis among sibling nodes. |
| `visibility` | Enum | `"visible"`, `"hidden"`, `"collapse"` | `"visible"` | `"hidden"` skips painting while preserving calculated layout dimensions. |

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
| `textAlign` | Enum | `"left"`, `"center"`, `"right"`, `"justify"` | Inherited / `"left"` | Horizontal text alignment within the layout bounding box. |
| `direction` | Enum | `"ltr"`, `"rtl"` | Inherited / `"ltr"` | Primary script direction (Left-to-Right or Right-to-Left). |
| `textTransform`| Enum | `"none"`, `"uppercase"`, `"lowercase"`, `"capitalize"` | `"none"` | Dynamic glyph casing transform. |
| `whiteSpace` | Enum | `"normal"`, `"nowrap"`, `"pre"`, `"pre-wrap"`, `"pre-line"` | `"normal"` | Whitespace collapsing and line wrapping behavior. |
| `textWrap` | Enum | `"wrap"`, `"nowrap"`, `"balance"`, `"pretty"` | `"wrap"` | Wrapping strategy (`"balance"` equalizes line lengths). |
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

---

## 7. Backgrounds, Surfaces & Shapes

Visual surfaces, solid colors, CSS gradients, procedural textures, and corner radii.

| Property | Type | Valid Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `backgroundColor` | Color | Hex, RGB, RGBA, named color | `transparent` | Solid color surface fill. |
| `background` | Shorthand | Color, gradient string, procedural pattern, or `url(...)` | None | Unified background fill shorthand. |
| `backgroundImage` | String | `url(...)`, `linear-gradient(...)`, `radial-gradient(...)`, `conic-gradient(...)`, procedural pattern | None | Background graphic, gradient, or procedural texture. |
| `backgroundSize` | String | `"cover"`, `"contain"`, `"auto"`, `"100% 100%"`, `"40px 40px"` | `"auto"` | Scaling applied to background graphic or pattern tiles. |
| `backgroundPosition` | String | `"center"`, `"top left"`, `"50% 50%"`, `"0 0"` | `"0 0"` | Coordinate offset of the background image. |
| `backgroundRepeat` | Enum | `"repeat"`, `"no-repeat"`, `"repeat-x"`, `"repeat-y"`, `"round"`, `"space"` | `"repeat"` | Tiling behavior for background textures. |
| `backgroundBlendMode` | Enum | Blend mode (e.g. `"overlay"`, `"screen"`, `"multiply"`) | None | Blends background graphic with `backgroundColor`. |
| `backgroundClip` | Enum | `"border-box"`, `"padding-box"`, `"content-box"`, `"text"` | `"border-box"` | Clipping boundary. When `"text"`, fills text glyphs with the background gradient/image. |
| `borderRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | `0` | Uniform curvature radius for all 4 corners. |
| `borderTopLeftRadius` | Length / % | Pixels, percentage | `0` | Curvature radius for top-left corner. |
| `borderTopRightRadius`| Length / % | Pixels, percentage | `0` | Curvature radius for top-right corner. |
| `borderBottomLeftRadius` | Length / % | Pixels, percentage | `0` | Curvature radius for bottom-left corner. |
| `borderBottomRightRadius`| Length / % | Pixels, percentage | `0` | Curvature radius for bottom-right corner. |
| `boxShadow` | String | `"0 8px 32px rgba(0,0,0,0.4)"`, inset shadows (`"inset 0 1px 0 rgba(255,255,255,0.2)"`) | None | Drop shadows with x/y offset, blur, spread, and color. |
| `opacity` | Float | `0.0` (transparent) to `1.0` (opaque) | `1.0` | Node and subtree composite alpha transparency. |
| `overflow` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Shorthand clipping child content outside box bounds. |
| `overflowX` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Horizontal clipping behavior. |
| `overflowY` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | `"visible"` | Vertical clipping behavior. |

### Supported CSS Gradients

- **Linear**: `linear-gradient(135deg, #3b82f6 0%, #8b5cf6 50%, #ec4899 100%)` or `linear-gradient(to right, #000, #fff)`
- **Radial**: `radial-gradient(circle at 50% 50%, rgba(59,130,246,0.5), transparent 70%)`
- **Conic**: `conic-gradient(from 0deg at 50% 50%, #f43f5e, #8b5cf6, #3b82f6, #f43f5e)`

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

### Supported Transform Functions

- **Translation**: `translate(x, y)`, `translateX(x)`, `translateY(y)`, `translateZ(z)`, `translate3d(x, y, z)`
- **Rotation**: `rotate(angle)`, `rotateX(angle)`, `rotateY(angle)`, `rotateZ(angle)`, `rotate3d(x, y, z, angle)` (supports `deg`, `rad`, `turn`)
- **Scaling**: `scale(x, y)`, `scaleX(x)`, `scaleY(y)`, `scaleZ(z)`, `scale3d(x, y, z)`
- **Skewing**: `skew(x, y)`, `skewX(angle)`, `skewY(angle)`
- **Matrix**: `matrix(a, b, c, d, e, f)`, `matrix3d(...)`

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
| `objectFit` | Enum | `"fill"`, `"contain"`, `"cover"`, `"none"` | `"cover"` | Sizing behavior for `video` and `img` nodes inside bounds. |
| `objectPosition` | String | `"center"`, `"top left"`, `"50% 20%"`, `"bottom right"` | `"center"` | Focal point alignment for scaled/cropped media. |
| `clipPath` | String | Shape functions: `circle()`, `ellipse()`, `inset()`, `polygon()`, `path()` | None | Restricts rasterization area to a geometric boundary. |
| `mask` / `maskImage` | String | `url(...)`, `linear-gradient(...)`, or procedural pattern | None | Mask layer modulating transparency. |
| `maskSize` | String | `"cover"`, `"contain"`, `"100% 100%"`, `"40px 40px"` | `"auto"` | Scaling applied to the mask graphic. |
| `maskPosition` | String | `"center"`, `"50% 50%"`, `"top left"` | `"0 0"` | Coordinate offset of the mask graphic. |
| `maskRepeat` | Enum | `"no-repeat"`, `"repeat"`, `"repeat-x"`, `"repeat-y"` | `"repeat"` | Tiling behavior for mask graphics. |
| `maskType` | Enum | `"alpha"`, `"luminance"` | `"alpha"` | Transparency mode: `"alpha"` uses channel opacity; `"luminance"` uses Rec. 709 luma. |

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
| `verticalAlign` | Enum | `"baseline"`, `"top"`, `"middle"`, `"bottom"`, `"sub"`, `"super"`, `"text-top"`, `"text-bottom"` | `"baseline"` | Vertical alignment of cell content inside `td` / `th`. |
| `borderCollapse`| Enum | `"collapse"`, `"separate"` | `"separate"` | Whether adjacent table cell borders merge or remain distinct. |
| `borderSpacing` | Length | Pixels (`8`, `"8px"`), relative units | `0` | Gap spacing between cells when `borderCollapse: "separate"`. |
| `tableLayout` | Enum | `"auto"`, `"fixed"` | `"auto"` | Algorithm calculating column widths and table geometry. |
| `captionSide` | Enum | `"top"`, `"bottom"` | `"top"` | Stacking position of the `caption` node relative to the table body. |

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

Layered animations are composed deterministically: opacity values from each layer are multiplied and transform values are concatenated in list order. Styling channels (color, shadows, filters, etc.) use the last animation in the list that declares them. Transform/opacity are handled by a dedicated single pass, so a keyframe that animates both `color` and `opacity` never applies opacity twice.

### Current limitations

- **Paint-only channels:** Animated `border-width`, `letter-spacing`, and other layout-affecting properties are applied at paint time. They do not trigger a new Taffy layout pass or re-shape paragraph text.
- **Inheritance:** Animated inheritable properties (for example `color` on a container) do not propagate to descendants; inheritance is resolved at load time. Animate the descendant directly when needed.
- **Units:** Keyframe transforms and supported length strings resolve `px`, `%`, unitless numbers, and project-relative `em`/`rem`/`vw`/`vh`/`vmin`/`vmax`. Keyframes are shared across nodes, so `em` is resolved against the project root font size; use `px` or `%` when a value must scale with each element.
- **Paused:** `animation-play-state: "paused"` disables evaluation of that animation for deterministic rendering; pause/resume timestamps are not tracked.
- **Unknown names:** An animation whose name has no matching `@keyframes`, top-level `keyframes{}` entry, or built-in definition is skipped. `j2v validate` emits a warning with the node/selector path.
- **Composition:** `animation-composition` and scroll-driven animation timelines are not supported; layering follows the J2V rules above.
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

