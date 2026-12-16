# Extension: Science, Math & Engineering Lecture (`stem-lecture`)

Use for university-style lectures, physics/thermodynamics explainers, mathematical derivations, and algorithm proofs (`1920x1080`, 45–120s).

## 1. The "Geometry Before Algebra" Law & Anti-Slop Rules

1. **SHOW THE GEOMETRY FIRST, EQUATION SECOND**:
   - **Example — avoid:** Rendering a STEM lecture as SaaS dashboard cards on a `#090d16` blue/purple grid!
   - **REQUIRED**: Dedicate **55%–60% of the stage** to a live **Geometric / Physical Canvas** (an inline `svg` coordinate plane with plotted curves, tangent lines, phase circles, force vectors, optics rays, or circuit schematics — use native SMIL `<animate>`/`<animateMotion>`/`<animateTransform>` for continuous orbits, wave phases, and moving vectors, and `draw`/`drawIds`/`step`/`visibleIds` from `onFrame` for speech-synced construction steps — OR a `3d` geometric solid / `chart` (`type: "line"`) plot), and **40% of the stage** to the **Pedagogical Derivation Stack** (native `math` RaTeX/LaTeX formulas + color-matched variable legend).
2. **COLOR = MATHEMATICAL MEANING**:
   - Assign a consistent color to each physical quantity across both the `svg` geometry and the `math` cards:
     - Primary variable / active force = **Chalk Amber `#F59E0B`**
     - Secondary variable / velocity / wave = **Sky Cyan `#38BDF8`**
     - Restoring force / error / bound = **Coral Rose `#FB7185`**
     - Base chalk ink = **`#FAF6EE`** on **Warm Forest Chalkboard `#122620`** (or `#18181B` on **Oxford Textbook Ivory `#FAF7F0`**).
   - **ZERO full-screen `pattern:grid` or `pattern:blueprint`** on the scene background! Draw coordinate axes (`x`, `y`) strictly inside the `svg` figure box.

## 2. Locked STEM Palettes

```json
"fonts": ["Playfair Display", "Inter", "JetBrains Mono"],
"variables": {
  "bg": "#122620", "surface": "#1B372F", "surfaceAlt": "#23473D",
  "text": "#FAF6EE", "muted": "#A3C2B8", "accent": "#F59E0B",
  "accent2": "#38BDF8", "accent3": "#FB7185", "border": "#2E5A4E"
}
```

## 3. Complete Pedagogical Stage Blueprint (60% Geometric `svg` Plot + 40% `math` Derivation Stack)

