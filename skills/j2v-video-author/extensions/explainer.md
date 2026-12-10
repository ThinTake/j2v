# Extension: Conceptual Explainer & Visual Metaphor (`explainer`)

Use for "How X Works", mechanism breakdowns, historical/scientific explainers, and Vox / Kurzgesagt / NYT Visual Investigation style essays (`1920x1080`, 35–90s).

## 1. Visual Identity & Anti-Slop Laws (Read First!)

1. **WARM EDITORIAL PAPER PALETTE (Never Default to Dark Blue/Purple!)**:
   - **Example — avoid:** `#090d16` dark-blue cyber void, `pattern:grid`, neon cyan/purple glows, fake browser chrome, or 3 plain text cards in a row.
   - **LOCKED PALETTE**:
     ```json
     "fonts": ["Playfair Display", "Inter"],
     "variables": {
       "bg": "#F5EFE6", "surface": "#FFFDF9", "surfaceAlt": "#EAE0D0",
       "text": "#1C1917", "muted": "#6B635B", "accent": "#D94E28",
       "accent2": "#1E56A0", "accent3": "#15803D", "border": "#D8CEBE"
     }
     ```
2. **BESPOKE VISUAL CENTERPIECE IN EVERY SCENE (`≥50%` of Stage)**:
   - Every scene in an explainer Example: center on a **rich visual representation of the concept**:
     - **Scene Type A (Mechanism & Architecture)**: Use a native **`<diagram>` / `<flow>`** node (`get_node diagram`) for box-and-arrow system flows with word-synced `steps`, or a multi-layered inline `svg` schematic (12–20 vector primitives: cross-sections, reservoirs, lenses, signal arrows, heat gradients) where active components ignite on `@word:` triggers and `callout` leader lines point to key parts. Use native declarative SVG SMIL (`<animate*>`) for continuous motion/curves (`examples/svg-smil-showcase.json`), paint-only attrs (`step`/`draw`/`visibleIds`/`highlightIds` from `onFrame`) for speech-synced diagram builds (`examples/svg-animations-demo.json`), or split into `triggerBy` layers (`examples/diagram-showcase.json`).
     - **Scene Type B (Before vs. After Transformation)**: An animated `compare` split slider (`attrs.position` tweened from `0.18 → 0.82` on `vo@word:<pivot>`) comparing two rich `svg` or `img` visual plates.
     - **Scene Type C (Real-World / Archival Context)**: If explaining a real physical invention, place, or historical phenomenon and web tools are available, fetch a real Wikimedia/Wikipedia photograph into `.j2v/assets/` (or use image generation tools only if available and only for abstract/conceptual metaphors).

## 2. Complete Explainer Scene Blueprint (40/60 Split + Multi-Layer `svg` Schematic + `callout`)

