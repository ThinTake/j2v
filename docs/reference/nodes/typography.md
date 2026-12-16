# Typography Nodes Reference

J2V provides native typography nodes for headlines, body copy, inline markup, and kinetic text reveals. Text is shaped with HarfBuzz and rendered via Google Skia (`skia-safe`) with full support for OpenType ligatures, bidirectional text (BiDi), CJK glyph fallbacks, emoji, multi-stop text stroke outlines, drop shadows, and deterministic typewriter animations.

---

## 1. Tag Vocabulary & Default Semantics

J2V supports standard HTML-compatible typography tags. When a node tag matches one of the known typography tags, the engine applies user-agent (UA) default rules during the computed style pass before layout and shaping.

| Tag | Intended Role | UA Default `fontSize` | UA Default `fontWeight` | UA Default `fontStyle` | Inherits Parent Typography |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `h1` | Primary hero headline | `2.0em` (32px at root 16px) | `700` (Bold) | `normal` | Yes |
| `h2` | Section headline | `1.5em` (24px at root 16px) | `700` (Bold) | `normal` | Yes |
| `h3` | Subsection / Card title | `1.17em` (18.72px at root 16px) | `700` (Bold) | `normal` | Yes |
| `h4` | Component header | `1.0em` (16px at root 16px) | `700` (Bold) | `normal` | Yes |
| `h5` | Sub-header / Label | `0.83em` (13.28px at root 16px) | `700` (Bold) | `normal` | Yes |
| `h6` | Overline / Eyebrow text | `0.67em` (10.72px at root 16px) | `700` (Bold) | `normal` | Yes |
| `p` | Body paragraph | Inherit (`1.0em`) | Inherit (`400`) | `normal` | Yes |
| `span` | Generic inline text block | Inherit (`1.0em`) | Inherit (`400`) | Inherit | Yes |
| `text` | Engine generic text node | Inherit (`1.0em`) | Inherit (`400`) | Inherit | Yes |
| `strong`, `b` | Standalone bold container | Inherit (`1.0em`) | `700` (Bold) | Inherit | Yes |
| `em`, `i` | Standalone italic container | Inherit (`1.0em`) | Inherit (`400`) | `italic` | Yes |
| `address`, `cite`, `dfn`, `var` | Italic standalone containers (`address` is block-level) | Inherit (`1.0em`) | Inherit (`400`) | `italic` | Yes |
| `code`, `kbd`, `samp`, `pre` | Monospace containers (`pre` also preserves whitespace: UA `whiteSpace: pre`) | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `u`, `ins` | Underlined containers | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `s`, `del` | Struck-through containers | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `mark` | Highlighted container | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `a` | Link container (`attrs.href` non-interactive in video) | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `abbr` | Abbreviation container (dotted underline when `attrs.title` set) | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |
| `small` | Reduced-size container | `0.833em` | Inherit (`400`) | Normal | Yes |
| `sub` | Subscript container | `0.833em` | Inherit (`400`) | Normal | Yes |
| `sup` | Superscript container | `0.833em` | Inherit (`400`) | Normal | Yes |
| `q`, `data`, `time`, `bdi`, `bdo`, `br`, `wbr` | Inline semantic containers (see §4 for IFC behavior) | Inherit (`1.0em`) | Inherit (`400`) | Normal | Yes |

UA text decorations/colors for the rows above: `mark` paints a `#ffff00` background with black text; `a` paints `#0000ee` underlined text; `small`/`sub`/`sup` scale to `0.833em` (with `∓0.33em` baseline shifts for `sub`/`sup`); `abbr[title]` gets a dotted underline. All of these apply only when the author left the corresponding property unset.

> [!NOTE]
> Any node containing a non-empty `content` string (and whose tag is not an explicit canvas element such as `video`, `img`, `chart`, or `rich-code`) defaults to paragraph text rendering.

---

## 2. The CSS Cascade & Inheritance

During computed style evaluation ([`computed.rs`](../../../crates/j2v-types/src/computed.rs)), styles resolve via standard cascading priority:

$$\text{Explicit Style} > \text{UA Tag Defaults} > \text{Inherited Ancestor Style} > \text{Root Scene Defaults}$$

