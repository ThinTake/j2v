# Extension: Roundup, Countdown & Editorial Magazine Digest (`recap-digest`)

Use for "Top 5" countdowns, week-in-review digests, changelog roundups, and multi-item briefings (`1920x1080` or `1080x1080`, 40–120s).

## 1. Swiss Editorial Magazine Identity (Zero Dark-Blue Grid!)

1. **LOCKED PALETTE (Swiss Warm Stone & Crisp Ink Borders)**:
   - **Example — avoid:** Dark-blue `#090d16` + `pattern:grid` or random rainbow background swaps.
   - **LOCKED PALETTE**:
     ```json
     "fonts": ["Playfair Display", "Inter", "JetBrains Mono"],
     "variables": {
       "bg": "#F2EFE9", "surface": "#FFFFFF", "surfaceAlt": "#E5E0D5",
       "text": "#111111", "muted": "#55524D", "accent": "#E11D48",
       "accent2": "#0D9488", "border": "#111111"
     }
     ```
   - **Crisp Magazine Geometry**: Use `2px solid #111111` ink borders and hard editorial offset shadows (`"boxShadow": "8px 8px 0px #111111"`) with giant `108px` index numerals (`01`, `02`, `03`).
2. **MANDATORY RIGHT-HAND VISUAL PROOF FRAME**:
   - Every item scene in the roundup must dedicate its right-hand 55% frame to an **attentive visual**: a real verified `img` photograph (for real-world stories — never AI-generated), a bespoke multi-element `svg` diagram, or a `chart`!

## 2. Locked Magazine Item Stage Blueprint (Segmented Rail + Giant Numeral + Visual Frame)

```json
{
  "tag": "div",
  "id": "magazine-recap-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "64px 104px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "id": "recap-top-rail",
      "style": {"width": "100%", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center", "gap": "32px"},
      "children": [
        {
          "tag": "div",
          "style": {"alignSelf": "center", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "10px 22px", "backgroundColor": "#111111", "borderRadius": "4px", "fontSize": "17px", "fontWeight": 800, "letterSpacing": "2px", "color": "#FFFFFF"},
          "content": "ISSUE 42 · STORY 02 OF 03"
        },
        {
          "tag": "progress",
          "duration": "until:voice1@end + 0.5s",
          "style": {"flex": "1 1 0%", "height": "16px"},
          "attrs": {"mode": "segmented", "segments": 3, "gap": 12, "from": 33, "to": 67, "fillDuration": "0.6s", "color": "#E11D48", "trackColor": "#D6D0C4", "showValue": false}
        }
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "height": "600px", "display": "flex", "flexDirection": "row", "gap": "36px"},
      "children": [
        {
          "tag": "div",
          "style": {
            "flex": "1 1 0%", "height": "100%", "backgroundColor": "#FFFFFF",
            "borderRadius": "8px", "padding": "40px", "boxSizing": "border-box",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#111111",
            "boxShadow": "8px 8px 0px #111111",
            "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
          },
          "children": [
            {
              "tag": "div",
              "style": {"display": "flex", "flexDirection": "column", "gap": "14px"},
              "children": [
                {"tag": "p", "style": {"fontFamily": "Playfair Display", "fontSize": "96px", "fontWeight": 900, "lineHeight": 0.9, "color": "#E11D48"}, "content": "02"},
                {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "52px", "fontWeight": 800, "lineHeight": 1.05, "color": "#111111"}, "content": "Grid-Scale Sodium Batteries Hit Commercial Parity"},
                {"tag": "p", "style": {"fontSize": "24px", "lineHeight": 1.45, "color": "#55524D"}, "content": "Abundant sodium-ion cells eliminate lithium bottlenecks for stationary storage."}
              ]
            },
            {
              "tag": "div",
              "style": {"paddingTop": "20px", "borderTop": "2px solid #111111", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
              "children": [
                {"tag": "span", "style": {"fontSize": "17px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#0D9488"}, "content": "CELL PACK COST"},
                {"tag": "counter", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "44px", "fontWeight": 900, "color": "#111111", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 110, "to": 42, "rollDuration": "1.2s", "prefix": "$", "suffix": "/kWh"}}
              ]
            }
          ]
        },
        {
          "tag": "div",
          "id": "right-visual-proof-frame",
          "style": {
            "flex": "1.25 1 0%", "height": "100%", "backgroundColor": "#FFFFFF",
            "borderRadius": "8px", "padding": "28px", "boxSizing": "border-box",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#111111",
            "boxShadow": "8px 8px 0px #111111",
            "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
          }
        }
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "backgroundColor": "#E5E0D5", "borderRadius": "6px", "padding": "18px 28px", "boxSizing": "border-box", "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#111111", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
      "children": [
        {"tag": "p", "style": {"fontSize": "18px", "fontWeight": 800, "color": "#111111"}, "content": "WHY IT MATTERS: Zero cobalt or lithium required for 6-hour grid shifting."},
        {"tag": "p", "style": {"fontSize": "17px", "fontWeight": 800, "color": "#E11D48", "whiteSpace": "nowrap"}, "content": "NEXT UP: #03 SUBSEA HVDC →"}
      ]
    }
  ]
}
```
