# Data Display (Charts, Counters, KPIs, Progress, Tickers)

```json
{
  "tag": "chart",
  "triggerBy": "voice@start + 0.15s",
  "duration": "until:voice@end + 0.5s",
  "style": {"width": "100%", "height": "440px", "fontSize": "20px"},
  "attrs": {
    "type": "bar",
    "showValues": true,
    "showLabels": true,
    "showGrid": true,
    "textColor": "#57534E",
    "valueColor": "#111827",
    "gridColor": "rgba(17, 24, 39, 0.12)",
    "radius": 6,
    "gap": 38,
    "data": [
      {"label": "Native Rust + Skia", "value": 78, "color": "#990F3D"},
      {"label": "Dedicated GPU Pool", "value": 54, "color": "#0F766E"},
      {"label": "Node + Chromium", "value": 31, "color": "#A8A29E"},
      {"label": "Legacy VM Cluster", "value": 19, "color": "#D6D3D1"}
    ]
  }
}
```

```json
{
  "tag": "counter",
  "triggerBy": "voice@start + 0.2s",
  "duration": "until:voice@end + 0.5s",
  "style": {"fontSize": "84px", "fontWeight": 900, "color": "${accent}", "fontVariantNumeric": "tabular-nums"},
  "attrs": {"from": 0, "to": 13.2, "duration": "1.3s", "decimals": 1, "suffix": "×", "easing": "easeOutCubic"}
}
```

```json
{"tag": "kpi", "attrs": {"label": "P99 READ LATENCY", "value": "0.48ms", "trend": "-62% vs baseline", "trendDirection": "down"}}
{"tag": "progress", "duration": "until:voice@end + 0.5s", "attrs": {"mode": "linear", "from": 0, "to": 100, "duration": "1.6s", "showValue": true}, "style": {"width": "100%", "height": "20px"}}
{"tag": "ticker", "attrs": {"items": ["0.48ms p99", "159 FPS raster", "48kHz audio bus"], "speed": 110, "direction": "left", "separator": "  ///  "}}
```

## Critical Layout & Timing Rules

1. **`attrs.duration` vs. Node `duration` (Never Let Counters Vanish!)**:
   - On `<counter>` and `<progress>`, **node-level `"duration"`** controls how long the element stays mounted on screen (always set `"duration": "until:voice@end + 0.5s"`).
   - **`attrs.duration`** (inside `"attrs": {"from": 0, "to": 159, "duration": "1.2s"}`) controls the 1.2s count-up/fill animation, after which the final number holds steady!
2. **NEVER LEAVE DOCK CARDS HALF-BLANK WAITING FOR A COUNTER**:
   - If a KPI card or bottom dock card mounts at `0s`, **do NOT set `triggerBy: "voice@word:late_word"` on the inner `<counter>` alone** (that leaves the card showing a label next to an empty blank space for 6 seconds!).
   - Either mount both the card and its `<counter>` at `0s` and use `animations[]` (`opacity: 0.35 → 1.0, transform: "scale(0.95) → scale(1.02)"`) on the card wrapper at `voice@word:late_word`, OR trigger both the card and its counter together!
3. **EXPLICIT CHART COLORS (`textColor`, `valueColor`, `gridColor`)**:
   - Always pass `"textColor"`, `"valueColor"`, and `"gridColor"` in `<chart>` `attrs` to match your scene's light or dark surface palette.
4. **TABULAR FIGURES**: Always include `"fontVariantNumeric": "tabular-nums"` on `<counter>` and KPI values.
