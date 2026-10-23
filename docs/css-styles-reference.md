# CSS Styles Reference Guide for J2V Engine

The J2V Rust engine features a high-performance CSS styling pipeline powered by **Taffy** (Flexbox and CSS Grid layout) and **Google Skia** (hardware-accelerated 2D/3D graphics, typography, shaders, blend modes, and filters).

All styles are defined in the node's `"style"` object using **camelCase** naming (with standard kebab-case aliases supported for ease of authoring). The engine supports **156 CSS properties**.

---

## Length units

Every length-valued property accepts:

| Unit | Example | Resolved against |
| :--- | :--- | :--- |
| Pixels | `24`, `"24px"` | Used as-is. A bare number is treated as pixels. |
| Percentage | `"50%"` | The containing block for layout lengths. `fontSize` uses the parent font size; `lineHeight` becomes a multiplier (`"120%"` → `1.2`). |
| `em` | `"1.5em"` | The element's own computed `fontSize`. When a node omits `fontSize`, the value is inherited (headings apply the UA ratios: `h1` 2em, `h2` 1.5em, …); `fontSize: "1.5em"` uses the **parent's** computed font size. |
| `rem` | `"2rem"` | `meta.rootFontSize` (default **16px**). |
| `vh` / `vw` | `"50vh"`, `"50vw"` | `meta.height` / `meta.width`. |
| `vmin` / `vmax` | `"10vmin"` | The smaller / larger of `meta.width` and `meta.height`. |

Relative units are resolved **once**, in the computed-style pass before layout and rendering, so layout sites only see pixels and percentages. The same normalization is applied to free-form string values that can contain lengths (`transform`, `boxShadow`, `background`, grid track lists, borders, filters, and so on). Strings containing `url(...)` are left untouched.

Use percentages only on properties whose table row says they accept a percentage. Absolute-length properties such as `letterSpacing` and border widths should use `px` or a relative unit.

`ch`, `ex`, `pt`, `pc`, `cm`, `mm`, and `in` are **not supported** and are rejected at load time with the exact property path.

Set the root font size when your design is based on something other than 16px:

```json
{
  "meta": {
    "title": "Brand deck",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "rootFontSize": "18px"
  }
}
```

`rootFontSize` accepts a positive number (`18`) or a pixel string (`"18px"`). Percentages and relative units are not accepted.

The root **text color** defaults to white. Set `meta.rootColor` to change the inherited base color without repeating `color` on every text node:

```json
{
  "meta": {
    "width": 1920,
    "height": 1080,
    "rootColor": "#f8fafc"
  }
}
```

`rootColor` accepts any color string (`"#fff"`, `"rgba(...)"`, a named color). It is inherited by all text nodes that do not set their own `color`; the default is white.

---

## Table of Contents

