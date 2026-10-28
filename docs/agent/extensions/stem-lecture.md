# Extension: Science, Math & Engineering Lecture (`stem-lecture`)

Use for university-style lectures, physics/thermodynamics explainers, mathematical derivations, and algorithm proofs (`1920x1080`, 60–120s).

## 1. Narrative Arc & Academic Cadence

- **Act Structure**: Physical Intuition → Formal Equation (`<math>`) → Worked Numerical Example → Verification / Glossary Check.
- **Narration**: Patient lecturer persona, ~120 WPM (`pace: 0.90`). Explicitly name every Greek symbol and variable on first mention (*"Here, eta represents Carnot thermal efficiency"*). Work one concrete numerical calculation end-to-end. Captions **OFF** (equations, diagrams, and symbol glosses carry clarity).

## 2. Curated STEM Palettes & Color Semantics

- **Default — University Chalkboard**:
  `bg: "#183029"`, `surface: "#224239"`, `surfaceAlt: "#2C5449"`, `text: "#FBF7EC"`, `muted: "#A8C3B9"`, `accent: "#FBBF24"`, `accent2: "#7DD3FC"`, `border: "#3A6357"`.
- **Systems / Physics — Technical Blueprint**:
  `bg: "#152C6B"`, `surface: "#1E3A8A"`, `surfaceAlt: "#2746A5"`, `text: "#FFFFFF"`, `muted: "#BFDBFE"`, `accent: "#7DD3FC"`, `accent2: "#FDE68A"`, `border: "#3B82F6"`.
- **Semantic Tracing Rule**: Primary `${accent}` (`#FBBF24`) traces the active physical quantity or term under discussion (heat flow, current, active variable); secondary `${accent2}` (`#7DD3FC`) traces return/baseline flow; base equation text remains in `#FBF7EC`.

## 3. Pedagogical Stage Blueprint (Diagram + Formula Bar + Symbol Gloss)

Fill the 1080p frame using a 60/40 Split or 3-Tier Pedagogical Stage:
- **Left / Center Stage (60% width, `height: "660px"`)**: Progressive SVG schematic or `<chart>` curve.
- **Right Pedagogical Stack (40% width, `height: "660px"`)**:
  1. Top Card: Native `<math>` Typst equation (`height: "220px"`) + 1-line semantic gloss.
  2. Bottom Card: Symbol legend / worked calculation steps (`height: "410px"`).

```json
{
  "tag": "div",
  "id": "formula-card",
  "style": {
    "width": "100%", "backgroundColor": "#224239", "borderRadius": "20px",
    "padding": "36px 40px", "boxSizing": "border-box",
    "borderLeft": "6px solid #fbbf24",
    "display": "flex", "flexDirection": "column", "gap": "20px"
  },
  "children": [
    {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "#fbbf24"}, "content": "EULER'S IDENTITY"},
    {
      "tag": "math",
      "content": "$ e^(i pi) + 1 = 0 $",
      "style": {"width": "100%", "height": "120px", "color": "#fbf7ec", "fontSize": "44px"}
    },
    {"tag": "p", "style": {"fontSize": "22px", "lineHeight": 1.45, "color": "#a8c3b9"}, "content": "Links exponential rotation in the complex plane directly to trigonometric phase."}
  ]
}
```

## 4. STEM Engine Traps (Mandatory)

1. **INLINE `<svg>` LITERAL HEX RULE**: Variable substitution (`${accent}`) does **NOT** run inside inline `<svg>` `content` strings! Writing `stroke="${accent}"` fails silently and renders invisible diagram lines. Always write literal hex codes (`stroke="#fbbf24"`, `stroke="#7dd3fc"`, `fill="#224239"`) inside `<svg>` strings.
2. **STROKE WIDTH FLOOR**: Keep all SVG diagram strokes **≥ 3px** at 1080p so vectors stay crisp after video encoding.
3. **NATIVE `<math>` ONLY**: Always render equations with `<math>` (Typst syntax) — never approximate fractions or integrals with plain text or raster images.