### Root Defaults
If not specified on an ancestor or the node itself:
- **`meta.rootFontSize`**: Defaults to `16.0px` (`DEFAULT_TEXT_FONT_SIZE`).
- **`meta.rootColor`**: Defaults to `#ffffff` (White).
- **`fontFamily`**: Defaults to `"Google Sans"`.
- **`fontWeight`**: Defaults to `400` (Normal).
- **`textAlign`**: Defaults to `"left"`.
- **`direction`**: Defaults to `"ltr"`.

### Parent-Relative `em` Scaling
Heading sizes are computed relative to the **parent node's computed font size**. For example, inside a container with `style.fontSize: "30px"`:
- An `h1` computes to $30\text{px} \times 2.0 = 60\text{px}$.
- An `h2` computes to $30\text{px} \times 1.5 = 45\text{px}$.
- An `h6` computes to $30\text{px} \times 0.67 = 20.1\text{px}$.

### Inherited Properties
Typography styles set on parent containers (`div`, `flex`, `row`, `grid`) cascade down to all descendant text nodes:
- `color`, `fontFamily`, `fontSize`, `fontWeight`, `fontStyle`
- `lineHeight`, `letterSpacing`, `wordSpacing`
- `textAlign`, `direction`, `textTransform`
- `fontVariantNumeric`, `fontFeatureSettings`
- `textShadow`, `whiteSpace`, `wordBreak`, `overflowWrap`, `visibility`

---

## 3. Node Schema & Properties

```typescript
interface TypographyNode {
  tag: "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "span" | "text" | "strong" | "em"
     | "b" | "i" | "u" | "s" | "code" | "kbd" | "samp" | "mark" | "small" | "sub" | "sup" | "q"
     | "a" | "abbr" | "bdi" | "bdo" | "br" | "wbr" | "cite" | "dfn" | "var" | "data" | "time"
     | "del" | "ins" | "address" | "pre";
  id?: string;
  start?: string | number;
  duration?: string | number;
  end?: string | number;
  triggerBy?: string | string[];

  /** Text payload. Supports inline HTML formatting tags. */
  content: string;

  /** Node-specific attributes and typewriter controls */
  attrs?: {
    /** Enables character-by-character typing reveal across the node lifespan */
    typing?: boolean;
    /** Typewriter configuration options */
    typewriter?: {
      /** Characters per second (default: 30) */
      speed?: number;
      /** Cursor character displayed during typing (default: "|") */
      cursor?: string;
      /** Delay before typing starts (e.g., "0.5s", 0.5) */
      delay?: string | number;
      /** Enable cursor opacity flickering / blinking (default: true) */
      flicker?: boolean;
    };
    /** Toggle active block cursor for typing animation */
    caret?: boolean;
    [key: string]: any;
  };

  /** Typography and box model styling */
  style?: TextStyle;

  /** Entrance and exit presets */
  animationIn?: AnimationIn;
  animationOut?: AnimationOut;
  animations?: PropertyAnimation[];
}
```

---

## 4. Inline Formatting Spans

J2V supports rich text formatting via an inline HTML parser ([`text.rs`](../../../crates/j2v-render/src/text.rs)). Inline tags allow restyling words or sub-spans within a single paragraph without breaking layout flow:

| Inline Tag | Aliases | Description | Visual Output |
| :--- | :--- | :--- | :--- |
| `<b>`, `<strong>` | — | Sets font weight to `700` (Bold). | **Bold Text** |
| `<i>`, `<em>` | — | Synthesizes italic font slant. | *Italic Text* |
| `<u>` | — | Draws solid underline using current text color. | <u>Underlined Text</u> |
| `<s>`, `<del>`, `<strike>` | `<del>`, `<strike>` | Draws strikethrough line across run center. | ~~Strikethrough Text~~ |
| `<mark>` | — | Renders a golden rounded pill highlight with bold text. Add `annotate="…"` for a hand-drawn animated reveal (see below). | Highlighted token |
| `<small>` | — | Multiplies font size by `0.75×` (compounds if nested). | Reduced point size |
| `<sup>` | — | Raised by `-0.35em` relative offset and scaled to `0.75×` size via baseline slot. | $E = mc^2$ |
| `<sub>` | — | Lowered by `+0.25em` relative offset and scaled to `0.75×` size via baseline slot. | $\text{H}_2\text{O}$ |
| `<span>` | — | Applies color tint via `color` or `style="color: ..."` attributes. | Colored text span |
| `<code>` | `<samp>`, `<tt>` | Monospace `0.9×` font with slate rounded background pill. | `code_run()` |
| `<kbd>` | — | Monospace `0.85×` bold font with bordered keystroke pill. | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| `<pre>` | — | Monospace font preserving literal `\n` linebreaks without pill. | Formatted code |
| `<br>`, `<br/>` | `<br/>` | Inserts a hard newline within the paragraph. | Line break |