```json
{
  "tag": "div",
  "id": "explainer-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "68px 108px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "style": {
        "width": "100%", "display": "flex", "flexDirection": "row",
        "justifyContent": "spaceBetween", "alignItems": "flex-end",
        "borderBottom": "3px solid #D8CEBE", "paddingBottom": "18px"
      },
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "8px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 800, "letterSpacing": "2px", "color": "#D94E28"}, "content": "CHAPTER 01 · PHYSICAL MECHANISM"},
            {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "60px", "fontWeight": 800, "lineHeight": 1.02, "color": "#1C1917"}, "content": "How Pumped Hydro Stores Grid Energy"}
          ]
        },
        {"tag": "p", "style": {"fontSize": "18px", "fontWeight": 700, "color": "#6B635B", "whiteSpace": "nowrap"}, "content": "GRAVITATIONAL POTENTIAL → KINETIC DISPATCH"}
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "height": "580px", "display": "flex", "flexDirection": "row", "gap": "36px"},
      "children": [
        {
          "tag": "div",
          "id": "svg-schematic-stage",
          "style": {
            "flex": "1.45 1 0%", "height": "100%", "backgroundColor": "#FFFDF9",
            "borderRadius": "20px", "padding": "24px", "boxSizing": "border-box",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#D8CEBE",
            "position": "relative"
          },
          "children": [
            {
              "tag": "svg",
              "id": "hydro-base-svg",
              "style": {"width": "100%", "height": "100%", "objectFit": "contain"},
              "content": "<svg viewBox='0 0 920 520' xmlns='http://www.w3.org/2000/svg'><defs><linearGradient id='waterBlue' x1='0' y1='0' x2='0' y2='1'><stop offset='0%' stop-color='#38BDF8'/><stop offset='100%' stop-color='#1E56A0'/></linearGradient><linearGradient id='earthSlope' x1='0' y1='0' x2='1' y2='1'><stop offset='0%' stop-color='#EAE0D0'/><stop offset='100%' stop-color='#D6C7B2'/></linearGradient></defs><rect width='920' height='520' rx='14' fill='#FFFDF9'/><path d='M 40 480 L 40 120 L 380 120 L 580 380 L 880 380 L 880 480 Z' fill='url(#earthSlope)' stroke='#B8A992' stroke-width='4'/><rect x='80' y='80' width='260' height='90' rx='12' fill='url(#waterBlue)' stroke='#1E56A0' stroke-width='4'/><text x='210' y='132' text-anchor='middle' fill='#FFFFFF' font-family='Inter' font-size='20' font-weight='800'>UPPER RESERVOIR</text><path d='M 330 155 L 555 395' fill='none' stroke='#D94E28' stroke-width='16' stroke-linecap='round'/><path d='M 330 155 L 555 395' fill='none' stroke='#FDE68A' stroke-width='6' stroke-dasharray='14 10'/><circle cx='565' cy='400' r='44' fill='#D94E28' stroke='#FFFFFF' stroke-width='5'/><text x='565' y='407' text-anchor='middle' fill='#FFFFFF' font-family='Inter' font-size='18' font-weight='800'>TURBINE</text><rect x='630' y='360' width='220' height='95' rx='12' fill='url(#waterBlue)' stroke='#1E56A0' stroke-width='4'/><text x='740' y='415' text-anchor='middle' fill='#FFFFFF' font-family='Inter' font-size='20' font-weight='800'>LOWER BASIN</text><text x='485' y='245' fill='#D94E28' font-family='Inter' font-size='20' font-weight='800'>PENSTOCK TUNNEL (↓ 420m DROP)</text></svg>"
            }
          ]
        },
        {
          "tag": "div",
          "style": {"flex": "1 1 0%", "height": "100%", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "20px"},
          "children": [
            {
              "tag": "div",
              "id": "explain-step-1",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "style": {"backgroundColor": "#FFFDF9", "borderRadius": "16px", "padding": "28px 32px", "borderLeft": "6px solid #1E56A0", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#D8CEBE", "display": "flex", "flexDirection": "column", "gap": "8px"},
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#1E56A0"}, "content": "01 · SURPLUS SOLAR PUMPING"},
                {"tag": "p", "style": {"fontSize": "22px", "lineHeight": 1.4, "color": "#1C1917", "fontWeight": 600}, "content": "Midday solar surplus pumps water 420 meters uphill into the upper alpine basin."}
              ]
            },
            {
              "tag": "div",
              "id": "explain-step-2",
              "triggerBy": "voice1@word:turbine",
              "duration": "until:voice1@end + 0.5s",
              "animationIn": {"preset": "popIn", "duration": "0.6s"},
              "style": {"backgroundColor": "#FFFDF9", "borderRadius": "16px", "padding": "28px 32px", "borderLeft": "6px solid #D94E28", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#D8CEBE", "display": "flex", "flexDirection": "column", "gap": "8px"},
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#D94E28"}, "content": "02 · PEAK GRAVITY DISPATCH"},
                {"tag": "p", "style": {"fontSize": "22px", "lineHeight": 1.4, "color": "#1C1917", "fontWeight": 600}, "content": "At sunset, gravity drives water down the penstock to spin the reversible turbine."}
              ]
            }
          ]
        }
      ]
    },
    {
      "tag": "grid",
      "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "24px", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "style": {"backgroundColor": "#EAE0D0", "borderRadius": "14px", "padding": "20px 28px", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
          "children": [
            {"tag": "span", "style": {"fontSize": "18px", "fontWeight": 700, "color": "#6B635B"}, "content": "ROUND-TRIP EFFICIENCY"},
            {"tag": "counter", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "34px", "fontWeight": 900, "color": "#D94E28", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 82, "rollDuration": "1.2s", "suffix": "%"}}
          ]
        }
      ]
    }
  ]
}
```

## 3. Captions Policy & Mounting Rule (OFF by Default on 16:9)

- **Policy**: captions are **OFF on 16:9 explainers** — diagrams, schematics, and `compare` wipes carry clarity (`agent/story-and-pacing` §2). Enable the standard `<captions>` recipe below only for quote-heavy scenes (historical testimony, sourced claims) where verbatim retention matters.
- **Mounting rule**: `explain-step-1` above stays mounted at `0s` fully opaque as the always-legible base; `explain-step-2` mounts on its spoken keyword (`triggerBy: "voice1@word:turbine"` + `animationIn: popIn`) — never pre-mount readable cards at `0s` in a faded state (see `agent/motion-recipes` §1).
- **Standard recipe** (when enabled; keep `16px–24px` clear of the bottom metric rail):

```json
{
  "tag": "captions",
  "triggerBy": "voice1@start",
  "duration": "until:voice1@end",
  "attrs": {"audioId": "voice1", "wordHighlight": true, "highlightColor": "#D94E28", "maxLines": 2},
  "style": {"width": "100%", "height": "110px"}
}
```
