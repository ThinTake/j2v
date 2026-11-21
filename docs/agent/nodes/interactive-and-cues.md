# Interactive & Cues (`camera`, `cursor`, `callout`, `compare`)

```json
{"tag": "camera", "attrs": {"zoom": 1.08, "panX": "-20px"}, "children": [{"tag": "div", "id": "app-stage"}]}
{
  "tag": "cursor",
  "attrs": {
    "size": 36,
    "waypoints": [
      { "time": "0s", "target": "#deploy-btn", "anchor": "center" },
      { "time": "1.5s", "action": "click", "clickDuration": "0.4s" }
    ]
  }
}
{
  "tag": "callout",
  "attrs": {
    "target": "#inflection-card",
    "anchor": "top-right",
    "offset": [24, -16],
    "title": "Sub-Pixel Geometry",
    "text": "0.48ms p99 inflection point",
    "color": "#990F3D",
    "fontSize": 20
  }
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

1. **`callout` TARGETING & RESPONSIVE ANCHORING**:
   - Prefer element targeting: `"target": "#card_id"` (or `"target": "card_id"`), `"anchor": "top-right"` (or `"top-left"`, `"bottom"`, `"center"`), and `"offset": [dx, dy]`. The engine resolves the target node's computed layout rect from Taffy/Skia automatically, eliminating fragile manual pixel coordinates!
   - When using explicit coordinates, percentages (e.g. `"x": "75%"`, `"y": "40%"`) and scene pixels are both supported.
   - When `labelX` and `labelY` are omitted, the bubble is placed at `(x, y - 110)` (or flips below if `y < 170`). Verify with `j2v frame` that the bubble does not touch any title or card border!
2. **`compare` FULL-BLEED CHILDREN + SEAM RULE**:
   - `compare` takes **exactly 2 children** (`[before, after]`). Both children must set `"width": "100%", "height": "100%", "boxSizing": "border-box"` with a solid `backgroundColor` (or full-bleed `img` / `svg`).
   - **Never mirror identical text on both sides.** The seam slices whatever crosses it — mirrored headlines/rows read as bisected glyphs at rest (`8 FP|FPS`). Put shared headlines **outside** the `compare` node and wipe only the contrasting bodies; seed settled wipes near an edge so rest frames show one clean side. The engine holds an 8px `gutter` channel each side of the divider (override via `attrs.gutter`, `0` = hard edge) — it prevents mid-glyph slicing, it does not rescue mirrored layouts.
3. **`cursor` ELEMENT TARGETING & WAYPOINTS**:
   - Static cursors can bind directly to element IDs, but clicks must be waypoints: `attrs: { "waypoints": [{ "time": "0s", "target": "#button-id", "anchor": "center" }, { "time": "1.5s", "action": "click", "clickDuration": "0.4s" }] }`.
   - In dynamic waypoints, use `target: "#button-id"` or `target: { "id": "button-id", "anchor": "center" }` with `"hold": "0.6s"` before `"action": "click"`. Percentage coordinates (`"x": "60%"`) are also supported.
4. **PURPOSEFUL `camera` TRAVEL**:
   - Use `camera` for slow Ken Burns push-ins on `img` photos (`zoom: 1.0 → 1.08`) or word-synced focus shifts between stage regions.
