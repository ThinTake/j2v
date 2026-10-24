# Math & 3D Nodes Reference

This reference covers mathematical formula rendering and hardware-accelerated 3D scenes in J2V: `<math>` (alias `<typst>`) and `<3d>`.

---

## 1. Dynamic Extension Architecture

To keep the core `j2v` CLI binary lightweight and fast to compile, `j2v-math` and `j2v-3d` are engineered as standalone dynamic C-ABI libraries (`cdylib`):

| Extension | Library File (Windows) | Library File (Linux) | Library File (macOS) | Technology |
| :--- | :--- | :--- | :--- | :--- |
| **`j2v-math`** | `j2v_math.dll` | `libj2v_math.so` | `libj2v_math.dylib` | Typst math compiler, bundled New Computer Modern vector fonts. |
| **`j2v-3d`** | `j2v_3d.dll` | `libj2v_3d.so` | `libj2v_3d.dylib` | WGPU hardware acceleration, Kiss3d, glTF 2.0 loader. |

### Dynamic Plugin Loading Resolution Order

When a `<math>` or `<3d>` node is encountered, `j2v` searches for the matching extension using `libloading`:
1. Environment variables: `J2V_MATH_PLUGIN` or `J2V_3D_PLUGIN`.
2. Directory containing the running `j2v` executable (`<exe_dir>/`).
3. Extensions folder: `<exe_dir>/extensions/` or `<exe_dir>/plugins/`.
4. Target build output folders (`./target/release/`, `./target/debug/`).

> [!NOTE]
> If a plugin is missing, corrupt, or unsupported by the current GPU, the core engine **does not panic or fail the render**. It logs a warning and falls back gracefully to a stylized preview card or wireframe.
>
> For full technical details on C ABI function signatures, search path discovery, and premultiplied alpha rules, see the [**Dynamic Plugins Reference**](../dynamic-plugins.md).

---

## 2. `<math>` / `<typst>` Node

The `<math>` node renders scientific, technical, and mathematical notation using the Typst typesetting system and bundled New Computer Modern Math fonts. No LaTeX installation or external font files are required. The tag `<typst>` is an interchangeable alias.

### A. Minimal Example

```json
{
  "tag": "math",
  "content": "$ e^(i pi) + 1 = 0 $",
  "style": {
    "color": "#38bdf8",
    "fontSize": 36,
    "width": "480px",
    "height": "120px"
  }
}
```

> [!TIP]
> Surrounding dollar signs (`$ ... $`) are optional. If omitted, the engine automatically wraps the input string in Typst math mode.

### B. Attribute Reference

| Property | Placement | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `content` | node | `string` | `""` | Math formula in Typst syntax. (Alias: `attrs.formula`, `attrs.math`, or `attrs.code`). |
| `fit` | `attrs` | `string` | `"contain"` | Scaling mode within layout bounds: `"contain"`, `"cover"`, `"fill"`, `"none"` (§C). |
| `color` | `attrs` / `style`| `string` | `"#ffffff"` | Primary formula color. Any hex, RGB, or RGBA string. `attrs.color` overrides `style.color`. |
| `fontSize` | `style` | `number` | `24` | Base font size hint in points/pixels. |
| `width` / `height` | `style` | `length` | `auto` | Dimensions of the container. If omitted or `auto`, the node uses intrinsic bounding box measurements. |
| `backgroundColor` | `style` | `string` | `null` | Background color for equation card backdrops. |
| `borderRadius` | `style` | `length` | `0` | Corner radius for container clipping. |
| `padding` | `style` | `length` | `0` | Inner padding around the formula. |

### C. Scaling Modes (`attrs.fit`)

- **`"contain"` (Default)**: Scales the formula uniformly to fit inside the node bounds while preserving its aspect ratio. Never distorts or crops.
- **`"cover"`**: Scales the formula uniformly to fill the box completely, clipping overflow if aspect ratios differ.
- **`"fill"`**: Stretches the formula non-uniformly to match exact `width` and `height`.
- **`"none"`**: Renders at natural unscaled size anchored at the top-left corner.

### D. Typst Math Syntax Cheat Sheet

| Category | Example Syntax | Output |
| :--- | :--- | :--- |
| **Fractions & Roots** | `$ a / b $`, `$ sqrt(x^2 + y^2) $`, `$ root(3, x) $` | $\frac{a}{b}$, $\sqrt{x^2 + y^2}$, $\sqrt[3]{x}$ |
| **Calculus** | `$ integral_0^oo e^(-x) dif x $`, `$ (partial f) / (partial x) $` | $\int_0^\infty e^{-x} dx$, $\frac{\partial f}{\partial x}$ |
| **Greek Letters** | `$ alpha, beta, gamma, theta, lambda, pi, sigma, omega $` | $\alpha, \beta, \gamma, \theta, \lambda, \pi, \sigma, \omega$ |
| **Matrices** | `$ mat(1, 2; 3, 4) $`, `$ mat(cos theta, -sin theta; sin theta, cos theta) $` | 2D matrix rows separated by `;` |
| **Vectors & Sets** | `$ vec(x, y, z) $`, `$ RR, CC, ZZ, NN $` | Column vector, number sets |
| **Limits & Sums** | `$ lim_(x -> 0) (sin x) / x = 1 $`, `$ sum_(k=1)^n k $` | $\lim_{x \to 0} \frac{\sin x}{x} = 1$, $\sum_{k=1}^n k$ |

### E. Fallback Behavior

