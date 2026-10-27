# Math & 3D

Both need their plugin file next to the `j2v` binary: set `J2V_MATH_PLUGIN` / `J2V_3D_PLUGIN`, or drop the files beside the executable. Missing plugin = styled fallback card, never a crash.

```json
{"tag": "math", "content": "$ e^(i pi) + 1 = 0 $", "style": {"color": "#38bdf8", "fontSize": 36, "width": "640px", "height": "160px"}}
{"tag": "3d", "attrs": {"primitive": "cube", "color": "#38bdf8", "rotation": [0, "time * 60", 0]}, "style": {"width": "600px", "height": "400px"}}
{"tag": "3d", "attrs": {"src": "assets/robot.glb", "camera": {"position": [0, 2, 5], "lookAt": [0, 1, 0], "fov": 45}}, "style": {"width": "640px", "height": "480px"}}
```

- `math` (alias `typst`): formula in `content` (or `attrs.formula/math/code`). `attrs.fit: contain|cover|fill|none`.
- `3d`: `primitive(cube|sphere|cylinder|cone)` or `src/gltf/model` or `objects[]`. `camera{position/lookAt/fov}`, `lights`, `background`, `rotation` (supports `time * N` spin), `playbackRate`.
