# Math & 3D Nodes Reference

This reference covers mathematical formula rendering and hardware-accelerated 3D scenes in J2V: `math` (legacy alias `typst`) and `3d`.

---

## 1. Dynamic Extension Architecture

To keep the core `j2v` CLI binary lightweight, `j2v-math` and `j2v-3d` are standalone dynamic C-ABI libraries (`cdylib`):

| Extension | Windows | Linux | macOS | Technology |
| :--- | :--- | :--- | :--- | :--- |
| **`j2v-math`** | `j2v_math.dll` | `libj2v_math.so` | `libj2v_math.dylib` | RaTeX LaTeX parser/layout, embedded KaTeX fonts, DisplayList JSON. |
| **`j2v-3d`** | `j2v_3d.dll` | `libj2v_3d.so` | `libj2v_3d.dylib` | WGPU hardware acceleration, Kiss3d, glTF 2.0 loader. |

### Dynamic Plugin Loading Resolution Order

When a `math` or `3d` node is encountered, `j2v` searches for the matching extension using `libloading`:

1. `J2V_RATEX_PLUGIN` (preferred) or legacy `J2V_MATH_PLUGIN`; `J2V_3D_PLUGIN` for 3D.
2. Directory containing the running `j2v` executable (`<exe_dir>/`).
3. `<exe_dir>/extensions/`, `<exe_dir>/plugins/`, or `<exe_dir>/lib/`.
4. Target build output folders (`./target/release/`, `./target/debug/`).

If a plugin is missing, corrupt, or uses an unsupported ABI, J2V logs a warning and renders a styled fallback card instead of failing the render.

---

## 2. `math` Node

The `math` node renders LaTeX with RaTeX and embedded KaTeX fonts. RaTeX produces an em-based DisplayList; J2V caches static equations as Skia pictures and interpolates DisplayList items for equation-state transitions. No browser, JavaScript runtime, TeX installation, or external font files are required.

The legacy `typst` tag remains an alias for `math`, but its syntax is now LaTeX/RaTeX.

### A. Minimal Example

```json
{
  "tag": "math",
  "content": "e^{i\\pi}+1=0",
  "style": {
    "color": "#38bdf8",
    "fontSize": 36,
    "width": "480px",
    "height": "120px",
    "objectFit": "contain"
  }
}
```

Surrounding `$...$` or `$$...$$` delimiters are optional.

### B. Attribute Reference

| Property | Placement | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `content` | node | `string` | `""` | LaTeX equation. Aliases: `attrs.formula`, `attrs.math`, `attrs.code`. |
| `mathStates` | `attrs` | `string[]` | `[]` | Ordered discrete equations. When non-empty, authoritative over static formula sources. |
| `mathState` | `attrs` | `number` | `0` | Fractional zero-based selector. Integer values select one state; fractional values morph adjacent states. Clamped to the valid range. |
| `mathTransition` | `attrs` | `string` \| `object` | `"morph"` | Visual transition policy; does not control duration or easing. |
| `display` | `attrs` | `boolean` | `true` | Use display style. `false` selects inline/text style. |
| `objectFit` | `style` | `string` | `"contain"` | Scaling mode: `contain`, `cover`, `fill`, or `none`. |
| `objectPosition` | `style` | `string` | `"50% 50%"` | Positioning of the fitted equation inside its layout box. |
| `color` | `style` | `string` | `"#ffffff"` | Default equation color. LaTeX color commands can override individual subtrees. |
| `fontSize` | `style` | `number` | `32` | Base equation size in points/pixels. |
| `width` / `height` | `style` | `length` | `auto` | Container dimensions. Auto sizing uses the maximum envelope of all `mathStates`. |
| `backgroundColor` | `style` | `string` | `null` | Background color for equation card backdrops. |
| `borderRadius` | `style` | `length` | `0` | Corner radius for container clipping. |
| `padding` | `style` | `length` | `0` | Inner padding around the formula. |

### C. Scaling Modes (`style.objectFit`)

- **`contain`**: Uniformly fits the equation inside the node without cropping.
- **`cover`**: Uniformly fills the node and clips overflow.
- **`fill`**: Stretches the equation to the exact node width and height.
- **`none`**: Uses natural size and clips only when it exceeds the node.

### D. Equation-State Animation

```json
{
  "tag": "math",
  "attrs": {
    "mathStates": [
      "\\frac{(a+b)^2}{2}",
      "\\frac{a^2+2ab+b^2}{2}"
    ],
    "mathState": 0,
    "mathTransition": { "type": "morph" }
  },
  "animations": [
    {
      "trigger": "0.8s",
      "duration": "1.4s",
      "easing": "easeInOut",
      "properties": {
        "attrs.mathState": { "from": 0, "to": 1 }
      }
    }
  ]
}
```

`mathTransition` accepts:

| Type | Behavior |
| :--- | :--- |
| `morph` | Match and move same-size glyphs; fade changed-size glyphs; interpolate lines, rectangles, and compatible paths. Default. |
| `crossfade` | Fade between complete equations. |
| `slide` | Directional fade-slide. Object options: `direction` (`left`, `right`, `up`, `down`) and `distance` (pixels, default 24). |
| `none` | Snap to the nearest integer state. |

String shorthand is accepted, for example `"mathTransition": "crossfade"`.

`mathState` may also be a frame expression such as `"={{ progress }}"` or an `onFrame` attribute patch. Values are baked before rendering; workers never execute Rhai.

### E. LaTeX Syntax Quick Reference

| Category | LaTeX |
| :--- | :--- |
| Fractions and roots | `\frac{a}{b}`, `\sqrt{x}`, `\sqrt[3]{x}` |
| Calculus | `\int_0^\infty e^{-x}\,dx`, `\frac{\partial f}{\partial x}` |
| Greek letters | `\alpha`, `\beta`, `\gamma`, `\theta`, `\pi` |
| Matrices | `\begin{pmatrix}1&2\\3&4\end{pmatrix}` |
| Vectors and sets | `\vec{x}`, `\mathbb{R}`, `\mathbf{v}` |
| Limits and sums | `\sum_{k=1}^{n} k`, `\lim_{x\to 0}\frac{\sin x}{x}=1` |

See the [RaTeX equation how-to](../../how-to/render-ratex-math-formulas.md) and [`examples/ratex-math-demo.json`](../../../examples/ratex-math-demo.json).

### F. Fallback Behavior

If the plugin is missing, uses the old Typst SVG ABI, or a formula fails RaTeX parsing/layout, the node renders a styled error card with a formula preview and emits a diagnostic warning.

---
## 3. `3d` Node

The `3d` node renders hardware-accelerated 3D graphics, procedural primitives, and glTF/GLB models using WGPU and Kiss3d.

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

By default, `3d` nodes render with `background: "transparent"`. 3D meshes, shadows, and glTF characters composite over 2D Skia layers, gradient cards, video tracks, and subtitles with true per-pixel alpha transparency.

### H. Fallback Behavior

If `j2v_3d.dll` / `libj2v_3d.so` is not installed or GPU initialization fails, the engine renders an isometric 3D wireframe preview card displaying the node bounds and labels.
