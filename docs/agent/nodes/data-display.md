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
  "attrs": {"from": 0, "to": 13.2, "rollDuration": "1.3s", "decimals": 1, "suffix": "×", "easing": "easeOutCubic"}
}
```

```json
{"tag": "kpi", "attrs": {"label": "P99 READ LATENCY", "value": "0.48ms", "trend": "-62% vs baseline", "trendDirection": "down"}}
{"tag": "progress", "duration": "until:voice@end + 0.5s", "attrs": {"mode": "linear", "from": 0, "to": 100, "fillDuration": "1.6s", "showValue": true}, "style": {"width": "100%", "height": "20px"}}
{"tag": "ticker", "attrs": {"items": ["0.48ms p99", "159 FPS raster", "48kHz audio bus"], "speed": 110, "direction": "left", "separator": "  ///  "}}
```

## Critical Layout & Timing Rules

1. **Component animation attrs vs. Node `duration` (Never Let Counters Vanish!)**:
   - On `counter` and `progress`, **node-level `"duration"`** controls how long the element stays mounted on screen (always set `"duration": "until:voice@end + 0.5s"`).
   - **`attrs.rollDuration`** (on `counter`, e.g. `"attrs": {"from": 0, "to": 159, "rollDuration": "1.2s"}`) controls the count-up animation, after which the final number holds steady.
   - **`attrs.fillDuration`** (on `progress`, e.g. `"attrs": {"from": 0, "to": 100, "fillDuration": "1.2s"}`) controls the fill animation.
   - **`attrs.drawDuration`** (on `chart`/`kpi`) controls chart draw/stagger timing. On every component these are animation-only; the node stays mounted for its node-level `duration`.
2. **NEVER LEAVE DOCK CARDS HALF-BLANK WAITING FOR A COUNTER**:
   - Give the card wrapper and its inner `counter` the **same** `"triggerBy": "voice@word:<metric>"` + `"animationIn": {"preset": "popIn"}`, so the card mounts already containing its rolling number.
   - Do **NOT** pre-mount the card at `0s` in a faded state and brighten it later — that is the faded-spoiler anti-pattern and `j2v validate` warns on it. Equally, never put a late `triggerBy` on the inner `counter` alone (the card shows an empty hole until that word).
3. **EXPLICIT CHART COLORS (`textColor`, `valueColor`, `gridColor`)**:
   - Always pass `"textColor"`, `"valueColor"`, and `"gridColor"` in `chart` `attrs` to match your scene's light or dark surface palette.
4. **TABULAR FIGURES**: Always include `"fontVariantNumeric": "tabular-nums"` on `counter` and KPI values.
