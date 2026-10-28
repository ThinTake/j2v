# Tables

```json
{
  "tag": "table",
  "triggerBy": "voice@start + 0.15s",
  "duration": "until:voice@end",
  "style": {
    "width": "100%",
    "tableLayout": "fixed",
    "borderCollapse": "collapse",
    "backgroundColor": "#131c2e",
    "borderRadius": "20px",
    "overflow": "hidden",
    "fontSize": "24px"
  },
  "children": [
    {
      "tag": "thead",
      "children": [
        {
          "tag": "tr",
          "style": {"backgroundColor": "#1b263b"},
          "children": [
            {"tag": "th", "style": {"padding": "22px 28px", "color": "#94a3b8", "fontSize": "18px", "letterSpacing": "1.5px"}, "content": "ENGINE"},
            {"tag": "th", "style": {"padding": "22px 28px", "color": "#94a3b8", "fontSize": "18px", "letterSpacing": "1.5px"}, "content": "RAM FOOTPRINT"},
            {"tag": "th", "style": {"padding": "22px 28px", "color": "#94a3b8", "fontSize": "18px", "letterSpacing": "1.5px"}, "content": "1080P THROUGHPUT"}
          ]
        }
      ]
    },
    {
      "tag": "tbody",
      "children": [
        {
          "tag": "tr",
          "style": {"backgroundColor": "rgba(56, 189, 248, 0.10)"},
          "children": [
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 800, "color": "#38bdf8"}, "content": "J2V (Native Rust)"},
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 700, "color": "#22c55e", "fontVariantNumeric": "tabular-nums"}, "content": "68 MB"},
            {"tag": "td", "style": {"padding": "24px 28px", "fontWeight": 800, "color": "#f8fafc", "fontVariantNumeric": "tabular-nums"}, "content": "159 FPS (5.3× RT)"}
          ]
        },
        {
          "tag": "tr",
          "children": [
            {"tag": "td", "style": {"padding": "22px 28px", "color": "#cbd5e1"}, "content": "Headless Chromium"},
            {"tag": "td", "style": {"padding": "22px 28px", "color": "#ef4444", "fontVariantNumeric": "tabular-nums"}, "content": "1,860 MB"},
            {"tag": "td", "style": {"padding": "22px 28px", "color": "#94a3b8", "fontVariantNumeric": "tabular-nums"}, "content": "8 FPS (0.26× RT)"}
          ]
        }
      ]
    }
  ]
}
```

## Critical Layout Rules for Tables

1. **NEVER STRAND A SHORT TABLE IN AN EMPTY FRAME**: A 4-row table is only ~260px tall. Placed alone on a 1080p screen, it leaves a 500px dead-space desert at the bottom! Always place a `<table/>` inside **Blueprint 2 (The 3-Tier Command Center)**: Tier 1 Header + Tier 2 Table + Tier 3 Bottom 3-Card KPI Summary Dock (`68 MB RAM`, `<25ms Cold Start`, `159 FPS Speed`).
2. **CELL PADDING & FONT FLOOR**: Use `"fontSize": "22px"` to `"26px"` on data cells (`td`), `"18px"` uppercase on headers (`th`), and generous cell padding (`"22px 28px"`). Never render 14px table text.
3. **HIGHLIGHT THE WINNER ROW**: Give the winning/focal `<tr>` a subtle tinted surface (`rgba(56, 189, 248, 0.10)`) and bold text so the viewer's eye lands on the takeaway immediately.