```json
{
  "tag": "div",
  "id": "stem-lecture-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "64px 104px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "style": {"width": "100%", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "flex-end", "borderBottom": "2px solid #2E5A4E", "paddingBottom": "16px"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "8px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "#F59E0B"}, "content": "LECTURE 04 · HARMONIC OSCILLATIONS & DAMPING"},
            {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "56px", "fontWeight": 800, "color": "#FAF6EE"}, "content": "Underdamped Phase Envelope & Decay"}
          ]
        },
        {"tag": "div", "style": {"alignSelf": "flex-end", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "8px 18px", "backgroundColor": "#1B372F", "borderRadius": "8px", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#F59E0B", "fontSize": "16px", "fontWeight": 700, "color": "#F59E0B"}, "content": "ζ = 0.18 (UNDERDAMPED)"}
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "height": "620px", "display": "flex", "flexDirection": "row", "gap": "36px"},
      "children": [
        {
          "tag": "div",
          "id": "geometry-plot-stage",
          "style": {
            "flex": "1.4 1 0%", "height": "100%", "backgroundColor": "#1B372F",
            "borderRadius": "16px", "padding": "28px", "boxSizing": "border-box",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#2E5A4E",
            "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
          },
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "1.5px", "color": "#A3C2B8"}, "content": "GEOMETRIC PHASE PLOT · x(t) = A e^(-γt) cos(ωt)"},
            {
              "tag": "svg",
              "style": {"width": "100%", "height": "480px", "objectFit": "contain"},
              "content": "<svg viewBox='0 0 900 460' xmlns='http://www.w3.org/2000/svg'><rect width='900' height='460' rx='10' fill='#142B24'/><line x1='70' y1='230' x2='850' y2='230' stroke='#52796F' stroke-width='3'/><line x1='70' y1='40' x2='70' y2='420' stroke='#52796F' stroke-width='3'/><path d='M 70 60 Q 320 155 840 212' fill='none' stroke='#F59E0B' stroke-width='4' stroke-dasharray='10 8'/><path d='M 70 400 Q 320 305 840 248' fill='none' stroke='#F59E0B' stroke-width='4' stroke-dasharray='10 8'/><path d='M 70 60 C 120 60, 145 375, 195 375 C 245 375, 270 115, 320 115 C 370 115, 395 325, 445 325 C 495 325, 520 165, 570 165 C 620 165, 645 275, 695 275 C 745 275, 775 205, 840 225' fill='none' stroke='#38BDF8' stroke-width='6'/><circle cx='320' cy='115' r='10' fill='#FB7185' stroke='#FAF6EE' stroke-width='3'/><text x='340' y='102' fill='#F59E0B' font-family='Inter' font-size='20' font-weight='800'>Envelope ±A e^(-γt)</text><text x='590' y='150' fill='#38BDF8' font-family='Inter' font-size='20' font-weight='800'>Carrier cos(ω_d t)</text><text x='830' y='265' fill='#FAF6EE' font-family='Inter' font-size='18' font-weight='700'>t (sec)</text></svg>"
            }
          ]
        },
        {
          "tag": "div",
          "style": {"flex": "1 1 0%", "height": "100%", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "20px"},
          "children": [
            {
              "tag": "div",
              "id": "equation-card-1",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "style": {"backgroundColor": "#1B372F", "borderRadius": "16px", "padding": "28px 32px", "borderLeft": "6px solid #F59E0B", "display": "flex", "flexDirection": "column", "gap": "14px"},
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#F59E0B"}, "content": "GOVERNING DIFFERENTIAL EQUATION"},
                {"tag": "math", "content": "m\\frac{d^2 x}{dt^2} + c\\frac{dx}{dt} + kx = 0", "style": {"width": "100%", "height": "90px", "color": "#FAF6EE", "fontSize": "34px"}},
                {"tag": "p", "style": {"fontSize": "20px", "color": "#A3C2B8"}, "content": "Restoring spring stiffness k competes against viscous damping c."}
              ]
            },
            {
              "tag": "div",
              "id": "equation-card-2",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "style": {"backgroundColor": "#1B372F", "borderRadius": "16px", "padding": "28px 32px", "borderLeft": "6px solid #38BDF8", "display": "flex", "flexDirection": "column", "gap": "14px"},
              "animations": [
                {
                  "triggerBy": "voice1@word:envelope",
                  "duration": "0.55s",
                  "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
                  "properties": {
                    "opacity": {"from": 0.30, "to": 1.0},
                    "transform": {"from": "scale(0.95) translateY(12px)", "to": "scale(1.02) translateY(0px)"}
                  }
                }
              ],
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#38BDF8"}, "content": "CLOSED-FORM SOLUTION"},
                {"tag": "math", "content": "x(t) = A e^{-\\gamma t} \\cos(\\omega_d t - \\phi)", "style": {"width": "100%", "height": "90px", "color": "#FAF6EE", "fontSize": "34px"}},
                {"tag": "p", "style": {"fontSize": "20px", "color": "#A3C2B8"}, "content": "Amber exponential decay bounds the cyan cosine oscillation."}
              ]
            }
          ]
        }
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "backgroundColor": "#1B372F", "borderRadius": "12px", "padding": "18px 32px", "boxSizing": "border-box", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
      "children": [
        {"tag": "p", "style": {"fontSize": "20px", "fontWeight": 700, "color": "#F59E0B"}, "content": "γ = c / (2m)  ·  Damping Attenuation Rate"},
        {"tag": "p", "style": {"fontSize": "20px", "fontWeight": 700, "color": "#38BDF8"}, "content": "ω_d = √(ω_0² - γ²)  ·  Damped Natural Frequency"}
      ]
    }
  ]
}
```
