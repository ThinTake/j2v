# 3D Animation Node (`<3d>`)

Real-time 3D animation, declarative geometric primitives, and glTF/GLB model rendering in the Rust (`j2v`) video engine. Powered by an offscreen hardware-accelerated WGPU pipeline and Kiss3d, packaged as an independent dynamic extension (`libj2v_3d.so` / `j2v_3d.dll` / `libj2v_3d.dylib`) loaded at runtime on demand.

- **Tag**: `<3d>`
- **Example project**: [`examples/3d-demo.json`](../examples/3d-demo.json)
- **Transparency**: True alpha channel support—3D objects blend directly over 2D Skia gradients, container cards, and video scenes.

---

## 1. Minimal Usage

### Declarative Single Primitive
Render an animated 3D cube rotating over time:

```json
{
  "tag": "3d",
  "attrs": {
    "primitive": "cube",
    "color": "#38bdf8",
    "rotation": [0, "time * 60", 0]
  },
  "style": {
    "width": 400,
    "height": 400
  }
}
```

### glTF / GLB 3D Model
Load and animate an external 3D model asset:

```json
{
  "tag": "3d",
  "attrs": {
    "src": "assets/robot.glb",
    "playbackRate": 1.0
  },
  "style": {
    "width": 640,
    "height": 480
  }
}
```

You can also pass the model path directly in `content`:

```json
{
  "tag": "3d",
  "content": "assets/drone.glb",
  "style": { "width": 500, "height": 500 }
}
```

---

## 2. Properties & Attributes Reference

### Node Attributes (`attrs`)

| Attribute | Type | Default | Description |
|---|---|---|---|
| `primitive` | `string` | `null` | Convenience shorthand primitive: `"cube"`, `"sphere"`, `"cylinder"`, `"cone"`. |
| `src` | `string` | `null` | Path to a 3D model file (`.glb`, `.gltf`). |
| `camera` | `object` | *Default camera* | Camera projection parameters (§3). |
| `lights` / `light` | `string` \| `object` \| `array` | *3-point studio* | Lighting configuration (§4). |
| `background` | `string` \| `array` | `transparent` | Background color. Defaults to fully transparent `[0, 0, 0, 0]` (§5). |
| `objects` | `array` | `[]` | Array of 3D objects in the scene graph (§6). |
| `color` | `string` \| `array` | `"#ffffff"` | Object color if using root convenience primitive. |
| `position` | `array` | `[0, 0, 0]` | Object position `[x, y, z]` or math expressions. |
| `rotation` | `array` | `[0, 0, 0]` | Object Euler rotation in degrees `[x, y, z]`. |
| `scale` | `number` \| `array` | `1.0` | Uniform scale float or per-axis `[sx, sy, sz]`. |
| `playbackRate` | `number` | `1.0` | glTF animation speed multiplier. |

### Container Styling (`style`)

| Style Property | Type | Default | Description |
|---|---|---|---|
| `width` | `number` \| `string` | `400` | Node width in points/pixels or percentage. |
| `height` | `number` \| `string` | `400` | Node height in points/pixels or percentage. |
| `borderRadius` | `number` | `0` | Corner radius for clipping the 3D viewport with rounded corners. |
| `backgroundColor` | `string` | `null` | Background color of the container card beneath the transparent 3D scene. |
| `boxShadow` | `string` | `null` | Drop shadow for the container card. |
| `border` / `borderWidth` | `string` \| `number` | `null` | Border stroke around the container card. |
| `transform` | `string` | `null` | 2D CSS transforms (e.g. `"scale(1.05)"`, `"translateY(-20px)"`). |
| `opacity` | `number` | `1.0` | Overall node opacity. |

---

## 3. Camera Configuration (`attrs.camera`)

Configure camera position, viewing target, and field of view:

```json
"camera": {
  "position": [0.0, 3.5, 6.0],
  "lookAt": [0.0, 0.0, 0.0],
  "fov": 45.0,
  "near": 0.1,
  "far": 1000.0,
  "up": [0.0, 1.0, 0.0]
}
```

