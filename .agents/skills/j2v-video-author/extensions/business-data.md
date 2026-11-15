# Extension: Business KPI Dashboard, Financial Press & Data Viz (`business-data`)

Use for executive metric updates, Q3/Q4 pipeline reviews, financial reports, market analyses, and benchmark tables (`1920x1080`, 30–90s).

## 1. Financial Times / Economist Editorial Identity (No Cyberpunk Grids!)

1. **EDITORIAL SALMON OR CRISPY ECONOMIST WHITE**:
   - **Example — avoid:** Dark blue `#090d16` backgrounds, glowing cyan/purple SaaS cards, and `pattern:grid`!
   - **LOCKED DEFAULT PALETTE (Financial Times Warm Salmon & Claret)**:
     ```json
     "fonts": ["Playfair Display", "Inter"],
     "variables": {
       "bg": "#FFF1E5", "surface": "#FFFFFF", "surfaceAlt": "#F2DFCE",
       "text": "#111827", "muted": "#57534E", "accent": "#990F3D",
       "accent2": "#0F766E", "border": "#E0C9B6"
     }
     ```
   - **ALTERNATIVE PALETTE (Economist Crisp Light & Red)**:
     `bg: "#F8FAFC"`, `surface: "#FFFFFF"`, `surfaceAlt: "#E2E8F0"`, `text: "#0C0C0C"`, `muted: "#475569"`, `accent: "#E3120B"`, `accent2: "#006BA2"`, `border: "#CBD5E1"`.
2. **VERDICT-FIRST HEADLINES + VISUAL CHARTS (`chart` + `callout`)**:
   - Every scene must center on a data visualization (`chart` (`bar`, `line`, `area`, `donut`) or a structured `table` with inline `progress` bars) paired with `callout` annotations pointing to the outlier/inflection point and a Tier-3 bottom 3-metric dock.

## 2. Complete FT / Economist Data Stage Blueprint (`chart` + Side Callout + 3-Metric Dock)

