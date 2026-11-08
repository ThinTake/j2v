# Interactive & Cues (`camera`, `cursor`, `callout`, `compare`)

```json
{"tag": "camera", "attrs": {"zoom": 1.08, "panX": "-20px"}, "children": [{"tag": "div", "id": "app-stage"}]}
{
  "tag": "cursor",
  "attrs": {
    "size": 36,
    "waypoints": [
      {"time": "0.2s", "x": 320, "y": 640},
      {"time": "1.2s", "target": {"id": "deploy-btn"}, "hold": "0.6s"},
      {"time": "1.8s", "action": "click"}
    ]
  }
}
{
  "tag": "callout",
  "style": {"position": "absolute", "left": "0px", "top": "0px", "width": "100%", "height": "100%"},
  "attrs": {"text": "0.48ms p99 inflection", "x": 620, "y": 540, "labelX": 680, "labelY": 420, "color": "#990F3D", "fontSize": 20}
}
{
  "tag": "compare",
  "style": {"width": "100%", "height": "540px", "borderRadius": "16px", "overflow": "hidden"},
  "attrs": {"position": 0.2, "direction": "horizontal", "beforeLabel": "LEGACY WORKFLOW", "afterLabel": "NATIVE PIPELINE", "dividerColor": "#FF4F00", "dividerWidth": 4},
  "animations": [
    {
      "triggerBy": "voice@word:pipeline",
      "duration": "1.2s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {"attrs.position": {"from": 0.2, "to": 0.82}}
    }
  ],
  "children": [
    {"tag": "div", "style": {"width": "100%", "height": "100%", "backgroundColor": "#1C1C20", "boxSizing": "border-box"}},
    {"tag": "div", "style": {"width": "100%", "height": "100%", "backgroundColor": "#14261D", "boxSizing": "border-box"}}
  ]
}
```

## Critical Rules & Engine Gotchas

1. **`callout` GLOBAL COORDINATES & HEADER COLLISION RULE**:
   - `callout` `x`, `y`, `labelX`, and `labelY` are in **global scene pixels (`1920×1080`)**, NOT relative to a child card!
   - When `labelX` and `labelY` are omitted, the label bubble is placed at `(x, y - 110)`. If `y < 340`, `y - 110` lands at `y < 230` — right on top of the scene's Tier-1 headline!
   - **Rule**: Keep `callout` target `y >= 420` AND always pass explicit `labelX` and `labelY` inside verified open space of the chart/map/photo (then verify with `j2v frame` that the bubble does not touch any title or card border!). For SVG schematics, prefer native SVG text elements inside the `svg` itself for zero collision risk.
2. **`compare` FULL-BLEED CHILDREN + SEAM RULE**:
   - `compare` takes **exactly 2 children** (`[before, after]`). Both children must set `"width": "100%", "height": "100%", "boxSizing": "border-box"` with a solid `backgroundColor` (or full-bleed `img` / `svg`).
   - **Never mirror identical text on both sides.** The seam slices whatever crosses it — mirrored headlines/rows read as bisected glyphs at rest (`8 FP|FPS`). Put shared headlines **outside** the `compare` node and wipe only the contrasting bodies; seed settled wipes near an edge so rest frames show one clean side. The engine holds an 8px `gutter` channel each side of the divider (override via `attrs.gutter`, `0` = hard edge) — it prevents mid-glyph slicing, it does not rescue mirrored layouts.
3. **ROOT-LEVEL `cursor` & TARGET IDs**:
   - Always place `cursor` at the root of `scene.nodes[]`. Prefer `target: {"id": "button-id"}` with `"hold": "0.6s"` before `"action": "click"`.
4. **PURPOSEFUL `camera` TRAVEL**:
   - Use `camera` for slow Ken Burns push-ins on `img` photos (`zoom: 1.0 → 1.08`) or word-synced focus shifts between stage regions.
