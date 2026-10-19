# Camera Node (`<camera>`)

The `<camera>` node provides a virtual director's camera for scenes. It acts as an active viewport manipulator that transforms child layers or the entire scene canvas. Capabilities include 2D pan/zoom/rotation kinematics, 3D perspective pitch/yaw/dolly depth, target node tracking, procedural hand-held/earthquake camera shake, and optical lens effects (cinematic letterbox bars, vignette, optical flash, and viewfinder HUD chrome).

- **Implementation**: [`crates/j2v-render/src/camera_node.rs`](../crates/j2v-render/src/camera_node.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"camera"` arm)
- **Transform Pipeline**: Skia 4×4 affine matrix concats (`concat_44`), perspective projection with 3D depth, Perlin multi-octave noise, and optical overlays.

---

## 1. Minimal Usage

A simple camera zooming into the scene center over time:

```json
{
  "tag": "camera",
  "attrs": {
    "zoom": 1.25,
    "panX": "0px",
    "panY": "-50px"
  },
  "children": [
    {
      "tag": "h1",
      "content": "Cinematic Focus Scene",
      "style": { "color": "#ffffff", "fontSize": "48px" }
    }
  ]
}
```

---

## 2. Complete Attribute Reference

Camera attributes are case-insensitive and support both camelCase and snake_case naming conventions:

### A. 2D Viewport Kinematics

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `zoom` | number | `1.0` | Viewport magnification scale (`1.0` = 100%, `2.0` = 200% zoom-in, `0.8` = zoom-out). |
| `panX` / `pan_x` | number \| length | `0.0` | Horizontal camera translation in pixels (positive moves camera right, shifting content left). |
| `panY` / `pan_y` | number \| length | `0.0` | Vertical camera translation in pixels (positive moves camera down, shifting content up). |
| `rotate` | number \| angle | `0.0` | Camera roll rotation angle in degrees around the camera origin. |
| `originX` / `origin_x` | number | `0.5` | Normalized horizontal anchor origin (`0.0` = left edge, `0.5` = center, `1.0` = right edge). |
| `originY` / `origin_y` | number | `0.5` | Normalized vertical anchor origin (`0.0` = top edge, `0.5` = center, `1.0` = bottom edge). |
| `clip` | boolean | `true` | Restricts child rendering to the camera node's bounding rectangle. |

### B. 3D Spatial Rig & Perspective

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `pitch` | number \| angle | `0.0` | Vertical tilt angle in degrees (rotation around X axis). |
| `yaw` | number \| angle | `0.0` | Horizontal swivel angle in degrees (rotation around Y axis). |
| `dolly` | number | `0.0` | Z-axis translation in 3D world units (push-in / pull-out along optical axis). |
| `fov` | number | `60.0` | Camera field of view in degrees (`30.0` = telephoto zoom, `90.0` = wide-angle lens). |

### C. Automated Target Tracking

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `trackId` / `track_id` | string | `null` | The node `id` of a target element to continuously lock onto and track in center frame. |
| `trackOffsetX` | number \| length | `0.0` | Horizontal pixel offset from the tracked element's bounding center. |
| `trackOffsetY` | number \| length | `0.0` | Vertical pixel offset from the tracked element's bounding center. |

### D. Procedural Camera Shake

The camera implements deterministic, multi-octave Perlin noise simulation for realistic camera shake, impact tremors, and natural handheld drift:

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `shakeAmplitude` | number | `0.0` | Peak shake displacement in pixels (`0.0` = disabled, `15.0` = subtle rumble, `50.0` = earthquake). |
| `shakeFrequency` | number | `4.0` | Oscillation frequency in Hertz (Hz). Higher values produce rapid jitter. |
| `shakeDecay` | number | `0.0` | Exponential decay rate per second (`0.0` = continuous rumble, `2.5` = dissipating shockwave). |
| `shakeOctaves` | integer | `3` | Number of fractal noise layers summed (`1` – `6`). Higher octaves add fine organic micro-jitter. |
| `shakeSeed` | integer | `42` | PRNG seed ensuring 100% reproducible frame rendering across scrub and export. |

### E. Lens Optical FX & HUD Chrome

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `vignette` | number | `0.0` | Radial edge darkness (`0.0` = clear, `1.0` = heavy dramatic dark lens falloff). |
| `blur` | number | `0.0` | Lens defocus blur radius in pixels. |
| `flash` | number | `0.0` | High-exposure flashover opacity (`0.0` = none, `1.0` = pure white screen burn). |
| `cinematicBars` | number | `null` | Target aspect ratio for cinematic letterboxing (e.g. `2.39` for CinemaScope, `1.85` for flat theatrical). |
| `viewfinder` | boolean | `false` | Renders on-screen camera HUD chrome: red `● REC` indicator, corner frame brackets, rule-of-thirds grid, and center reticle. |

---

## 3. Practical Examples

### 1. Cinematic Letterbox with Slow Zoom & Vignette

```json
{
  "tag": "camera",
  "attrs": {
    "zoom": 1.15,
    "cinematicBars": 2.39,
    "vignette": 0.45,
    "clip": true
  },
  "style": {
    "width": "100%",
    "height": "100%"
  },
  "children": [
    {
      "tag": "img",
      "attrs": { "src": "assets/hero.jpg" },
      "style": { "width": "100%", "height": "100%", "objectFit": "cover" }
    }
  ]
}
```

### 2. Explosion / Impact Shake with Decay

Simulates an explosive impact that shakes the screen at `1.0s` and naturally settles over 2 seconds:

```json
{
  "tag": "camera",
  "attrs": {
    "shakeAmplitude": 45.0,
    "shakeFrequency": 12.0,
    "shakeDecay": 2.2,
    "shakeOctaves": 4,
    "shakeSeed": 1337
  },
  "children": [
    {
      "tag": "div",
      "style": { "width": "100%", "height": "100%", "backgroundColor": "#0f172a" },
      "children": [
        { "tag": "h1", "content": "BOOM!", "style": { "color": "#ef4444", "fontSize": "72px" } }
      ]
    }
  ]
}
```

### 3. Camcorder Viewfinder HUD Mode

Renders an authentic camcorder recording view with grid lines, blinking REC indicator, and framing brackets:

```json
{
  "tag": "camera",
  "attrs": {
    "viewfinder": true,
    "zoom": 1.05,
    "shakeAmplitude": 3.0,
    "shakeFrequency": 1.5
  },
  "style": {
    "width": "1920px",
    "height": "1080px"
  },
  "children": [
    {
      "tag": "video",
      "attrs": { "src": "assets/drone_footage.mp4" },
      "style": { "width": "100%", "height": "100%" }
    }
  ]
}
```

### 4. Dynamic Target Tracking with Keyframed Push-In

Lock the camera onto a moving UI card (`card-active`) with an animated optical push-in:

```json
{
  "tag": "camera",
  "attrs": {
    "trackId": "card-active",
    "trackOffsetY": -20.0,
    "zoom": 1.4,
    "pitch": 8.0
  },
  "animations": [
    {
      "property": "attrs.zoom",
      "from": 1.0,
      "to": 1.4,
      "duration": "1.5s",
      "easing": "easeOutCubic"
    }
  ]
}
```
