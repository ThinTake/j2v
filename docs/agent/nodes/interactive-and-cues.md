# Interactive & Cues (`camera`, `cursor`, `callout`, `compare`)

```json
{"tag": "camera", "attrs": {"zoom": 1.28, "panY": "-32px"}, "children": [{"tag": "div", "id": "app-stage"}]}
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
  "attrs": {"text": "0.48ms p99 latency", "x": 920, "y": 360, "labelX": 1080, "labelY": 260, "color": "#38bdf8", "fontSize": 22}
}
{
  "tag": "compare",
  "style": {"width": "100%", "height": "580px"},
  "attrs": {"position": 0.5, "direction": "horizontal", "beforeLabel": "Headless Chrome", "afterLabel": "J2V Native Skia"},
  "children": [{"tag": "img", "attrs": {"src": "assets/before.png"}}, {"tag": "img", "attrs": {"src": "assets/after.png"}}]
}
```

## Critical Rules & Engine Gotchas

1. **ROOT-LEVEL `<cursor>` & TARGET IDs**: Always place `<cursor>` at the root of `scene.nodes[]` (never nested inside a flex/transformed container, which offsets coordinates). Prefer `target: {"id": "<button-id>"}` with `"hold": "0.6s"` before `"action": "click"` so the eye anticipates the click and layout shifts never miss the button.
2. **ENTRANCE-FREE APP SHELL**: When using `<cursor>`, keep the underlying UI shell composed at `t = 0s` so the cursor never floats over a blank canvas.
3. **CALLOUT COORDINATES**: Make `<callout>` full-bleed (`position: "absolute", width: "100%", height: "100%"`) and place `labelX`/`labelY` into verified open space, then spot-check with `j2v frame` to confirm zero overlap.
4. **PURPOSEFUL `<camera>` TRAVEL**: Only zoom/pan `<camera>` to travel between distinct targets or focus on a clicked UI control — never add an unmotivated slow drift on static text.
