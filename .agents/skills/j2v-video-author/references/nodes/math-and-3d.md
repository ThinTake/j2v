# Math & 3D

Requires plugins: `J2V_MATH_PLUGIN` / `J2V_3D_PLUGIN` or DLL next to `j2v.exe`. Missing plugin = styled fallback card, never crash.

```json
{"tag": "math", "content": "$ e^(i pi) + 1 = 0 $", "style": {"color": "#38bdf8", "fontSize": 36, "width": "640px", "height": "160px"}}
{"tag": "3d", "attrs": {"primitive": "cube", "color": "#38bdf8", "rotation": [0, "time * 60", 0]}, "style": {"width": "600px", "height": "400px"}}
{"tag": "3d", "attrs": {"src": "assets/robot.glb", "camera": {"position": [0, 2, 5], "lookAt": [0, 1, 0], "fov": 45}}, "style": {"width": "640px", "height": "480px"}}
```

`math` aliases: `typst`. Content or `attrs.formula/math/code`. `attrs.fit: contain|cover|fill|none`.
`3d` needs `primitive(cube|sphere|cylinder|cone)` or `src/gltf/model` or `objects[]`. Opt: `camera{position/lookAt/fov}`, `lights`, `background`, `rotation` (supports `time * N` spin).