If `j2v_math.dll` / `libj2v_math.so` is missing or a formula contains invalid syntax, the node renders a styled dark card displaying a `∑` glyph and the formula string, accompanied by a diagnostic warning in stderr.

---

## 3. `<3d>` Node

The `<3d>` node renders hardware-accelerated 3D graphics, procedural primitives, and glTF/GLB models using WGPU and Kiss3d.

### A. Minimal Examples

#### Procedural Rotating Primitive
```json
{
  "tag": "3d",
  "attrs": {
    "primitive": "cube",
    "color": "#38bdf8",
    "rotation": [0, "time * 60", 0]
  },
  "style": {
    "width": "400px",
    "height": "400px"
  }
}
```

#### glTF / GLB Model Asset
```json
{
  "tag": "3d",
  "attrs": {
    "src": "assets/robot.glb",
    "playbackRate": 1.0,
    "camera": {
      "position": [0.0, 2.0, 5.0],
      "lookAt": [0.0, 1.0, 0.0],
      "fov": 45.0
    }
  },
  "style": {
    "width": "640px",
    "height": "480px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `primitive` | `string` | `null` | Convenience shorthand: `"cube"`, `"sphere"`, `"cylinder"`, `"cone"`. |
| `src` | `string` | `null` | File path to an external 3D model (`.glb`, `.gltf`). (Alias: `gltf`, `model`, or node `content`). |
| `camera` | `object` | *default camera* | Camera view and projection parameters (§C). |
| `lights` / `light` | `string` \| `object` \| `array` | *3-point studio* | Lighting setup: preset name or custom light definitions (§D). |
| `background` | `string` \| `array` | `"transparent"` | Background clear color. Defaults to transparent `[0, 0, 0, 0]`. |
| `objects` | `array` | `[]` | Scene graph array declaring multiple 3D objects (§E). |
| `color` | `string` \| `array` | `"#ffffff"` | Color for the root convenience primitive. |
| `position` | `array` | `[0, 0, 0]` | Object position `[x, y, z]` or math expression strings. |
| `rotation` | `array` | `[0, 0, 0]` | Object Euler angles in degrees `[x, y, z]` or math expression strings. |
| `scale` | `number` \| `array` | `1.0` | Uniform scale float or per-axis `[sx, sy, sz]`. |
| `playbackRate` | `number` | `1.0` | glTF skeletal animation speed multiplier. |

### C. Camera Configuration (`attrs.camera`)

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `position` | `[x, y, z]` | `[0.0, 1.5, 4.0]` | Camera eye position in 3D world space. (Alias: `eye`). |
| `lookAt` | `[x, y, z]` | `[0.0, 0.0, 0.0]` | Focal point coordinates the camera targets. (Alias: `target`, `at`). |
| `fov` | `number` | `45.0` | Vertical field of view in degrees. |
| `near` | `number` | `0.1` | Near clipping plane distance. |
| `far` | `number` | `1000.0` | Far clipping plane distance. |
| `up` | `[x, y, z]` | `[0.0, 1.0, 0.0]` | Up vector. |

### D. Lighting Configuration (`attrs.lights` / `attrs.light`)

- **Preset Strings**:
  - `"stick_to_camera"`: Point light positioned at the camera eye.
  - `"ambient"`: Uniform ambient directional lighting.
  - *(Omitted)*: 3-point studio lighting (key light, fill light, rim light).
- **Custom Light Array**:
  ```json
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
      "color": "#38bdf8",
      "intensity": 2.0
    }
  ]
  ```

### E. Scene Graph Objects (`attrs.objects`)

Declare complex multi-object scenes without external files:

```json
{
  "tag": "3d",
  "attrs": {
    "objects": [
      {
        "name": "core_cube",
        "type": "cube",
        "size": [1.2, 1.2, 1.2],
        "color": "#f59e0b",
        "rotation": [0, "time * 45", 0]
      },
      {
        "name": "orbit_sphere",
        "type": "sphere",
        "radius": 0.4,
        "color": "#38bdf8",
        "position": ["cos(time * 2.0) * 2.2", 0.0, "sin(time * 2.0) * 2.2"]
      },
      {
        "name": "base_cylinder",
        "type": "cylinder",
        "radius": 0.3,
        "height": 1.8,
        "color": "#10b981",
        "position": [2.0, 0.0, 0.0]
      }
    ]
  },
  "style": { "width": "600px", "height": "400px" }
}
```

### F. Procedural Timeline Math Expressions

Properties in `position` and `rotation` accept mathematical string expressions evaluated dynamically on each frame at local timestamp `time` (or `t`):
- **Variables**: `time` (seconds), `t`, `pi` ($\pi$).
- **Functions**: `sin(...)`, `cos(...)`, `tan(...)`, `abs(...)`.
- **Operators**: `+`, `-`, `*`, `/`.

Common expression patterns:
- Continuous spin: `"rotation": [0, "time * 60", 0]`
- Harmonic bobbing: `"position": [0, "sin(time * 3.0) * 0.5", 0]`
- Circular orbit: `"position": ["cos(time * 2) * 2.5", 0, "sin(time * 2) * 2.5"]`

### G. Offscreen Alpha Transparency

By default, `<3d>` nodes render with `background: "transparent"`. 3D meshes, shadows, and glTF characters composite over 2D Skia layers, gradient cards, video tracks, and subtitles with true per-pixel alpha transparency.

### H. Fallback Behavior

If `j2v_3d.dll` / `libj2v_3d.so` is not installed or GPU initialization fails, the engine renders an isometric 3D wireframe preview card displaying the node bounds and labels.