- **Aliases**:
  - `position` or `eye`: Camera eye coordinate `[x, y, z]`. Default: `[0.0, 1.5, 4.0]`.
  - `lookAt`, `at`, or `target`: Target point the camera faces. Default: `[0.0, 0.0, 0.0]`.
  - `fov`: Vertical field of view in degrees. Default: `45.0`.

---

## 4. Lighting Configuration (`attrs.lights` / `attrs.light`)

Lighting can be declared using presets or custom light sources:

### Lighting Presets
- `"stick_to_camera"`: A point light attached to the camera eye, illuminating objects from the viewer's perspective.
- `"ambient"`: Uniform ambient directional lighting.
- *(Omitted)*: Default 3-point studio lighting (directional key light, soft fill light, and warm rim light).

```json
"attrs": {
  "light": "stick_to_camera"
}
```

### Custom Light Sources
Pass a single light object or a list of lights:

```json
"attrs": {
  "lights": [
    {
      "type": "directional",
      "direction": [-1.0, -2.0, -1.0],
      "color": "#ffffff",
      "intensity": 3.0
    },
    {
      "type": "point",
      "position": [2.0, 4.0, 3.0],
      "color": [0.8, 0.85, 1.0],
      "intensity": 2.0
    }
  ]
}
```

---

## 5. Background & Transparency

By default, the 3D scene renders with a **100% transparent background** (`[0.0, 0.0, 0.0, 0.0]`). This allows 3D geometry to composite cleanly over 2D Skia layers, background gradients, glassmorphism containers, and subtitles.

To set a solid background inside the 3D canvas, set `attrs.background`:
- Hex string: `"background": "#0f172a"`
- RGBA array: `"background": [0.05, 0.08, 0.15, 1.0]`
- Explicit transparent: `"background": "transparent"`

---

## 6. Objects & Geometric Primitives (`attrs.objects`)

Declare multiple 3D objects in the scene graph:

```json
"objects": [
  {
    "name": "golden_cube",
    "type": "cube",
    "size": [1.4, 1.4, 1.4],
    "color": [0.95, 0.65, 0.15],
    "position": [0.0, 0.0, 0.0],
    "rotation": [0, "time * 60", 0]
  },
  {
    "name": "orbiting_sphere",
    "type": "sphere",
    "radius": 0.5,
    "color": "#38bdf8",
    "position": ["cos(time * 2.0) * 2.5", 0.0, "sin(time * 2.0) * 2.5"]
  },
  {
    "name": "cylinder_pillar",
    "type": "cylinder",
    "radius": 0.4,
    "height": 2.0,
    "color": [0.2, 0.9, 0.4],
    "position": [2.0, 0.0, 0.0]
  },
  {
    "name": "marker_cone",
    "type": "cone",
    "radius": 0.6,
    "height": 1.2,
    "color": "#f43f5e",
    "position": [-2.0, 0.0, 0.0]
  }
]
```

### Supported Object Types

| Type | Dimensions | Parameters |
|---|---|---|
| `"cube"` / `"box"` | `size: [w, h, d]` | Defaults to unit cube `[1.0, 1.0, 1.0]`. |
| `"sphere"` | `radius: float` | Defaults to `radius: 0.5`. |
| `"cylinder"` | `radius: float`, `height: float` | Defaults to `radius: 0.5`, `height: 1.0`. |
| `"cone"` | `radius: float`, `height: float` | Defaults to `radius: 0.5`, `height: 1.0`. |
| `"mesh"` | `vertices: [[x,y,z], ...]`, `indices: [[i0,i1,i2], ...]` | Custom indexed triangle mesh. |
| Model (`src`) | `scale: [sx, sy, sz]` | External `.glb` / `.gltf` asset. |

### Color Formats
Colors accept:
- Hex strings: `"#38bdf8"`, `"#f00"`
- Normalized RGB floats `[0.0, 1.0]`: `[0.2, 0.6, 1.0]`
- Integer RGB `[0, 255]`: `[51, 153, 255]`
- RGBA with alpha: `[0.2, 0.6, 1.0, 0.8]`

