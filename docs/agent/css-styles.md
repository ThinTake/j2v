# CSS Styles, Spacing Scale & Layout Discipline

J2V uses Taffy Flexbox & CSS Grid for deterministic layout before Skia rasterization. Two equivalent forms:

```json
{"tag": "div", "style": {"display": "flex", "flexDirection": "row", "gap": "24px"}}
{"tag": "div", "style": "display: flex; flex-direction: row; gap: 24px;"}
```

**Casing rule:** style *objects* must be strictly camelCase (`fontSize`, `boxSizing`). Kebab-case (`font-size`) is valid only in the CSS *string* form — objects with kebab-case fail validation.

Units: `px`, bare number, `%`, `em/rem`, `vw/vh/vmin/vmax`. Colors: hex, `rgb()/rgba()`, `hsl()`, `oklab()/oklch()`, `color-mix()`, named colors.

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
    "padding": "80px 120px",
    "display": "flex",
    "flexDirection": "column",
    "justifyContent": "spaceBetween",
    "gap": "32px"
  }
}
```

- **BOX-MODEL RULE**: Sizing defaults to `content-box`. **Never** combine `width: "100%"` or `height: "100%"` with `padding` unless you also set `"boxSizing": "border-box"` — otherwise padding adds to 100% and overflows off-screen.
- **VERTICAL FILL RULE**: A `height: "100%"` shell with `justifyContent: "spaceBetween"` (Header + Main Stage + Bottom Telemetry/Summary Bar) or `justifyContent: "center"` with a `560px–680px` main stage automatically balances the 1080p frame with zero dead-space deserts.

## 2. Geometric Spacing & Padding Scale

Never use arbitrary pixel values (`17px`, `23px`, `37px`). Use this strict geometric scale:

| Token | Value | Where to Use |
| :--- | :--- | :--- |
| **Micro** | `8px – 12px` | Kicker-to-headline gap, inline icon-to-label gap |
| **Compact** | `16px – 20px` | Title-to-subtitle gap, bullet list row gap |
| **Standard** | `24px – 32px` | Card internal gap, standard grid gap (9:16), form rows |
| **Group** | `40px – 48px` | Card internal padding (`40px 48px`), multi-column gap (16:9) |
| **Section** | `64px – 80px` | Split-stage column separation, outer top/bottom frame margin (16:9) |
| **Safe Margin** | `96px – 120px` | Outer left/right frame margin (16:9), top/bottom safe zones |

- **Vertical Separation Ratio**: Space between distinct layout groups (`48px–64px`) must be **≥ 2.5×** the internal gap between a heading and its body copy (`16px–20px`).
- **Inline Text Separation**: Never place two `<span>` or `<text>` nodes inside a flex row without `"gap": "10px"` or a trailing space — otherwise labels mash together (`"TRACK 1 — VOICESupertonic"`).

## 3. Kickers & Pill Badges (Never-Wrap & Never-Clip Rules)

In CSS/Taffy flex columns (`flexDirection: "column"`), children default to `alignItems: "stretch"`. A pill without `alignSelf: "flex-start"` stretches or wraps its text onto 2 lines, spilling out of its rounded border.

### Option A: Clean Typographic Kicker (Recommended — Zero Slop, Zero Clipping)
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
  "content": "SYSTEM ARCHITECTURE · ENGINE V2"
}
```

### Option B: Unbreakable Single-Line Pill Badge (Max 3–4 Words)
Whenever you render a bordered/filled pill or chip, you **MUST** include `"whiteSpace": "nowrap"`, `"flexShrink": 0`, and `"alignSelf": "flex-start"` (or `"center"`), and **never** set a fixed `width` or `height`:

```json
{
  "tag": "div",
  "style": {
    "alignSelf": "flex-start",
    "whiteSpace": "nowrap",
    "flexShrink": 0,
    "padding": "10px 22px",
    "backgroundColor": "rgba(56, 189, 248, 0.12)",
    "borderRadius": "9999px",
    "borderWidth": "1px",
    "borderStyle": "solid",
    "borderColor": "#38bdf8",
    "fontSize": "16px",
    "fontWeight": 700,
    "letterSpacing": "1.2px",
    "color": "#38bdf8"
  },
  "content": "NATIVE SKIA PIPELINE"
}
```

## 4. Borders, Surfaces & Variable Substitution Gotcha

- **Tone-Step First**: Separate cards from the scene background using a 4%–8% lightness step (`backgroundColor: "#131c2e"` on `#090d16`) or a bold left accent bar (`borderLeft: "6px solid #38bdf8"`).
- **VARIABLE BORDER GOTCHA**: Writing `"border": "2px solid ${border}"` can fail shorthand variable matching. Whenever using `${...}` variables for borders, use explicit longhand properties:
  ```json
  {
    "borderWidth": "2px",
    "borderStyle": "solid",
    "borderColor": "${border}"
  }
  ```
- **Elevated Surface Card Recipe**:
  ```json
  {
    "backgroundColor": "#131c2e",
    "borderRadius": "20px",
    "padding": "40px 48px",
    "boxSizing": "border-box",
    "borderWidth": "1px",
    "borderStyle": "solid",
    "borderColor": "rgba(255, 255, 255, 0.12)",
    "boxShadow": "0 24px 48px rgba(0, 0, 0, 0.35)"
  }
  ```

## 5. Shared Stylesheets (DRY Layout Classes)

Instead of repeating layout and surface properties on every card, define project-level `"styles"` and bind via `"attrs": {"class": "card"}` (note: keep `fontWeight` and `whiteSpace` in node `style: {}` objects rather than stylesheet strings to avoid CSS string parser warnings):

```json
"styles": [
  ".shell { width: 100%; height: 100%; box-sizing: border-box; padding: 80px 120px; display: flex; flex-direction: column; justify-content: space-between; }",
  ".card { background-color: #131c2e; border-radius: 20px; padding: 40px; box-sizing: border-box; border: 1px solid rgba(255,255,255,0.10); }",
  ".pill { align-self: flex-start; flex-shrink: 0; padding: 10px 22px; border-radius: 9999px; font-size: 16px; }"
]
```

## 6. Supported Flexbox, Grid & Text Properties

- **Flexbox**: `display(flex|grid|block|none)`, `flexDirection(row|column|rowReverse|columnReverse)`, `flexWrap`, `justifyContent(flexStart|center|flexEnd|spaceBetween|spaceAround|spaceEvenly)`, `alignItems`, `alignSelf`, `alignContent`, `flexGrow/Shrink/Basis`, `flex("1 1 0%")`, `gap/rowGap/columnGap`.
- **Grid**: `gridTemplateColumns("1fr 1fr"|"repeat(3, 1fr)"|"640px 1fr")`, `gridTemplateRows`, `gridTemplateAreas`, `gridColumn`, `gridRow`, `justifyItems/justifySelf`.
- **Typography**: `color`, `fontFamily`, `fontSize`, `fontWeight(100-900|bold)`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `textTransform`, `whiteSpace`, `textWrap(balance)`, `textOverflow`, `lineClamp`, `textShadow`, `textStroke`, `fontVariantNumeric(tabular-nums)`.
