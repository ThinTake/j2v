# Interactive Cues

```json
{"tag": "camera", "attrs": {"zoom": 1.35, "panY": "-40px"}, "children": [{"tag": "h1", "content": "Focus"}]}
{"tag": "cursor", "attrs": {"size": 36, "waypoints": [{"time": "0s", "x": 200, "y": 600}, {"time": "1.6s", "x": 840, "y": 320}, {"time": "1.8s", "action": "click"}]}}
{"tag": "callout", "attrs": {"text": "Peak: 0.48ms", "x": 840, "y": 320, "color": "#38bdf8", "fontSize": 20}}
{"tag": "compare", "attrs": {"position": 0.5, "direction": "horizontal", "beforeLabel": "Before", "afterLabel": "After"},
 "children": [{"tag": "img", "attrs": {"src": "assets/before.png"}}, {"tag": "img", "attrs": {"src": "assets/after.png"}}]}
```

`camera`: wraps `children`, `zoom/panX/panY/rotate`, `shake*`, `cinematicBars`, `vignette`. `cursor`: `waypoints[{time*,x,y,action(click|doubleClick)}]`. `callout`: `text*,x*,y*` pointer. `compare`: exactly 2 children + `position`.