### Inline Tags as Node Tags (IFC)

The same tags also work as **node tags** — children of a block container (`p`, `div`, `label`, …) flow inside one shared SkParagraph Inline Formatting Context instead of separate block boxes, with their UA defaults (§1) applied per run:

- `<b>`/`<strong>`, `<i>`/`<em>`/`<cite>`/`<dfn>`/`<var>`, `<code>`/`<kbd>`/`<samp>`, `<u>`/`<s>`, `<small>`, `<mark>`, `<a>`, `<abbr>` behave as in the table above.
- `<q>` adds quotation marks around its run (nested `<q>` alternates quote style); an empty `<q>` adds nothing.
- `<bdo attrs.dir="rtl">` / `"ltr"` wraps its run in Unicode bidi override controls and sets direction when unset; `<bdi>` wraps its run in isolate controls.
- `<br>` inserts a hard break inside the run; a standalone `<br>` node occupies one empty line (its `fontSize` × `lineHeight`).
- `<wbr>` emits a zero-width space (soft-break opportunity) in the run.
- `<sub>`/`<sup>` become measured baseline placeholders in the shared paragraph (see §6) — the surrounding text reflows around them like normal inline content.
- `<del>`/`<ins>` carry UA strikethrough/underline into the run.
- `<data attrs.value>` and `<time attrs.datetime>` are plain inline runs; `<abbr attrs.title>` gains the dotted underline.

```json
{ "tag": "p", "style": { "fontSize": "28px" }, "children": [
  { "tag": "span", "content": "H" },
  { "tag": "sub", "content": "2" },
  { "tag": "span", "content": "O and E = mc" },
  { "tag": "sup", "content": "2" }
] }
```

### Inline Tag Parsing Rules
1. **Attributes**: Only the `color` attribute is extracted from `<span>` tags (e.g. `<span color="#38bdf8">` or `<span style="color: #38bdf8;">`). Other CSS properties inside inline `style` attributes (such as `font-weight`) are ignored. Use semantic tags like `<strong>`.
2. **Safe Passthrough**: Any XML/HTML tag not in the allowlist (such as `<component>` or mathematical comparisons `x < y`) is treated as literal plain text without raising errors.
3. **Unclosed Tags**: If an inline tag is left unclosed (e.g. `<b>bold to the end`), the formatting spans automatically to the end of the text without throwing an error.

### Animated Text Annotations (`<mark annotate>`)

Hand-drawn annotation reveals drawn progressively behind/around marked words — highlight bands that drag on like a marker, underlines that sweep, sketchy boxes, circles, cross-offs, and brackets. Strokes default to the span text color (`currentColor`); highlight fills default to the mark pill background.

```json
{
  "id": "punchline",
  "tag": "text",
  "triggerBy": "voice@word:forty",
  "duration": "3s",
  "content": "Stop relying on <mark annotate=\"underline\" annotate-color=\"#f97316\" annotate-at=\"0.2s\" annotate-duration=\"0.8s\">manual books</mark> every morning."
}
```

**Timing model.** Node-level `triggerBy` positions the text node on the timeline; per-mark `annotate-at` / `annotate-duration` are offsets in node-local seconds (svelte `at` / `span` window semantics) with easing. Chain nodes with `triggerBy: "prev@start + 0.6s"` to choreograph reveals; stagger marks inside one node with increasing `annotate-at` values.

**Annotation types** (`annotate="…"`):

| Type | Aliases | Draws |
| :--- | :--- | :--- |
| `highlight` (default) | `mark`, `marker` | Wavy marker band wiped left-to-right with a streak second pass. |
| `underline` | `under` | Wavy horizontal stroke below the baseline. |
| `strike` | `strike-through`, `line-through`, `del` | Wavy horizontal stroke through the midline. |
| `box` | `rect`, `sketchout` | Jittered rectangle loop drawn around the word. |
| `circle` | `ellipse`, `oval` | Hand-drawn superellipse (`annotate-curve`: `0` = rectangular, `1` = ellipse). |
| `crossed-off` | `cross`, `x` | Two diagonal strokes drawn in sequence. |
| `bracket` | `brackets` | One bracket per listed side, drawn in order. |
| `none` | `off`, `static` | Opts out: keeps the static pill, ignores any node default. |