1. [Layout & Flexbox (12 Properties)](#1-layout--flexbox)
2. [CSS Grid (15 Properties)](#2-css-grid)
3. [Box Dimensions & Sizing (8 Properties)](#3-box-dimensions--sizing)
4. [Spacing & Gaps (16 Properties)](#4-spacing--gaps)
5. [Positioning & Coordinates (9 Properties)](#5-positioning--coordinates)
6. [Typography & Text Styling (29 Properties)](#6-typography--text-styling)
7. [Visual Decoration, Backgrounds & Shapes (18 Properties)](#7-visual-decoration-backgrounds--shapes)
8. [Borders & Outlines (25 Properties)](#8-borders--outlines)
9. [Transforms, Pivots & 3D Depth (6 Properties)](#9-transforms-pivots--3d-depth)
10. [Cinematic FX, Blends, Masks & Clipping (13 Properties)](#10-cinematic-fx-blends-masks--clipping)
11. [HTML Tables (5 Properties)](#11-html-tables)
12. [Procedural Background Patterns](#12-procedural-background-patterns)

---

## 1. Layout & Flexbox

Layout containers (`div`, `flex`, `row`) default to Flexbox layout (`display: "flex"`).

| Property | Type | Valid Values / Syntax | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `display` | Enum | `"flex"`, `"grid"`, `"block"`, `"none"` | `"flex"` | Layout formatting context. `"block"` displays as a column flex container. |
| `flexDirection` | Enum | `"row"`, `"column"`, `"rowReverse"`, `"columnReverse"` | `"row"` (or `"column"` for `block`) | Main-axis direction for child nodes. |
| `flexWrap` | Enum | `"nowrap"`, `"wrap"`, `"wrapReverse"` | `"nowrap"` | Whether items wrap onto multiple lines. |
| `justifyContent` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"spaceEvenly"` | `"flexStart"` | Alignment of items along the main axis. |
| `alignItems` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"stretch"` | Cross-axis alignment for all items in the container. |
| `alignSelf` | Enum | `"auto"`, `"flexStart"`, `"center"`, `"flexEnd"`, `"baseline"`, `"stretch"` | `"auto"` | Overrides `alignItems` for an individual child node. |
| `alignContent` | Enum | `"flexStart"`, `"center"`, `"flexEnd"`, `"spaceBetween"`, `"spaceAround"`, `"stretch"` | `"stretch"` | Alignment of lines in multi-line flex containers. |
| `flexGrow` | Number | `>= 0.0` (e.g. `1`, `2.5`, `"1"`) | `0.0` | Ability of a flex item to grow if space remains. |
| `flexShrink` | Number | `>= 0.0` (e.g. `1`, `0`, `"1"`) | `1.0` | Ability of a flex item to shrink if space is insufficient. |
| `flexBasis` | Length / Auto | `LengthPercentageAuto` (e.g. `200`, `"250px"`, `"40%"`, `"auto"`) | `"auto"` | Initial main size of a flex item before flex grow/shrink. |
| `flex` | Shorthand | String or Number (`1`, `"1 1 auto"`, `"0 0 300px"`) | — | Shorthand for `flexGrow`, `flexShrink`, and `flexBasis`. |
| `order` | Integer | Signed integer (`-2`, `0`, `1`, `10`) | `0` | Controls visual display and flex/grid layout placement sequence without modifying node hierarchy. Fully animatable. |

### Example
```json
{
  "tag": "flex",
  "style": {
    "display": "flex",
    "flexDirection": "row",
    "justifyContent": "spaceBetween",
    "alignItems": "center",
    "flexWrap": "wrap",
    "gap": "24px"
  }
}
```

---

## 2. CSS Grid

Grid containers (`grid` or `div` with `display: "grid"`) organize child nodes into rows and columns.

| Property | Type | Valid Values / Syntax | Description |
| :--- | :--- | :--- | :--- |
| `gridTemplateColumns` | String | Track sizing list: `"1fr 1fr 1fr"`, `"repeat(3, 1fr)"`, `"300px 1fr"`, `"repeat(auto-fit, minmax(200px, 1fr))"` | Defines column track sizing of the explicit grid. |
| `gridTemplateRows` | String | Track sizing list: `"auto 1fr"`, `"repeat(2, 200px)"`, `"1fr 2fr"` | Defines row track sizing of the explicit grid. |
| `gridTemplateAreas` | String / Array | String (`"\"header header\" \"sidebar content\" \"footer footer\""`) or row array (`["header header", "sidebar content", "footer footer"]`) | Defines named grid areas mapping rectangular cell zones. |
| `gridArea` | String | Area name (`"header"`, `"sidebar"`) or 4-line shorthand (`"1 / 1 / 3 / 3"`) | Assigns grid item to a named area or coordinate box. |
| `gridColumn` | String | Placement string: `"1 / span 2"`, `"span 2"`, `"2"`, `"1 / 3"` | Shorthand for column start and span / end position. |
| `gridRow` | String | Placement string: `"1 / span 2"`, `"2"`, `"span 3"` | Shorthand for row start and span / end position. |
| `gridColumnStart` | String / Integer | Line number (`1`, `"1"`), span (`"span 2"`), line name, or `"auto"` | Grid column starting boundary line. Animatable. |
| `gridColumnEnd` | String / Integer | Line number (`3`, `"3"`), span (`"span 1"`), line name, or `"auto"` | Grid column ending boundary line. Animatable. |
| `gridRowStart` | String / Integer | Line number (`1`, `"1"`), span (`"span 2"`), line name, or `"auto"` | Grid row starting boundary line. Animatable. |
| `gridRowEnd` | String / Integer | Line number (`2`, `"2"`), span (`"span 1"`), line name, or `"auto"` | Grid row ending boundary line. Animatable. |
| `gridAutoColumns` | String | Track sizing list: `"auto"`, `"1fr"`, `"minmax(100px, auto)"`, `"200px"` | Track size of implicit columns created by items placed outside explicit grid. Animatable. |
| `gridAutoRows` | String | Track sizing list: `"auto"`, `"1fr"`, `"minmax(80px, auto)"`, `"150px"` | Track size of implicit rows created by items placed outside explicit grid. Animatable. |
| `gridAutoFlow` | Enum | `"row"`, `"column"`, `"rowDense"` (`"row dense"`), `"columnDense"` (`"column dense"`) | Controls how auto-placed items flow into implicit tracks. |
| `justifyItems` | Enum | `"start"`, `"center"`, `"end"`, `"stretch"`, `"baseline"` | Inline (row-axis) alignment for all children within their grid cells. |
| `justifySelf` | Enum | `"auto"`, `"start"`, `"center"`, `"end"`, `"stretch"`, `"baseline"` | Overrides inline alignment for an individual child item. |

### Example
```json
{
  "tag": "grid",
  "style": {
    "display": "grid",
    "gridTemplateColumns": "240px 1fr",
    "gridTemplateRows": "80px 1fr 60px",
    "gridTemplateAreas": [
      "header  header",
      "sidebar content",
      "footer  footer"
    ],
    "gap": "20px",
    "width": "100%",
    "height": "100%"
  },
  "children": [
    { "tag": "div", "style": { "gridArea": "header", "backgroundColor": "#1e293b" } },
    { "tag": "div", "style": { "gridArea": "sidebar", "backgroundColor": "#334155" } },
    { "tag": "div", "style": { "gridArea": "content", "backgroundColor": "#0f172a", "justifyItems": "center" } },
    { "tag": "div", "style": { "gridArea": "footer", "backgroundColor": "#1e293b" } }
  ]
}
```

---

## 3. Box Dimensions & Sizing

Properties specifying the width, height, and proportional aspect ratio of the node.

| Property | Type | Valid Values / Units | Description |
| :--- | :--- | :--- | :--- |
| `width` | Length / Auto | Pixels (`800`, `"800px"`), percentage (`"100%"`), `"auto"` | Target box width. |
| `height` | Length / Auto | Pixels (`600`, `"600px"`), percentage (`"100%"`), `"auto"` | Target box height. |
| `minWidth` | Length / Auto | Pixels (`200`, `"200px"`), percentage (`"20%"`), `"auto"` | Minimum box width constraint. |
| `minHeight` | Length / Auto | Pixels (`100`, `"100px"`), percentage (`"10%"`), `"auto"` | Minimum box height constraint. |
| `maxWidth` | Length / Auto | Pixels (`1200`, `"1200px"`), percentage (`"80%"`), `"auto"` | Maximum box width constraint. |
| `maxHeight` | Length / Auto | Pixels (`800`, `"800px"`), percentage (`"90%"`), `"auto"` | Maximum box height constraint. |
| `aspectRatio` | Number / Ratio | Ratio string (`"16/9"`, `"16:9"`, `"1/1"`, `"4/3"`) or float (`1.7777778`) | Enforces width-to-height ratio during layout calculation. |
| `boxSizing` | Enum | `"content-box"`, `"border-box"` | Specifies whether size dimensions include padding and borders (default: `"content-box"`). |

### Example
```json
{
  "tag": "video",
  "attrs": { "src": "video.mp4" },
  "style": {
    "width": "100%",
    "aspectRatio": "16/9",
    "maxWidth": "1280px"
  }
}
```

---

## 4. Spacing & Gaps

Controls inner padding, outer margins, and flex/grid gaps.

| Property | Type | Valid Values / Units | Description |
| :--- | :--- | :--- | :--- |
| `padding` | Shorthand | Single value (`20`, `"20px"`), 2-values (`"10px 20px"`), or 4-values (`"10px 20px 10px 20px"`) | Inset spacing around content. |
| `paddingTop`, `paddingRight`, `paddingBottom`, `paddingLeft` | Length / % | Pixels (`24`, `"24px"`), percentage (`"5%"`) | Side-specific inner padding. |
| `margin` | Shorthand | `"auto"`, `0`, `"0 auto"`, `"20px"`, `"10px 20px"` | Outset spacing around node boundary. `"auto"` centers items. |
| `marginTop`, `marginRight`, `marginBottom`, `marginLeft` | Length / % / Auto | Pixels (`20`, `"20px"`), percentage (`"5%"`), `"auto"` | Side-specific outer margin. |
| `gap` | Length / % | Pixels (`16`, `"16px"`), percentage (`"2%"`) | Shorthand for both row and column gap in flex and grid. |
| `rowGap` | Length / % | Pixels (`12`, `"12px"`), percentage (`"1%"`) | Spacing between rows. |
| `columnGap` | Length / % | Pixels (`24`, `"24px"`), percentage (`"2%"`) | Spacing between columns. |
| `gridGap` | Length / % | Pixels (`16`, `"16px"`), percentage (`"2%"`) | Grid-specific alias for `gap`. Animatable. |
| `gridRowGap` | Length / % | Pixels (`12`, `"12px"`), percentage (`"1%"`) | Grid-specific alias for `rowGap`. Animatable. |
| `gridColumnGap` | Length / % | Pixels (`24`, `"24px"`), percentage (`"2%"`) | Grid-specific alias for `columnGap`. Animatable. |

---

## 5. Positioning & Coordinates

Controls whether a node flows normally in layout or is positioned absolutely.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `position` | Enum | `"relative"`, `"absolute"` | Layout position mode. `"absolute"` removes node from normal flow. |
| `top`, `bottom` | Length / % / Auto | Pixels (`50`, `"50px"`), percentage (`"10%"`), `"auto"` | Vertical offset from reference container bounds. |
| `left`, `right` | Length / % / Auto | Pixels (`100`, `"100px"`), percentage (`"5%"`), `"auto"` | Horizontal offset from reference container bounds. |
| `x`, `y` | Length / % / Auto | Pixels (`100`, `"100px"`), percentage (`"5%"`) | Aliases for `left` and `top`. |
| `zIndex` | Integer | Any signed integer (e.g. `-1`, `0`, `10`, `999`) | Explicit visual stacking order among siblings. |
| `visibility` | Enum | `"visible"`, `"hidden"`, `"collapse"` | When `"hidden"`, skips rendering pass while preserving exact computed layout bounds. |

### Example: Floating Lower-Third Overlay
```json
{
  "tag": "div",
  "style": {
    "position": "absolute",
    "bottom": "60px",
    "left": "80px",
    "zIndex": 50,
    "padding": "16px 28px",
    "backgroundColor": "rgba(15, 23, 42, 0.85)",
    "borderRadius": "12px",
    "backdropFilter": "blur(16px)"
  }
}
```

---

## 6. Typography & Text Styling

Text rendering is powered by **HarfBuzz** and **SkParagraph**, offering advanced font shaping, OpenType features, bi-directional text, and multi-line kinetic typography.

Text properties follow the CSS cascade: `own style > UA tag declaration > inherited from parent > root default`. The inherited set is `color`, `fontFamily`, `fontSize`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `wordSpacing`, `textAlign`, `direction`, `textTransform`, `fontVariantNumeric`, `fontFeatureSettings`, `textShadow`, `whiteSpace`, `wordBreak`, `overflowWrap`, and `visibility`.

Engine-rendered nodes (`ticker`, `captions`, `counter`, `callout`, `math`, `chart`, `rich-code`, `terminal`, …) keep their own default font size and weight (e.g. ticker/captions 24px, counter 32px/700, math 32px). Inherited metrics do not override those defaults; set `fontSize`/`fontWeight` on the node explicitly to override them. Other inherited text properties (color, family, alignment, …) still apply.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `color` | Color | Hex (`"#ffffff"`, `"#fff"`), RGB/RGBA (`"rgba(255,255,255,0.9)"`), named | Foreground text color. Inherited; root defaults to white or `meta.rootColor`. |
| `fontSize` | Length | Pixels (`32`, `"32px"`), percentage (`"150%"`), relative (`"2rem"`, `"1.5em"`, `"4vh"`) | Size of the font glyphs. `em`/`%` inside `fontSize` are relative to the parent font size. When omitted, the computed size is inherited; headings apply UA ratios (see [Text](text-node.md)). |
| `fontFamily` | String | Font family name: `"Inter"`, `"JetBrains Mono"`, `"Roboto"` | Font family registered in the engine or system. Inherited. |
| `fontWeight` | Weight | Numeric (`100`..`900`) or named (`"normal"`, `"bold"`, `"bolder"`, `"lighter"`) | Typographic weight (400 = regular, 700 = bold). Inherited; `h1`–`h6` default to 700. |
| `fontStyle` | Enum | `"normal"`, `"italic"`, `"oblique"` | Font posture style. Inherited. |
| `lineHeight` | Length / Multiplier | Pixels (`"48px"`), unitless multiplier (`1.4`, `"1.5"`), percentage or relative units (`"120%"`, `"1.4em"`) converted to a multiplier | Distance between text baselines. Inherited. |
| `letterSpacing` | Length | Pixels (`"-0.5px"`, `"2px"`, `1.5`) or relative units (`"0.05em"`) | Kerning / spacing between characters. Inherited. |
| `wordSpacing` | Length | Pixels (`"4px"`, `6.0`) or relative units (`"0.25em"`) | Additional space between words. Inherited. |
| `textAlign` | Enum | `"left"`, `"center"`, `"right"`, `"justify"` | Horizontal alignment of text within its box. Inherited; default `left`. |
| `direction` | Enum | `"ltr"`, `"rtl"` | Text direction (Left-to-Right or Right-to-Left). Inherited; default `ltr`. |
| `textTransform` | Enum | `"none"`, `"uppercase"`, `"lowercase"`, `"capitalize"` | Casing transformation of text content. |
| `whiteSpace` | Enum | `"normal"`, `"nowrap"`, `"pre"`, `"pre-wrap"`, `"pre-line"` | Whitespace collapse and line-wrapping behavior. |
| `textWrap` | Enum | `"wrap"`, `"nowrap"`, `"balance"`, `"pretty"` | Text wrapping strategy (`"balance"` equalizes line lengths). |
| `textOverflow` | Enum | `"clip"`, `"ellipsis"` | Truncation style when text overflows container. |
| `lineClamp` | Integer | `1`, `2`, `3`, etc. | Maximum visible lines before truncating with ellipsis. |
| `maxLines` | Integer | `1`, `2`, `3`, etc. | Alias for `lineClamp`. |
| `baselineShift` | Length | Pixels (`"-4px"`, `"6px"`) | Vertical shift relative to normal baseline (subscript/superscript). |
| `textDecoration` | Enum | `"none"`, `"underline"`, `"line-through"`, `"overline"` | Typographic line decoration. |
| `textDecorationStyle` | Enum | `"solid"`, `"double"`, `"dotted"`, `"dashed"`, `"wavy"` | Line style for text decoration. |
| `textDecorationColor` | Color | Any valid color string | Color of the text decoration line. |
| `textDecorationThickness`| Length | Pixels (`"2px"`, `3.0`) | Stroke thickness of the text decoration line. |
| `textStroke` | Shorthand | `"2px #000000"` (alias: `-webkit-text-stroke`) | Shorthand for text stroke width and color. |
| `textStrokeWidth` | Length | Pixels (`"2px"`, `1.5`) | Outer text stroke outline width. |
| `textStrokeColor` | Color | Any valid color string | Outer text stroke outline color. |
| `textShadow` | String | `"0 2px 8px rgba(0,0,0,0.8)"`, multiple supported | Glow or drop shadow projected behind text glyphs. |
| `fontVariantNumeric` | Enum | `"normal"`, `"tabular-nums"`, `"proportional-nums"`, `"oldstyle-nums"`, `"lining-nums"`, `"diagonal-fractions"`, `"stacked-fractions"`, `"ordinal"`, `"slashed-zero"` | OpenType numeric figures (tabular nums for countdowns/tickers). |
| `fontFeatureSettings` | String | OpenType tags: `"\"tnum\" 1, \"zero\" 1"`, `"\"ss01\" 1"` | Low-level OpenType feature switch string. |
| `wordBreak` | Enum | `"normal"`, `"break-all"`, `"keep-all"`, `"break-word"` | Fine-grained line-break rule across words and characters. |
| `overflowWrap` | Enum | `"normal"`, `"break-word"`, `"anywhere"` | Injects line-break opportunities into long unbreakable tokens (e.g. URLs). |

### Example: High-Impact Video Title
```json
{
  "tag": "h1",
  "content": "BREAKING REPORT",
  "style": {
    "fontFamily": "Inter",
    "fontSize": "72px",
    "fontWeight": 900,
    "letterSpacing": "4px",
    "textTransform": "uppercase",
    "color": "#ffffff",
    "textStroke": "3px #0f172a",
    "textShadow": "0 8px 24px rgba(0, 0, 0, 0.75)",
    "fontVariantNumeric": "tabular-nums"
  }
}
```

---

## 7. Visual Decoration, Backgrounds & Shapes

Surfaces, fills, glassmorphism, corner radii, and drop shadows.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `backgroundColor` | Color | Any color string (`"#0f172a"`, `"rgba(0,0,0,0.5)"`) | Solid fill color. |
| `background` | Shorthand | Color, gradient string, procedural pattern, or URL | Unified background fill shorthand. |
| `backgroundImage` | String | `url(...)`, `linear-gradient(...)`, `radial-gradient(...)`, `conic-gradient(...)`, or procedural pattern | Background texture or gradient. |
| `backgroundSize` | String | `"cover"`, `"contain"`, `"auto"`, `"100% 100%"`, `"40px 40px"` | Sizing of background image or pattern tiles. |
| `backgroundPosition` | String | `"center"`, `"top left"`, `"50% 50%"`, `"0 0"` | Coordinate offset of background image. |
| `backgroundRepeat` | Enum | `"repeat"`, `"no-repeat"`, `"repeat-x"`, `"repeat-y"`, `"round"`, `"space"` | Tiling behavior for background images. |
| `backgroundBlendMode`| Enum | Blend mode (e.g. `"overlay"`, `"screen"`, `"multiply"`) | Blend mode between background color and image layers. |
| `backgroundClip` | Enum | `"border-box"`, `"padding-box"`, `"content-box"`, `"text"` | Fills text glyphs with the background gradient/image when set to `"text"`. |
| `borderRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | Uniform radius for all four box corners. |
| `borderTopLeftRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | Top-left corner radius. |
| `borderTopRightRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | Top-right corner radius. |
| `borderBottomLeftRadius` | Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | Bottom-left corner radius. |
| `borderBottomRightRadius`| Length / % | Pixels (`16`, `"16px"`), percentage (`"50%"`) | Bottom-right corner radius. |
| `boxShadow` | String | `"0 8px 32px rgba(0,0,0,0.4)"`, inset shadows (`"inset 0 1px 0 rgba(255,255,255,0.2)"`) | Box drop shadow(s) with blur, spread, and offsets. |
| `opacity` | Number | Float `0.0` to `1.0` | Overall alpha transparency of the node and its children. |
| `overflow` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | Shorthand controlling clipping of child content exceeding box bounds. |
| `overflowX` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | Horizontal clipping behavior independent from vertical axis. |
| `overflowY` | Enum | `"visible"`, `"hidden"`, `"clip"`, `"scroll"`, `"auto"` | Vertical clipping behavior independent from horizontal axis. |

### Image URLs & Data URIs
`url(...)` accepts local paths relative to the project root, `http://` / `https://` URLs, and RFC 2397 `data:` URIs (base64 or percent-encoded). The same rules apply to `mask` / `maskImage`. SVG backgrounds and masks are not supported: use an `<img>` or `<svg>` node for vector assets.

```json
"backgroundImage": "url(\"data:image/png;base64,iVBORw0KGgo...\")"
```

### Gradient Syntax
- **Linear**: `linear-gradient(135deg, #3b82f6 0%, #8b5cf6 50%, #ec4899 100%)` or `linear-gradient(to right, #000, #fff)`
- **Radial**: `radial-gradient(circle at 50% 40%, rgba(59,130,246,0.4), transparent 70%)`
- **Conic**: `conic-gradient(from 0deg at 50% 50%, #f43f5e, #8b5cf6, #3b82f6, #f43f5e)`

### Example: Glassmorphism Gradient Card
```json
{
  "tag": "div",
  "style": {
    "width": "480px",
    "padding": "32px",
    "borderRadius": "24px",
    "background": "linear-gradient(135deg, rgba(255,255,255,0.1), rgba(255,255,255,0.03))",
    "boxShadow": "0 20px 40px rgba(0,0,0,0.5), inset 0 1px 0 rgba(255,255,255,0.2)",
    "backdropFilter": "blur(20px) saturate(180%)",
    "border": "1px solid rgba(255,255,255,0.15)",
    "overflow": "hidden"
  }
}
```

---

## 8. Borders & Outlines

Full support for 4-sided independent borders and CSS outlines (which draw outside the box boundary without altering layout geometry).

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `border` | Shorthand | `"2px solid #3b82f6"`, `"1px dashed rgba(255,255,255,0.3)"` | Uniform border shorthand for all 4 sides. |
| `borderWidth` | Length | Pixels (`2`, `"2px"`) | Uniform border stroke thickness. |
| `borderStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"`, `"hidden"` | Uniform stroke pattern style. |
| `borderColor` | Color | Any valid color string | Uniform border color. |
| `borderTop`, `borderRight`, `borderBottom`, `borderLeft` | Shorthand | `"2px solid #3b82f6"` | Side-specific border shorthand. |
| `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth` | Length | Pixels (`2`, `"2px"`) | Side-specific stroke thickness. |
| `borderTopStyle`, `borderRightStyle`, `borderBottomStyle`, `borderLeftStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"` | Side-specific border style. |
| `borderTopColor`, `borderRightColor`, `borderBottomColor`, `borderLeftColor` | Color | Any valid color string | Side-specific border color. |
| `outline` | Shorthand | `"2px solid #60a5fa"` | Shorthand for outline width, style, and color. |
| `outlineWidth` | Length | Pixels (`2`, `"2px"`) | Outline stroke thickness. |
| `outlineStyle` | Enum | `"solid"`, `"dashed"`, `"dotted"`, `"double"`, `"none"` | Outline pattern style. |
| `outlineColor` | Color | Any valid color string | Outline stroke color. |
| `outlineOffset` | Length | Pixels (`4`, `"4px"`, `"-2px"`) | Offset distance between box edge and outline ring. |

Borders are painted **inside** the border box (CSS semantics): each side fills the band between the outer border edge and the padding box, so `border: "8px solid"` never bleeds outside the element. Where two sides meet, the corner is split along the *join line* (outer corner → inner corner), which means side-specific borders follow rounded corners instead of stopping at them: with only `borderBottom` set, the visible edge wraps both bottom corner arcs and tapers where they meet the padding box. A side whose neighbour has no width owns that whole corner arc.

---

## 9. Transforms, Pivots & 3D Depth

Full 2D and 3D affine matrix transformations with customizable transform origin and true projective perspective depth.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `transform` | String | 2D/3D functions: `"translate(100px, 50px) rotate(45deg) scale(1.2)"`, `"rotateX(30deg) rotateY(-20deg) translateZ(100px)"` | CSS transform matrix sequence. |
| `transformOrigin` | String | `"center center"`, `"top left"`, `"50% 100%"`, `"200px 100px"` | Pivot origin point for rotations, skews, and scales. |
| `perspective` | Length / Number | Pixels (`800`, `"1000px"`, `"1200"`) | Distance from the viewer to the z=0 plane for 3D perspective depth. |
| `perspectiveOrigin`| String | `"50% 50%"`, `"center center"`, `"30% 40%"` | Vanishing point position for perspective foreshortening. |
| `backfaceVisibility`| Enum | `"visible"`, `"hidden"` | When `"hidden"`, face is not drawn when rotated away from the camera. |
| `transformStyle` | Enum | `"flat"`, `"preserve-3d"` | Preserves 3D spatial depth for nested child nodes. |

### Supported Transform Functions
- `translate(x, y)`, `translateX(x)`, `translateY(y)`, `translateZ(z)`, `translate3d(x, y, z)`
- `rotate(angle)`, `rotateX(angle)`, `rotateY(angle)`, `rotateZ(angle)`, `rotate3d(x, y, z, angle)` (supports `deg`, `rad`, `turn`)
- `scale(x, y)`, `scaleX(x)`, `scaleY(y)`, `scaleZ(z)`, `scale3d(x, y, z)`
- `skew(x, y)`, `skewX(angle)`, `skewY(angle)`
- `matrix(a, b, c, d, e, f)`, `matrix3d(...)`

### Example: Isometric 3D Video Card
```json
{
  "tag": "div",
  "style": {
    "perspective": 1200,
    "perspectiveOrigin": "50% 50%",
    "transform": "rotateX(20deg) rotateY(-25deg) scale(0.95)",
    "transformOrigin": "center center",
    "backfaceVisibility": "hidden"
  }
}
```

---

## 10. Cinematic FX, Blends, Masks & Clipping

Professional video effects including Photoshop-grade blend modes, vector clip paths, and alpha/gradient masking.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `filter` | String | Filter functions chain (see below) | Direct visual post-processing applied to node rendering. |
| `backdropFilter` | String | Filter functions chain: `"blur(24px) saturate(160%)"` | Filters pixels behind the element (frosted glassmorphism). |
| `mixBlendMode` | Enum | `"normal"`, `"multiply"`, `"screen"`, `"overlay"`, `"darken"`, `"lighten"`, `"color-dodge"`, `"color-burn"`, `"hard-light"`, `"soft-light"`, `"difference"`, `"exclusion"`, `"hue"`, `"saturation"`, `"color"`, `"luminosity"`, `"plus-lighter"` | Compositing formula blending the element with underlying video layers. |
| `isolation` | Enum | `"auto"`, `"isolate"` | Creates an isolated offscreen stacking context containing `mixBlendMode` passes within parent bounds. |
| `objectFit` | Enum | `"fill"`, `"contain"`, `"cover"`, `"none"` | Sizing behavior for `<video>` and `<img>` inside their box. |
| `objectPosition` | String | `"center"`, `"top left"`, `"50% 20%"`, `"bottom right"` | Focal point alignment for cropped images and video frames. |
| `clipPath` | String | Shape functions: `circle(...)`, `ellipse(...)`, `inset(...)`, `polygon(...)`, `path(...)` | Restricts drawing area to a vector geometry shape. |
| `mask` / `maskImage` | String | Gradient (`linear-gradient(...)`), procedural pattern, or `url(mask.png)` | Mask layer modulating element transparency. |
| `maskSize` | String | `"cover"`, `"contain"`, `"100% 100%"`, `"40px 40px"` | Scale of the mask layer. |
| `maskPosition` | String | `"center"`, `"50% 50%"`, `"top left"` | Offset position of the mask layer. |
| `maskRepeat` | Enum | `"no-repeat"`, `"repeat"`, `"repeat-x"`, `"repeat-y"` | Tiling behavior for mask images. |
| `maskType` | Enum | `"alpha"`, `"luminance"` | Whether mask uses alpha transparency or Rec. 709 luminance (luma track mattes). |

### Supported `filter` Functions
- `blur(px)`: Gaussian blur (e.g. `blur(12px)`)
- `brightness(amount)`: Multiplier (e.g. `brightness(1.3)`)
- `contrast(amount)`: Multiplier (e.g. `contrast(1.2)`)
- `drop-shadow(dx dy blur color)`: Drop shadow (e.g. `drop-shadow(0 8px 16px rgba(0,0,0,0.6))`)
- `grayscale(amount)`: `0.0` to `1.0` or percentage (e.g. `grayscale(100%)`)
- `hue-rotate(deg)`: Degree rotation on color wheel (e.g. `hue-rotate(90deg)`)
- `invert(amount)`: Color inversion (e.g. `invert(100%)`)
- `saturate(amount)`: Color saturation multiplier (e.g. `saturate(1.8)`)
- `sepia(amount)`: Nostalgic sepia tone filter (e.g. `sepia(0.6)`)

### Supported `clipPath` Shapes
- `circle(50% at 50% 50%)`
- `ellipse(40% 50% at 50% 50%)`
- `inset(10px round 12px)`
- `polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)`
- `path("M 0 0 L 100 0 L 50 100 Z")`

### Example: Screen Blend Mode Light Leak Overlay
```json
{
  "tag": "div",
  "style": {
    "position": "absolute",
    "top": 0,
    "left": 0,
    "width": "100%",
    "height": "100%",
    "background": "radial-gradient(circle at 80% 20%, rgba(244,63,94,0.6), transparent 60%)",
    "mixBlendMode": "screen"
  }
}
```

---

## 11. HTML Tables

Dedicated properties for styling `<table>`, `<thead>`, `<tbody>`, `<tr>`, `<th>`, and `<td>` structures.

| Property | Type | Valid Values | Description |
| :--- | :--- | :--- | :--- |
| `verticalAlign` | Enum | `"baseline"`, `"top"`, `"middle"`, `"bottom"`, `"sub"`, `"super"`, `"text-top"`, `"text-bottom"` | Vertical alignment of cell content inside `<td>` / `<th>`. |
| `borderCollapse` | Enum | `"collapse"`, `"separate"` | Whether table cell borders are shared or separated. |
| `borderSpacing` | Length | Pixels (`8`, `"8px"`, `"12px"`) | Gap spacing between adjacent cells when `borderCollapse: "separate"`. |
| `tableLayout` | Enum | `"auto"`, `"fixed"` | Algorithm used to lay out table cells and columns. |
| `captionSide` | Enum | `"top"`, `"bottom"` | Position of the table `<caption>` element. |

---

## 12. Procedural Background Patterns

In addition to image URLs and CSS gradients, J2V has built-in **high-DPI procedural vector patterns** that render instantly with zero network or disk overhead. Use them in `background` or `backgroundImage`:

| Pattern Key | Description | Best Used For |
| :--- | :--- | :--- |
| `"pattern:grid"` or `"grid"` | 40×40px crisp white grid lines with center crosshairs | Tech HUDs, financial charts, dashboards |
| `"pattern:blueprint"` or `"blueprint"` | 50×50px cyan architectural grid with major/minor grid lines | Technical diagrams, engineering specs, architecture showcases |
| `"pattern:dots"` or `"dots"` | 24×24px dot matrix array | Modern SaaS video cards, minimalist backgrounds |
| `"pattern:stripes"` or `"stripes"` | 32×32px 45-degree diagonal warning/accent stripes | Danger banners, construction callouts, tech accents |
| `"pattern:checkerboard"` or `"checkerboard"` | 32×32px transparency checkerboard | Transparency preview, graphic editing demos |

### Example
```json
{
  "tag": "div",
  "style": {
    "width": "100%",
    "height": "100%",
    "backgroundColor": "#090d16",
    "backgroundImage": "pattern:blueprint",
    "backgroundRepeat": "repeat"
  }
}
```
