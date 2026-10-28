# Data Display (Charts, Counters, KPIs, Progress, Tickers)

```json
{
  "tag": "chart",
  "triggerBy": "voice@start + 0.15s",
  "duration": "until:voice@end + 0.5s",
  "style": {"width": "100%", "height": "520px", "fontSize": "20px"},
  "attrs": {
    "type": "bar",
    "showValues": true,
    "showLabels": true,
    "showGrid": true,
    "radius": 10,
    "gap": 36,
    "data": [
      {"label": "J2V (Native Rust)", "value": 159, "color": "#38bdf8"},
      {"label": "FFmpeg Filtergraph", "value": 42, "color": "#475569"},
      {"label": "Remotion (Node)", "value": 14, "color": "#334155"},
      {"label": "Headless Chrome", "value": 8, "color": "#1e293b"}
    ]
  }
}
```

```json
{
  "tag": "counter",
  "triggerBy": "voice@word:faster",
  "duration": "until:voice@end + 0.5s",
  "style": {"fontSize": "96px", "fontWeight": 900, "color": "#38bdf8", "fontVariantNumeric": "tabular-nums"},
  "attrs": {"from": 0, "to": 13.2, "duration": "1.3s", "decimals": 1, "suffix": "×", "easing": "easeOutCubic"}
}
```

```json
{"tag": "kpi", "attrs": {"label": "P99 READ LATENCY", "value": "0.48ms", "trend": "-62% vs baseline", "trendDirection": "down"}}
{"tag": "progress", "duration": "until:voice@end + 0.5s", "attrs": {"mode": "linear", "from": 0, "to": 100, "duration": "2.0s", "showValue": true}, "style": {"width": "100%", "height": "24px"}}
{"tag": "ticker", "attrs": {"items": ["0.48ms p99", "159 FPS raster", "48kHz audio bus"], "speed": 120, "direction": "left", "separator": "·"}}
```

## Critical Layout & Timing Rules

1. **`attrs.duration` vs. Node `duration` (Never Let Counters Vanish!)**:
   - On `<counter>` and `<progress>`, **node-level `"duration"`** controls how long the element stays mounted on screen (always set `"duration": "until:voice@end + 0.5s"` or omit it so it holds until scene end).
   - **`attrs.duration`** (inside `"attrs": {"from": 0, "to": 159, "duration": "1.2s"}`) controls the 1.2s count-up/fill animation, after which the final number holds steady! Putting `"duration": "1.2s"` at the node level unmounts and erases the counter after 1.2s!
2. **MOUNT CHARTS WITH THE TITLE**: Trigger `<chart>` at `voice@start + 0.15s` alongside the section header — never delay a chart to a mid-sentence word. Use `@word:` to trigger the accompanying KPI callout card or counter!
3. **SERIES COLOR HIERARCHY**: Highlight the winning/focal bar or series in `${accent}` (`#38bdf8`) and keep baseline/competitor bars in muted slate (`#475569` / `#334155`) so the visual takeaway is instantaneous.
4. **TABULAR FIGURES**: Always include `"fontVariantNumeric": "tabular-nums"` on `<counter>` and KPI values so numbers never jitter horizontally while counting. No spring overshoot on counters!
