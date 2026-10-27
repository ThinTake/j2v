# Interactive Cues

```json
{"tag": "camera", "attrs": {"zoom": 1.35, "panY": "-40px"}, "children": [{"tag": "h1", "content": "Focus"}]}
{"tag": "cursor", "attrs": {"size": 36, "waypoints": [{"time": "0s", "x": 200, "y": 600}, {"time": "1.6s", "x": 840, "y": 320}, {"time": "1.8s", "action": "click"}]}}
{"tag": "callout", "attrs": {"text": "Peak: 0.48ms", "x": 840, "y": 320, "color": "#38bdf8", "fontSize": 20}}
{"tag": "compare", "attrs": {"position": 0.5, "direction": "horizontal", "beforeLabel": "Before", "afterLabel": "After"},
 "children": [{"tag": "img", "attrs": {"src": "assets/before.png"}}, {"tag": "img", "attrs": {"src": "assets/after.png"}}]}
```

- `camera` wraps `children`: `zoom/panX/panY/rotate`, 3D rig (`pitch/yaw/dolly/fov`), target tracking (`trackId/trackOffsetX/trackOffsetY`), optical FX (`vignette/blur/flash/cinematicBars/viewfinder`), shake (`shakeAmplitude/shakeFrequency/shakeDecay`).
- `cursor`: `waypoints[{time*,x,y,action}]`, `action(click|doubleClick|mouseDown|mouseUp)`, `type(default|pointer|text|grab|grabbing|move|pencil|wait|watch)`, `clickDuration/rippleColor`, `badge`, `user{name,color}`.
- `callout`: `text*,x*,y*` pointer. Make the node full-bleed (`position: absolute, width: 100%, height: 100%`) so `x/y` match scene coordinates with no layout offsets. `labelX/labelY`, `lineWidth/dotRadius`.
- `compare`: exactly 2 children + `position`; `direction(horizontal|vertical)`, `beforeLabel/afterLabel`, `dividerColor/dividerWidth`.