```json
{
  "tag": "div",
  "id": "ft-data-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "64px 108px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "style": {
        "width": "100%", "borderTop": "6px solid #990F3D", "paddingTop": "18px",
        "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "flex-end"
      },
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "8px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "2px", "color": "#990F3D"}, "content": "CAPITAL MARKETS · INFRASTRUCTURE SPEND"},
            {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "56px", "fontWeight": 800, "lineHeight": 1.04, "color": "#111827"}, "content": "Cloud Inference Margins Double on Native Compute"}
          ]
        },
        {"tag": "p", "style": {"fontSize": "17px", "fontWeight": 700, "color": "#57534E", "whiteSpace": "nowrap"}, "content": "SOURCE: Q4 BENCHMARK AUDIT (2026)"}
      ]
    },
    {
      "tag": "div",
      "style": {"width": "100%", "height": "520px", "display": "flex", "flexDirection": "row", "gap": "36px"},
      "children": [
        {
          "tag": "div",
          "style": {
            "flex": "1.6 1 0%", "height": "100%", "backgroundColor": "#FFFFFF",
            "borderRadius": "6px", "padding": "32px", "boxSizing": "border-box",
            "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#E0C9B6",
            "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
          },
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 800, "letterSpacing": "1.2px", "color": "#57534E"}, "content": "GROSS OPERATING MARGIN BY ENGINE ARCHITECTURE (%)"},
            {
              "tag": "chart",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "style": {"width": "100%", "height": "400px", "fontSize": "20px"},
              "attrs": {
                "type": "bar", "showValues": true, "showLabels": true, "showGrid": true,
                "textColor": "#57534E", "valueColor": "#111827", "gridColor": "rgba(17, 24, 39, 0.12)",
                "radius": 4, "gap": 42,
                "data": [
                  {"label": "Native Rust + Skia", "value": 78, "color": "#990F3D"},
                  {"label": "Dedicated GPU Pool", "value": 54, "color": "#0F766E"},
                  {"label": "Node + Chromium", "value": 31, "color": "#A8A29E"},
                  {"label": "Legacy VM Cluster", "value": 19, "color": "#D6D3D1"}
                ]
              }
            }
          ]
        },
        {
          "tag": "div",
          "id": "verdict-side-card",
          "start": "0s",
          "duration": "until:voice1@end + 0.5s",
          "style": {
            "flex": "1 1 0%", "height": "100%", "backgroundColor": "#FFFFFF",
            "borderRadius": "6px", "padding": "36px", "boxSizing": "border-box",
            "borderTop": "6px solid #0F766E", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#E0C9B6",
            "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
          },
          "animations": [
            {
              "triggerBy": "voice1@word:double",
              "duration": "0.6s",
              "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
              "properties": {
                "opacity": {"from": 0.32, "to": 1.0},
                "transform": {"from": "scale(0.96) translateY(14px)", "to": "scale(1.01) translateY(0px)"}
              }
            }
          ],
          "children": [
            {
              "tag": "div",
              "style": {"display": "flex", "flexDirection": "column", "gap": "12px"},
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#0F766E"}, "content": "KEY ANALYST TAKEAWAY"},
                {"tag": "counter", "triggerBy": "voice1@word:double", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "72px", "fontWeight": 900, "color": "#990F3D", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 2.5, "rollDuration": "1.3s", "decimals": 1, "suffix": "×"}},
                {"tag": "p", "style": {"fontSize": "23px", "lineHeight": 1.45, "color": "#111827", "fontWeight": 600}, "content": "Eliminating headless browser overhead expands gross margin from 31% to 78%."}
              ]
            },
            {
              "tag": "div",
              "style": {"paddingTop": "20px", "borderTop": "1px solid #E0C9B6", "display": "flex", "flexDirection": "column", "gap": "8px"},
              "children": [
                {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "color": "#57534E"}, "content": "COST PER 1,000 RENDERED MINS"},
                {"tag": "p", "style": {"fontSize": "32px", "fontWeight": 800, "color": "#0F766E", "fontVariantNumeric": "tabular-nums"}, "content": "$0.42  (↓ 84% YoY)"}
              ]
            }
          ]
        }
      ]
    },
    {
      "tag": "grid",
      "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "28px", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "style": {"backgroundColor": "#F2DFCE", "borderRadius": "6px", "padding": "22px 28px", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
          "children": [
            {"tag": "span", "style": {"fontSize": "17px", "fontWeight": 700, "color": "#57534E"}, "content": "UNIT MARGIN EXPANSION"},
            {"tag": "counter", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "32px", "fontWeight": 900, "color": "#990F3D", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 4700, "rollDuration": "1.2s", "prefix": "+", "suffix": " bps"}}
          ]
        }
      ]
    }
  ]
}
```

## 3. Business & Data Rules Checklist

1. **MOUNT EACH DOCK METRIC ON ITS OWN BEAT**: In the Tier-3 bottom 3-metric dock, mount each card (and its inner `'counter'`) **together** on the spoken word — card wrapper + counter share the same `"triggerBy": "voice@word:<metric>"` + `animationIn` (`popIn` / `fadeInUp`). Never pre-mount the three dock cards at `0s` in a faded state (the viewer reads all three metrics before you introduce them) and never put a late `triggerBy` on the inner `'counter'` alone (that leaves the card half-empty).
2. **EXPLICIT CHART TEXT COLORS**: On light surfaces (`#FFFFFF`), always set `"textColor": "#57534E", "valueColor": "#111827", "gridColor": "rgba(17, 24, 39, 0.12)"` inside `'chart'` `attrs`.
3. **SAFE `callout` COORDINATES**: When adding a `'callout'` on a chart (`x, y` in global `1920x1080` coordinates), always keep `y >= 420` and pass explicit `labelX` and `labelY` so the bubble never collides with the Tier-1 headline.