---

## 7. Procedural Mathematical Timeline Animations

Any element in `rotation` or `position` can contain dynamic mathematical expressions evaluated each frame at local timestamp `time` (or `t`):

- **Keywords**: `time` (or `t`), `pi` ($3.14159...$)
- **Functions**: `sin(...)`, `cos(...)`, `tan(...)`, `abs(...)`
- **Operators**: `+`, `-`, `*`, `/`

### Animation Examples

#### 1. Continuous Rotation
Rotate around the Y-axis at 60 degrees per second:
```json
"rotation": [0, "time * 60", 0]
```

#### 2. Multi-Axis Spin & Wobble
```json
"rotation": ["time * 30", "time * 60", "sin(time * 3) * 15"]
```

#### 3. Circular & Elliptical Orbit
Orbit in the XZ plane with a 2.5-unit radius:
```json
"position": ["cos(time * 2.0) * 2.5", 0.0, "sin(time * 2.0) * 2.5"]
```

#### 4. Floating & Bobbing Motion
Oscillate vertically along the Y-axis:
```json
"position": [0.0, "sin(time * 3.0) * 0.5", 0.0]
```

---

## 8. glTF / GLB 3D Models & AI Authoring Guidelines

### Recommended Workflow for LLMs & AI Agents

1. **Procedural 3D Scenes (Zero External Files)**:
   When generating scenes from scratch, write the entire 3D definition directly in the video project JSON using primitives (`cube`, `sphere`, `cylinder`, `cone`, `mesh`) and math expressions (`sin`, `cos`, `time`). This produces instant, fully self-contained animations without asset download dependencies.

2. **External 3D Assets (`.glb` / `.gltf`)**:
   For complex characters, vehicles, or architectural models, reference standard glTF 2.0 binary (`.glb`) files in `attrs.src`. The engine automatically loads meshes, materials, textures, and syncs skeletal animations to the video timeline:
   ```json
   {
     "tag": "3d",
     "attrs": {
       "src": "assets/character.glb",
       "animation": 0,
       "playbackRate": 1.0
     }
   }
   ```

---

## 9. Dynamic Extension Architecture

The 3D rendering pipeline is packaged as a standalone dynamic library (`j2v-3d`), keeping the core `j2v` binary lightweight and fast to compile.

### Library Discovery Order
When a `<3d>` node is encountered, `j2v` searches for `libj2v_3d.so` (Linux), `j2v_3d.dll` (Windows), or `libj2v_3d.dylib` (macOS) in:

1. Path specified in `J2V_3D_PLUGIN` environment variable.
2. Directory containing the running `j2v` executable.
3. `extensions/` or `plugins/` subdirectory beside the executable.
4. Current working directory or project root.

### Scene Caching & ABI v2 Performance
- **ABI v2 Scene Handles (`j2v_3d_scene_create` / `j2v_3d_scene_render` / `j2v_3d_scene_destroy`)**: Each `<3d>` node's JSON descriptor is parsed once and cached as a persistent `SceneNode3d` graph on the GPU worker thread. Per-frame rendering updates only object transforms (`position`, `rotation`, `scale`, `color`) and glTF animation clip seek positions (`player.seek(t * playbackRate)`) without rebuilding meshes or reloading `.glb`/`.gltf` files from disk.
- **Shared GPU Resources & Zero-Flip Readback**: Offscreen surfaces share compiled shadow/HDR pipelines across viewport dimensions and read RGBA8 pixels directly into the caller buffer without intermediate allocations or CPU vertical flips.
- **Diagnostics & Rollback**: Set `J2V_3D_PROFILE=1` to print worker-side build/update/render/readback timings on cache teardown. Set `J2V_3D_ABI=1` to force the legacy v1 per-frame rebuild path.

### Graceful Fallback
If the dynamic extension is not installed or hardware acceleration is unavailable, `j2v` automatically renders an isometric 3D wireframe preview card displaying the node's label and bounds—ensuring zero panics and uninterrupted video rendering.
