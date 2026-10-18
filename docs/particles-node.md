# Particles Node (`<particles>`)

Deterministic, frame-scrubbing safe 2D particle simulation engine in the Rust (`j2v`) video engine. Powered by a mathematically pure Mulberry32 PRNG matching the JavaScript engine, rendering celebratory bursts, ambient weather effects, floating embers, and magical sparkles.

- **Tag**: `<particles>`
- **Example project**: [`examples/particles-demo.json`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust/examples/particles-demo.json)
- **Rendered video**: `/tmp/particles-demo.mp4`
- **Determinism**: 100% reproducible at any timestamp. Scrubbing or seeking to frame *N* calculates the exact same particle positions, sizes, and colors without simulating preceding frames sequentially.

---

## 1. Quick Start

### Simple Confetti Burst
Trigger a burst of celebratory confetti from the center of the screen:

```json
{
  "tag": "particles",
  "attrs": {
    "preset": "confetti",
    "count": 150,
    "origin": [0.5, 0.4]
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

### Ambient Twinkling Sparkles
Create an overlay of golden twinkling stars that loops throughout the scene:

```json
{
  "tag": "particles",
  "attrs": {
    "preset": "sparkles",
    "count": 90,
    "twinkle": true
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

---

## 2. Properties & Attributes Reference

### Node Attributes (`attrs`)

| Attribute | Type | Default | Description |
|---|---|---|---|
| `preset` | `string` | `"confetti"` | Named preset configuration: `"confetti"`, `"sparkles"`, `"snow"`, `"embers"`, or `"bubbles"`. |
| `emission` | `string` | *per preset* | Emission mode: `"burst"` (one-shot from an origin) or `"continuous"` (ambient wrapping field). |
| `count` | `number` | `150` | Maximum number of particles simulated concurrently (1 to 2000). |
| `origin` | `[number, number]` | `[0.5, 0.35]` | Burst emitter position as normalized fractions `[x, y]` (0.0 to 1.0) of container width/height. |
| `angle` | `number` | `-90` | Directional ejection angle in degrees (`-90` is up, `0` is right, `90` is down, `180` is left). |
| `spread` | `number` | `55` | Ejection cone angular width in degrees (0 to 360). `360` creates an omnidirectional blast. |
| `speed` | `number` | *per preset* | Initial ejection velocity in pixels/second. |
| `gravity` | `number` | *per preset* | Vertical downward acceleration in px/s². Positive falls down; negative rises up (e.g. embers/bubbles). |
| `wind` | `number` | `0` | Constant horizontal acceleration in px/s². Positive pushes right; negative pushes left. |
| `sway` | `number` | *per preset* | Lateral sinusoidal flutter oscillation amplitude in pixels. |
| `shapes` | `array` | *per preset* | Array of particle geometry shapes to sample: `["rect"]`, `["circle"]`, or `["rect", "circle"]`. |
| `colors` | `array` | *per preset* | Palette of hex or RGB color strings cycled deterministically among particles. |
| `size` | `number` \| `[min, max]` | *per preset* | Particle size in pixels. Either a fixed float or a `[min, max]` random range. |
| `life` | `number` | `3.0` | Particle lifespan in seconds (for burst emission). |
| `loop` | `boolean` | `false` | When `true`, automatically loops the burst simulation every `life` seconds. Continuous mode always loops. |
| `twinkle` | `boolean` | `false` | Enables procedural opacity pulsing/twinkling over time. |
| `fadeIn` | `number` | `0.08` | Fade-in transition duration as a fraction of total lifespan (0.0 to 1.0). |
| `fadeOut` | `number` | `0.35` | Fade-out transition duration as a fraction of total lifespan (0.0 to 1.0). |
| `seed` | `number` | `7` | 32-bit integer seed for deterministic Mulberry32 PRNG. Identical seeds yield identical positions. |

### Container Styling (`style`)

- **Full-Screen Canvas Default**: If `width` and `height` are omitted or set to `auto`, `<particles>` automatically expands to 100% of the parent scene or container.
- **Card-Level Bounds**: When placed inside a card (e.g. `width: 320px`, `height: 600px`), particles simulate and wrap within that specific bounding box.
- **Border Radius & Clipping**: Works with `borderRadius` and `overflow: "hidden"` to clip particle animations to rounded cards.
- **Compositing**: Particles render with Skia anti-aliasing and true alpha channel blending over video, 3D scenes, images, or gradient backgrounds.

---

## 3. Presets Breakdown

The engine provides 5 built-in presets with tuned physics defaults:

| Preset | Default Emission | Default Shapes | Gravity (px/s²) | Speed (px/s) | Sway (px) | Default Size | Twinkle | Default Palette |
|---|---|---|---|---|---|---|---|---|
| **`confetti`** | `burst` | `["rect"]` | `600` (down) | `360` | `40` | `[5, 11]` | `false` | Blue, pink, yellow, green, purple, orange |
| **`sparkles`** | `continuous` | `["circle"]` | `0` (float) | `26` | `12` | `[1.5, 4]` | `true` | Pale yellow, warm gold, white |
| **`snow`** | `continuous` | `["circle"]` | `0` (down) | `65` | `34` | `[2, 5]` | `false` | Pure white, ice blue, slate white |
| **`embers`** | `continuous` | `["circle"]` | `-75` (rise) | `85` | `18` | `[2, 6]` | `true` | Amber, fiery orange, red |
| **`bubbles`** | `continuous` | `["circle"]` | `-40` (rise) | `48` | `24` | `[4, 12]` | `false` | Sky blue, cyan, aqua tint |

*Note: Specifying any attribute explicitly overrides the preset's default for that attribute.*

---

## 4. Physics & Trajectory Guide

### Burst Mode vs Continuous Mode

- **`emission: "burst"`**: All particles spawn simultaneously at timestamp `0` from `attrs.origin`. They follow ballistic trajectories governed by ejection `angle`, `spread`, `speed`, and `gravity`, fade out near `life` seconds, and optionally replay if `loop: true`.
- **`emission: "continuous"`**: An ambient, continuous volume field. Particles drift across the container and wrap around screen boundaries seamlessly. Ideal for weather, dust motes, and ambient backgrounds.

### Angle & Cone Spread

The ejection angle is measured in degrees:
- `-90°`: Upward fountain
- `0°`: Horizontal rightward blast
- `90°`: Downward shower
- `180°`: Horizontal leftward blast

The `spread` angle defines the width of the emission cone:
- `spread: 20`: Tight directional jet / laser beam
- `spread: 55`: Natural fountain cone
- `spread: 120`: Wide fan
- `spread: 360`: Omnidirectional radial explosion

```
           -90° (Up)
              ▲
              │   spread / 2
              │  /
    180° ◄────┼────► 0° (Right)
 (Left)       │
              ▼
            90° (Down)
```

### Wind, Gravity & Flutter Sway

- **`gravity`**: Accelerates vertical velocity: $y(t) = y_0 + v_y \cdot t + \frac{1}{2} g t^2$. Positive pulls downward; negative propels upward.
- **`wind`**: Accelerates horizontal velocity: $x(t) = x_0 + v_x \cdot t + \frac{1}{2} w t^2$.
- **`sway`**: Adds an oscillating lateral sine wave $(t \cdot \omega + \phi)$ to simulate aerodynamic flutter (e.g. falling confetti paper or tumbling snowflakes).

---

## 5. Practical Recipes & Examples

### 1. Celebratory Confetti Cannon

```json
{
  "tag": "particles",
  "id": "winner_confetti",
  "attrs": {
    "preset": "confetti",
    "count": 220,
    "origin": [0.5, 0.95],
    "angle": -90,
    "spread": 40,
    "speed": 680,
    "gravity": 750,
    "sway": 50,
    "life": 3.2,
    "loop": true,
    "shapes": ["rect", "circle"],
    "colors": ["#38bdf8", "#f472b6", "#facc15", "#34d399", "#a855f7"]
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

### 2. Blizzard / Heavy Winter Snow Storm

```json
{
  "tag": "particles",
  "id": "winter_blizzard",
  "attrs": {
    "preset": "snow",
    "count": 300,
    "speed": 160,
    "wind": -320,
    "sway": 45,
    "size": [2, 7],
    "colors": ["#ffffff", "#e0f2fe", "#bae6fd"]
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

### 3. Cyberpunk Floating Neon Embers

```json
{
  "tag": "particles",
  "id": "cyber_embers",
  "attrs": {
    "preset": "embers",
    "count": 110,
    "speed": 65,
    "gravity": -110,
    "twinkle": true,
    "size": [2, 6],
    "colors": ["#f43f5e", "#a855f7", "#06b6d4", "#eab308"]
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

### 4. Omnidirectional 360° Fireworks Blast

```json
{
  "tag": "particles",
  "id": "fireworks_blast",
  "attrs": {
    "emission": "burst",
    "origin": [0.5, 0.45],
    "angle": 0,
    "spread": 360,
    "speed": 340,
    "gravity": 200,
    "count": 250,
    "life": 2.5,
    "loop": true,
    "twinkle": true,
    "fadeIn": 0.04,
    "fadeOut": 0.45,
    "shapes": ["circle"],
    "size": [3, 9],
    "colors": ["#f43f5e", "#fb7185", "#fda4af", "#ffffff", "#facc15"]
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

---

## 6. Determinism & Seed Reproducibility

Because video editing requires bidirectional scrubbing (scrubbing back and forth on a timeline), standard stateful particle emitters that accumulate deltas frame-by-frame fail or desynchronize.

The J2V `<particles>` engine uses the **Mulberry32 PRNG**:
- **Stateless Mathematical Function**: Particle states at time $t$ are computed directly:
  $$\text{position}(t) = f(\text{seed}, i, t)$$
- **Scrub-Safe**: Jumping to $t = 14.5\text{s}$ executes in $<0.2\text{ms}$ with zero memory accumulation.
- **Repeatable**: Two independent video render jobs on separate machines produce identical MP4 frames down to the subpixel.

To produce distinct procedural variations across multiple particle nodes in the same scene, provide different `seed` numbers:

```json
{
  "tag": "particles",
  "attrs": { "preset": "confetti", "seed": 42 }
}
```