**Per-mark attrs** (`annotate-*`, quoted or bare values): `annotate-color` (any `Color`), `annotate-at` / `annotate-duration` / `annotate-span` (seconds, e.g. `"0.5s"`, `"800ms"`), `annotate-delay` (shifts `at`), `annotate-roughness` (`0` = straight, default `1.6`), `annotate-seed` (fixed so repaints don't reshuffle, default `7`), `annotate-stroke-width` (px, else scaled from font size), `annotate-padding` (px, default `5`, `12` for brackets), `annotate-iterations` (stroke passes, default `2`), `annotate-curve` (circle roundness, default `0.5`), `annotate-brackets` (e.g. `"left, right"`), `annotate-multiline` (per-line marks instead of one box), `annotate-easing` (default `easeInOutQuad`), `annotate-rtl` (wipe right-to-left).

**Node-level defaults** (camelCase attrs, apply to marks without their own `annotate`): `annotate`, `annotateType`, `annotateColor`, `annotateAt`, `annotateDuration` / `annotateSpan`, `annotateDelay`, `annotateRoughness`, `annotateSeed`, `annotateStrokeWidth`, `annotatePadding`, `annotateIterations`, `annotateCurve`, `annotateBrackets`, `annotateMultiline`, `annotateEasing`, `annotateRtl`. Example: `"attrs": {"annotate": "underline", "annotateColor": "#facc15", "annotateDuration": "0.6s"}` with `<mark annotate-at="0.1s">one</mark> <mark annotate-at="0.5s">two</mark>` drawing in sequence. A mark with only timing attrs inherits the node kind/style; `annotate="none"` opts a mark out.

---

## 5. Style Reference for Typography

All typography style properties are specified inside `node.style` using standard camelCase syntax:

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `color` | string (`Color`) | Inherited / `#ffffff` | Foreground fill color. Supports Hex (`#fff`, `#38bdf8`), RGB (`rgb(...)`), and RGBA. |
| `fontFamily` | string | `"Google Sans"` | Font family name. Falls back through system and bundled fonts. Monospace stacks: `"Noto Sans Mono"`, `"monospace"`. |
| `fontSize` | length / percentage | Tag UA default | Font point size. Accepts pixels (`"28px"`, `28`), percentages (`"120%"`), `em`, `rem`, `vw`, `vh`. |
| `fontWeight` | number \| string | Tag UA default | Weight multiplier: `100` to `900`, or `"normal"`, `"bold"`. |
| `fontStyle` | string | `"normal"` | Slant configuration: `"normal"`, `"italic"`, or `"oblique"`. |
| `lineHeight` | number \| length | Font metrics | Line height spacing multiplier (e.g. `1.4`, `1.6`) or absolute pixel size. |
| `letterSpacing` | number \| length | `0` | Character tracking in pixels. Negative values tighten glyph spacing. |
| `wordSpacing` | number \| length | `0` | Inter-word spacing addition in pixels. |
| `textAlign` | string | `"left"` | Alignment within layout box: `"left"`, `"center"`, `"right"`, `"justify"`. |
| `direction` | string | `"ltr"` | Primary bidirectional flow: `"ltr"` (Left-to-Right) or `"rtl"` (Right-to-Left). |
| `textTransform` | string | `"none"` | Text casing transformation: `"uppercase"`, `"lowercase"`, `"capitalize"`. Applied prior to shaping. |
| `fontVariantNumeric` | string | `"normal"` | OpenType figure layout: `"tabular-nums"`, `"proportional-nums"`, `"lining-nums"`, `"oldstyle-nums"`, `"slashed-zero"`. |
| `fontFeatureSettings` | string | `null` | Low-level OpenType feature string (e.g. `"tnum 1, smcp 1"`). |
| `textDecoration` | string | `"none"` | Decoration line: `"none"`, `"underline"`, `"line-through"`, `"overline"`. |
| `textDecorationStyle`| string | `"solid"` | Line pattern: `"solid"`, `"double"`, `"dotted"`, `"dashed"`, `"wavy"`. |
| `textDecorationColor`| string | `color` | Color of the decoration stroke. Defaults to the text foreground color. |
| `textDecorationThickness` | number | `1.0` | Thickness multiplier for the decoration line (e.g. `2.0`, `3.5`). |
| `textShadow` | string | `null` | Comma-delimited shadow stack: `"x y blur color"` (e.g. `"0 4px 12px rgba(0,0,0,0.8)"`). |
| `textStroke` | string | `null` | Outline shorthand: `"width color"` (e.g. `"2px #38bdf8"`). Rendered using dual-pass under fill. |
| `textStrokeWidth` | length | `1.0px` | Explicit stroke outline thickness. |
| `textStrokeColor` | string | `color` | Explicit stroke outline color. |
| `baselineShift` | length | `0` | Vertical layout shift in pixels. Positive moves upwards, negative moves downwards. |
| `whiteSpace` | string | `"normal"` | Wrapping behavior: `"normal"` or `"nowrap"` (forces single line). |
| `textWrap` | string | `"wrap"` | Line breaking algorithm: `"nowrap"`, `"balance"`, or `"pretty"`. |
| `textOverflow` | string | `"clip"` | Overflow indicator: `"clip"` or `"ellipsis"`. Requires `whiteSpace: "nowrap"` or `lineClamp`. |
| `lineClamp` | integer | `null` | Maximum line threshold before clamping text with an ellipsis (alias: `maxLines`). |
| `backgroundClip` | string | `null` | Set to `"text"` to mask a gradient `background` across the text glyphs. |

---

## 6. Subscript, Superscript & Baseline Shifting

J2V implements mathematical subscript and superscript formatting through specialized inline runs and baseline placeholders:

### Scale and Offsets
- **`<sup>` (Superscript)**: Scaled to **`0.75×`** point size and shifted by **`-0.35em`** relative offset (upwards).
- **`<sub>` (Subscript)**: Scaled to **`0.75×`** point size and shifted by **`+0.25em`** relative offset (downwards).
- **Accumulation & Compounding**: Shifts accumulate when nested (`a<sup>b<sup>c</sup></sup>` climbs twice) and sizes compound exponentially ($0.75^2 = 0.5625\times$). A `<sup>` placed directly inside `<sub>` nets to approximately zero baseline shift while retaining the reduced scale.

### Skia Placeholder Architecture
Google Skia's internal paragraph engine does not natively support inline `TextStyle` baseline shifts (vertical offsets are ignored during paragraph shaping). To achieve pixel-perfect layout parity:
1. Shifted sub/sup runs are extracted and shaped as independent single-line paragraphs.
2. The base paragraph reserves precise layout slots using **baseline-aligned placeholders**.
3. During rasterization, shifted runs are painted directly into their reserved layout placeholders.

**Key Technical Consequences**:
- Line breaking, text alignment, and bidirectional (BiDi) flow are governed entirely by the base paragraph.
- A long sub/sup run breaks between words like normal text, without breaking mid-run.
- Background pills (such as `<code>` or `<kbd>`) nested inside a shifted run travel seamlessly with the shifted baseline.
- Because the character glyph is shrunk by `0.75×`, the visual indicator of a superscript is its reduced size and top clearance rather than an exaggerated top margin.

### Paragraph-Wide `baselineShift`
In addition to inline `<sup>`/`<sub>` tags, whole paragraphs can be shifted vertically using `style.baselineShift`:
```json
{
  "tag": "p",
  "content": "Floating headline banner",
  "style": {
    "fontSize": "32px",
    "baselineShift": -6
  }
}
```
`baselineShift` applies at paint time: positive values raise the text; negative values lower the text. The node's layout bounding box remains unchanged.

---

## 7. Wrapping, Balancing & Clamping

J2V supports typographic line breaking and text clamping rules:

```json
{
  "tag": "h1",
  "content": "Engineering Real-Time Video Rendering at Scale with Zero Reflow",
  "style": {
    "maxWidth": "800px",
    "textAlign": "center",
    "textWrap": "balance"
  }
}
```

### Wrapping Modes (`textWrap`)
- **`"wrap"` (Default)**: Standard greedy line breaking algorithm.
- **`"balance"`**: Re-breaks headlines to equalize the length of each line, eliminating single-word orphan lines ("widows").
- **`"pretty"`**: Typographic heuristic that avoids hyphenation on the last line and ensures balanced line ends.
- **`"nowrap"`**: Disables line wrapping entirely, forcing all text onto a single continuous line.

### Truncation and Ellipsis (`textOverflow` & `lineClamp`)
To truncate text with a trailing ellipsis (`…`):
1. **Single-Line Truncation**: Pair `whiteSpace: "nowrap"` with `textOverflow: "ellipsis"` and an explicit width or `maxWidth`:
   ```json
   {
     "tag": "p",
     "content": "A very long single-line user status update that must not wrap across multiple lines",
     "style": {
       "maxWidth": "400px",
       "whiteSpace": "nowrap",
       "textOverflow": "ellipsis"
     }
   }
   ```
2. **Multi-Line Clamping**: Use `lineClamp` (or alias `maxLines`) with `textOverflow: "ellipsis"`:
   ```json
   {
     "tag": "p",
     "content": "Comprehensive overview of the distributed rendering pipeline, explaining how worker threads ingest planar YUV buffers and hand off frames to FFmpeg pipes.",
     "style": {
       "lineClamp": 2,
       "textOverflow": "ellipsis",
       "lineHeight": 1.5
     }
   }
   ```

### CSS Grid & Flexbox Caveat (Preventing Grid Blowout)
A node with `whiteSpace: "nowrap"` reports its **full single-line measured width** to Taffy layout. In CSS Grid layouts with `1fr` tracks, a nowrap child can expand the grid column beyond the screen viewport.

> [!TIP]
> To prevent grid track blowout, place the nowrap text node inside a container with `minWidth: 0` or an enclosing flex column with `overflow: "hidden"`.

---

## 8. Typewriter & Typing Animations

J2V supports two distinct kinetic text animation paradigms:

### 1. Wipe Preset (`animationIn.preset: "typewriter"`)
The `typewriter` preset performs a continuous horizontal clip-rect mask wipe across the bounding box of the node during the entrance window:
```json
{
  "tag": "h1",
  "content": "Engineered for Velocity",
  "start": "0.5s",
  "animationIn": {
    "preset": "typewriter",
    "duration": "1.2s",
    "easing": "ease-out"
  }
}
```

### 2. Keystroke Typing Reveal (`attrs.typing` or `preset: "typing"`)
The character-by-character reveal simulates human keyboard entry. Characters appear sequentially alongside a blinking vertical bar caret (`|`).

```json
{
  "tag": "p",
  "content": "Connecting to edge cluster in us-east-1...",
  "start": "1.0s",
  "duration": "3.0s",
  "attrs": {
    "typing": true,
    "caret": true,
    "typewriter": {
      "speed": 35,
      "cursor": "|",
      "delay": "0.2s",
      "flicker": true
    }
  },
  "style": {
    "fontFamily": "Noto Sans Mono",
    "fontSize": "22px",
    "color": "#38bdf8"
  }
}
```

---

## 9. Dual-Pass Text Stroke & Gradient Fills

### Text Stroke (Outlines)
When `textStroke` (or `textStrokeWidth` + `textStrokeColor`) is set, J2V executes a **dual-pass rasterization**:
1. First pass: Strokes glyph paths with `PaintStyle::Stroke` using round joins and caps.
2. Second pass: Fills glyphs with `PaintStyle::Fill` on top of the stroke, ensuring glyph geometry is preserved without thinning the character fill.

```json
{
  "tag": "h1",
  "content": "CINEMATIC IMPACT",
  "style": {
    "fontSize": "72px",
    "fontWeight": 900,
    "color": "#0f172a",
    "textStroke": "3px #38bdf8",
    "textShadow": "0 10px 25px rgba(56, 189, 248, 0.4)"
  }
}
```

### Gradient Fills (`backgroundClip: "text"`)
You can fill text characters with multi-stop linear or radial gradients by specifying a `background` gradient and setting `backgroundClip: "text"`:

```json
{
  "tag": "h1",
  "content": "Next Generation Rendering",
  "style": {
    "fontSize": "64px",
    "fontWeight": 800,
    "background": "linear-gradient(135deg, #38bdf8 0%, #a855f7 50%, #ec4899 100%)",
    "backgroundClip": "text"
  }
}
```

---

## 10. Complete Project Examples

### Example 1: Editorial Title Card with Subscript and Inline Pills
```json
{
  "version": "1.0",
  "meta": {
    "title": "Typography Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "rootFontSize": 16,
    "rootColor": "#f8fafc"
  },
  "scenes": [
    {
      "id": "hero_text",
      "duration": "5s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "justifyContent": "center",
            "alignItems": "center",
            "width": "100%",
            "height": "100%",
            "gap": "24px",
            "padding": "60px"
          },
          "children": [
            {
              "tag": "h6",
              "content": "ANALYTICS ENGINE V4",
              "style": {
                "letterSpacing": "4px",
                "color": "#38bdf8",
                "textTransform": "uppercase"
              }
            },
            {
              "tag": "h1",
              "content": "Real-time query on <code>O(1)</code> memory",
              "style": {
                "fontSize": "56px",
                "textAlign": "center"
              }
            },
            {
              "tag": "p",
              "content": "Computes reaction speed for H<sub>2</sub>O and CO<sub>2</sub> across <span color=\"#4ade80\">100,000</span> partitions with <mark>zero allocation</mark> overhead.",
              "style": {
                "fontSize": "26px",
                "color": "#94a3b8",
                "textAlign": "center",
                "maxWidth": "1100px",
                "lineHeight": 1.6
              }
            }
          ]
        }
      ]
    }
  ]
}
```

### Example 2: Financial Metric with Tabular Figures
```json
{
  "tag": "p",
  "content": "+$1,429,850.50",
  "style": {
    "fontFamily": "Noto Sans Mono",
    "fontSize": "42px",
    "fontWeight": 700,
    "color": "#22c55e",
    "fontVariantNumeric": "tabular-nums",
    "letterSpacing": "-0.5px"
  }
}
```

---

## 11. Troubleshooting Reference

| Symptom | Underlying Cause | Concrete Solution |
| :--- | :--- | :--- |
| **Raw tags visible in output** (e.g. `<bold>Text</bold>` rendered literally) | Tag is not on the 12-item allowlist. Unknown tags are treated as literal text. | Use standard allowlisted tags: `<b>`, `<strong>`, `<i>`, `<em>`, `<u>`, `<s>`, `<mark>`, `<small>`, `<sup>`, `<sub>`, `<code>`, `<kbd>`, `<pre>`, `<br>`. Replace `<bold>` with `<strong>` or `<b>`. |
| **Inline `<span style="font-weight: bold">` has no effect** | The inline parser extracts **only the `color` attribute** from `<span>` tags. Other CSS properties are discarded. | Use `<strong color="#38bdf8">` or nest `<span color="..."><strong>Text</strong></span>`. |
| **Emojis render in black and white or as wireframe outlines** | System font fallback resolved to a monochromatic glyph cut (e.g. Segoe UI Symbol instead of Segoe UI Emoji). | Ensure `fontFamily` includes a color emoji fallback (e.g. `"Google Sans, Noto Color Emoji, Segoe UI Emoji, sans-serif"`). |
| **Line breaks in `content` are ignored** | Whitespace normalization in standard layout mode collapsed consecutive newlines into single spaces. | Insert explicit `<br>` tags within `content`, or switch the container to `<pre>` or set `"style": { "whiteSpace": "pre-wrap" }`. |
| **Unclosed inline tag styles rest of document** | If an inline tag (e.g. `<b>Text`) lacks a closing `</b>`, formatting automatically persists to the end of the paragraph. | Always close tags explicitly (`<b>Text</b>`), or rely on auto-closure if styling the whole tail run is intended. |
| **`<sup>` or `<sub>` does not appear shifted** | Characters are scaled to $0.75\times$, which absorbs much of the vertical raise at the upper cap height. | Check alignment against an adjacent full-size character. The clearance beneath the baseline confirms proper slotting. |
| **CSS Grid track blows out past viewport width** | A child with `whiteSpace: "nowrap"` reports its full unwrapped width to Taffy layout. | Wrap the text node in a container with `minWidth: 0` or place it inside a flex column with `overflow: "hidden"`. |
| **`textOverflow: "ellipsis"` does not truncate text** | `textOverflow: "ellipsis"` requires an explicit clamping threshold. | Add `whiteSpace: "nowrap"` (for single-line clamp) or `"lineClamp": 2` (for multi-line clamp), plus an explicit `maxWidth` or container width. |
| **`typing` animation reveals characters too fast or slow** | When using `attrs.typing: true`, progress is bound to the node's total lifespan (`start` to `end`). | Adjust `duration` on the node, or configure explicit characters-per-second via `"attrs": { "typewriter": { "speed": 30 } }`. |
| **Overline rule painted in wrong location** | Skia's internal paragraph renderer misplaces `OVERLINE` at the underline baseline. | J2V automatically draws manual overlines above glyph ascenders. Ensure you are running J2V v1.0+. |
