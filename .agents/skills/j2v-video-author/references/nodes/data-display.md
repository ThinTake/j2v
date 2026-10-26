# Data Display

```json
{"tag": "chart", "attrs": {"type": "bar", "showValues": true, "data": [{"label": "ApexKV", "value": 0.48}, {"label": "Redis", "value": 1.9}, {"label": "PG", "value": 8.4}]}, "style": {"width": "900px", "height": "420px"}}
{"tag": "counter", "attrs": {"from": 0, "to": 142500, "duration": "2.5s", "format": "standard", "suffix": " ops/s"}, "style": {"fontSize": "64px", "fontVariantNumeric": "tabular-nums"}}
{"tag": "kpi", "attrs": {"label": "P99 READ", "value": "0.48ms", "trend": "-62% vs baseline", "trendDirection": "down"}}
{"tag": "progress", "attrs": {"mode": "linear", "from": 0, "to": 100, "duration": "3s", "showValue": true}, "style": {"width": "800px", "height": "24px"}}
{"tag": "ticker", "attrs": {"items": ["0.48ms p99", "142k ops/s", "zero downtime"], "speed": 140, "direction": "left", "separator": "•"}}
```

`chart type`: `bar|line|area|donut|pie|kpi`. Bar: `showGrid/showLabels/showValues/radius/gap`. Line: `lineColor/lineWidth/showDots`. Donut: `innerRadius`. `counter format`: `standard|compact|currency|percentage|timer` + `decimals/prefix/suffix`.

CHART RULES: trigger chart with the title (`triggerBy: title@start + 0.2s`), never seconds later — no empty-title beats. For skewed ratios (0.5 vs 8.4), keep linear scale but add value labels + `counter`/`kpi` callout so the small bar still reads; annotate "lower is better". Chart + counter side-by-side in a `flex row` with `alignItems: flexEnd`.
