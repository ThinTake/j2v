# Tables

```json
{
  "tag": "table",
  "triggerBy": "voice@start + 0.15s",
  "duration": "until:voice@end + 0.5s",
  "style": {
    "width": "100%",
    "tableLayout": "fixed",
    "borderCollapse": "collapse",
    "backgroundColor": "${surface}",
    "borderRadius": "12px",
    "overflow": "hidden",
    "fontSize": "24px"
  },
  "children": [
    {
      "tag": "thead",
      "children": [
        {
          "tag": "tr",
          "style": {"backgroundColor": "${surfaceAlt}"},
          "children": [
            {"tag": "th", "style": {"padding": "22px 28px", "color": "${muted}", "fontSize": "17px", "letterSpacing": "1.5px"}, "content": "STORAGE TECHNOLOGY"},
            {"tag": "th", "style": {"padding": "22px 28px", "color": "${muted}", "fontSize": "17px", "letterSpacing": "1.5px"}, "content": "ROUND-TRIP EFFICIENCY"},
            {"tag": "th", "style": {"padding": "22px 28px", "color": "${muted}", "fontSize": "17px", "letterSpacing": "1.5px"}, "content": "LEVELIZED COST"}
          ]
        }
      ]
    },
    {
      "tag": "tbody",
      "children": [
        {
          "tag": "tr",
          "id": "row-winner",
          "style": {"backgroundColor": "${surface}"},
          "animations": [
            {
              "triggerBy": "voice@word:pumped",
              "duration": "0.5s",
              "properties": {
                "backgroundColor": {"from": "#FFFFFF", "to": "#FEF3C7"},
                "transform": {"from": "scale(1.0)", "to": "scale(1.01)"}
              }
            }
          ],
          "children": [
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 800, "color": "${accent}"}, "content": "Pumped Hydro Storage"},
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 700, "color": "#16a34a", "fontVariantNumeric": "tabular-nums"}, "content": "82%"},
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 800, "color": "${text}", "fontVariantNumeric": "tabular-nums"}, "content": "$48 / MWh"}
          ]
        },
        {
          "tag": "tr",
          "children": [
            {"tag": "td", "style": {"padding": "22px 28px", "color": "${text}"}, "content": "Compressed Air Cavern"},
            {"tag": "td", "style": {"padding": "22px 28px", "color": "${muted}", "fontVariantNumeric": "tabular-nums"}, "content": "64%"},
            {"tag": "td", "style": {"padding": "22px 28px", "color": "${muted}", "fontVariantNumeric": "tabular-nums"}, "content": "$86 / MWh"}
          ]
        }
      ]
    }
  ]
}
```

## Critical Layout Rules for Tables

1. **NEVER STRAND A SHORT TABLE IN AN EMPTY FRAME**: A 4-row table is only ~260px tall. Always place a `<table/>` inside **Blueprint 3 (The 3-Tier Command Center)**: Tier 1 Header + Tier 2 Table + Tier 3 Bottom 3-Card KPI Summary Dock.
2. **CELL PADDING & FONT FLOOR**: Use `"fontSize": "22px"` to `"26px"` on data cells (`td`), `"17px"` uppercase on headers (`th`), and generous cell padding (`"22px 28px"`).
3. **ANIMATE THE WINNER ROW ON `@word:`**: Highlight the focal `tr` row via `animations[]` when the narrator speaks its name so the viewer's eye lands on the takeaway immediately.
