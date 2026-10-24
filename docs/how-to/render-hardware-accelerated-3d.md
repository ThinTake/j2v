# How-To: Render Hardware-Accelerated 3D Models & Primitives

This guide demonstrates how to render 3D geometric primitives, glTF/GLB models, camera projections, and procedural mathematical motion using J2V's dynamic 3D extension (`<3d>`).

---

## 1. Architecture & Dynamic Extension Setup

3D rendering in J2V is powered by Kiss3d and WGPU. To keep the core binary lightweight, the 3D pipeline compiles as a standalone dynamic extension (`j2v_3d.dll` on Windows, `libj2v_3d.so` on Linux, `libj2v_3d.dylib` on macOS).

### Extension Discovery:
Place the compiled library in any of the following locations:
1. Beside the `j2v` executable (`./j2v_3d.dll`).
2. In an `extensions/` or `plugins/` directory beside the executable.
3. Specified by the `J2V_3D_PLUGIN` environment variable.

> [!NOTE]
> If the extension `.dll` is not present, J2V automatically falls back to an isometric 3D preview card without crashing or stopping your video render.

---

## 2. Minimal Usage

### A. Rotating 3D Primitive
Render a colored 3D cube rotating around the Y-axis:

```json
{
  "tag": "3d",
  "attrs": {
    "primitive": "cube",
    "color": "#38bdf8",
    "rotation": [0, "time * 60", 0]
  },
  "style": {
    "width": "500px",
    "height": "500px"
  }
}
```

### B. Animated glTF / GLB Model
Render a 3D character or vehicle from an external binary `.glb` file:

```json
{
  "tag": "3d",
  "attrs": {
    "src": "assets/models/drone.glb",
    "playbackRate": 1.0,
    "scale": 1.5,
    "rotation": [10, "time * 30", 0]
  },
  "style": {
    "width": "640px",
    "height": "480px"
  }
}
```

---

## 3. Alpha Transparency & 2D Compositing

By default, `<3d>` scenes render with a **100% transparent background**. This allows 3D objects to composite seamlessly over Skia 2D gradients, UI containers, and text layers.

To embed a 3D scene inside a styled glassmorphic card:

```json
{
  "tag": "3d",
  "attrs": {
    "primitive": "sphere",
    "color": "#10b981",
    "rotation": ["time * 45", "time * 45", 0]
  },
  "style": {
    "width": "400px",
    "height": "400px",
    "backgroundColor": "rgba(30, 41, 59, 0.7)",
    "borderRadius": "24px",
    "border": "1px solid #334155",
    "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.5)"
  }
}
```

---

## 4. Multi-Object Scene Graph (`attrs.objects`)

Declare complex multi-object scenes with cameras and custom lighting:

```json
{
  "tag": "3d",
  "attrs": {
    "camera": {
      "position": [0.0, 3.0, 6.0],
      "lookAt": [0.0, 0.0, 0.0],
      "fov": 45.0
    },
    "lights": [
      {
        "type": "directional",
        "direction": [-1.0, -2.0, -1.0],
        "color": "#ffffff",
        "intensity": 2.5
      }
    ],
    "objects": [
      {
        "name": "center_cube",
        "type": "cube",
        "size": [1.2, 1.2, 1.2],
        "color": "#f59e0b",
        "rotation": [0, "time * 50", 0]
      },
      {
        "name": "orbiting_satellite",
        "type": "sphere",
        "radius": 0.35,
        "color": "#38bdf8",
        "position": ["cos(time * 2.5) * 2.4", 0.0, "sin(time * 2.5) * 2.4"]
      },
      {
        "name": "ground_pedestal",
        "type": "cylinder",
        "radius": 1.6,
        "height": 0.2,
        "color": "#475569",
        "position": [0.0, -1.0, 0.0]
      }
    ]
  },
  "style": {
    "width": "800px",
    "height": "600px"
  }
}
```

### Supported Geometric Primitives:
- `"cube"` / `"box"`: `size: [w, h, d]` (default `[1.0, 1.0, 1.0]`).
- `"sphere"`: `radius: float` (default `0.5`).
- `"cylinder"`: `radius: float`, `height: float`.
- `"cone"`: `radius: float`, `height: float`.
- `"mesh"`: `vertices: [[x, y, z], ...]`, `indices: [[i0, i1, i2], ...]`.

---

## 5. Procedural Mathematical Motion

Any coordinate in `position` or `rotation` can contain an evaluated mathematical expression.

### Syntax Rules:
- **Time Variables**: `time` or `t` (elapsed seconds into the node).
- **Constants**: `pi` ($3.14159\dots$).
- **Functions**: `sin(...)`, `cos(...)`, `tan(...)`, `abs(...)`.
- **Operators**: `+`, `-`, `*`, `/`.

### Useful Motion Formulas:
1. **Continuous Spin**: `"rotation": [0, "time * 60", 0]`
2. **Circular Orbit**: `"position": ["cos(t * 2) * 3", 0, "sin(t * 2) * 3"]`
3. **Floating / Bobbing**: `"position": [0, "sin(t * 3.5) * 0.4", 0]`
4. **Wobble**: `"rotation": ["sin(t * 2) * 10", "t * 40", "cos(t * 3) * 10"]`

---

## 6. Complete Recipe: 3D Product Showcase Video

Save as `3d-demo.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "3D Hardware Acceleration Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "scenes": [
    {
      "id": "scene-3d",
      "duration": "5s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "text",
          "content": "REAL-TIME HARDWARE 3D",
          "animationIn": { "preset": "fadeInDown", "duration": "0.6s" },
          "style": {
            "fontSize": "36px",
            "fontWeight": 800,
            "color": "#38bdf8",
            "left": "120px",
            "top": "100px",
            "letterSpacing": 2
          }
        },
        {
          "tag": "3d",
          "id": "hero-3d",
          "animationIn": { "preset": "zoomIn", "duration": "0.8s" },
          "attrs": {
            "camera": {
              "position": [0.0, 2.5, 5.0],
              "lookAt": [0.0, 0.0, 0.0],
              "fov": 45.0
            },
            "objects": [
              {
                "type": "cube",
                "size": [1.4, 1.4, 1.4],
                "color": "#38bdf8",
                "rotation": ["time * 30", "time * 60", 0]
              },
              {
                "type": "sphere",
                "radius": 0.4,
                "color": "#f43f5e",
                "position": ["cos(time * 3.0) * 2.2", "sin(time * 3.0) * 0.8", "sin(time * 3.0) * 2.2"]
              }
            ]
          },
          "style": {
            "left": "460px",
            "top": "200px",
            "width": "1000px",
            "height": "700px"
          }
        }
      ]
    }
  ]
}
```

---

## 7. Rendering & Performance

Extract a frame to verify offscreen WGPU rasterization:
```bash
j2v frame 3d-demo.json --time 2.0s -o 3d-preview.png
```

Render full 60 fps video:
```bash
j2v render 3d-demo.json --fps 60 -o 3d-demo.mp4
```

> [!TIP]
> Set `J2V_3D_PROFILE=1` to print GPU surface creation, mesh upload, shader execution, and zero-flip readback timings in your terminal.

---

## 8. Related References

- [**Dynamic Plugins Reference**](../reference/dynamic-plugins.md): C ABI compilation, stateful scene handles (`j2v_3d_scene_create`), search paths, and fallback card specification.
- [**Math & 3D Nodes Reference**](../reference/nodes/math-and-3d.md): Full attribute and styling options for `<3d>`.
