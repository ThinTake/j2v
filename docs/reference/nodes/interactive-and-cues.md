# Interactive & Visual Cues Reference

This reference covers viewport manipulation, cursor interactions, spotlight annotations, and visual comparisons in J2V: `camera`, `cursor`, `callout`, and `compare`.

---

## 1. Architecture Overview

Visual cues and interactive nodes guide audience attention during product walkthroughs, software demos, and cinematic scenes:
- **Matrix Composition (`camera`)**: Transforms child nodes or full-scene viewports via 4×4 affine matrix concats, perspective depth projection, and multi-octave Perlin noise.
- **Micro-Interaction Mimicry (`cursor`)**: Simulates human mouse interaction—waypoint motion, natural curved arcs, dwell holds, click ripples, and drag states using embedded Bibata vector artwork.
- **Scene-Relative Positioning (`callout`)**: Resolves target dot coordinates and leader lines relative to the global scene space rather than local container boxes.
- **Dual-Layer Compositing (`compare`)**: Composites two full-bleed child scenes with an interactive split-slider wipe and draggable handle chrome.

---

## 2. `camera` Node

The `camera` node provides a virtual director's camera for scenes. It acts as an active viewport manipulator that transforms child layers or the scene canvas with 2D pan/zoom, 3D perspective pitch/yaw, target tracking, procedural shake, and lens optical effects.

### A. Minimal Example

```json
{
  "tag": "camera",
  "attrs": {
    "zoom": 1.35,
    "panX": "0px",
    "panY": "-40px"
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

### B. Attribute Reference

#### 1. 2D Viewport Kinematics

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `zoom` | `number` | `1.0` | Viewport magnification scale (`1.0` = 100%, `2.0` = 200% zoom-in, `0.8` = zoom-out). |
| `panX` | `number` \| `length` | `0.0` | Horizontal camera translation in pixels (positive shifts viewport right). |
| `panY` | `number` \| `length` | `0.0` | Vertical camera translation in pixels (positive shifts viewport down). |
| `rotate` | `number` | `0.0` | Camera roll angle in degrees around the camera origin. |
| `originX` | `number` | `0.5` | Normalized horizontal anchor origin (`0.0` = left, `0.5` = center, `1.0` = right). |
| `originY` | `number` | `0.5` | Normalized vertical anchor origin (`0.0` = top, `0.5` = center, `1.0` = bottom). |
| `clip` | `boolean` | `true` | Restricts child rendering to the camera node's bounding rectangle. |

#### 2. 3D Spatial Rig & Perspective

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `pitch` | `number` | `0.0` | Vertical tilt angle in degrees (rotation around X axis). |
| `yaw` | `number` | `0.0` | Horizontal swivel angle in degrees (rotation around Y axis). |
| `dolly` | `number` | `0.0` | Z-axis translation in 3D world units (push-in / pull-out along optical axis). |
| `fov` | `number` | `60.0` | Field of view in degrees (`30.0` = telephoto zoom, `90.0` = wide-angle lens). |

#### 3. Target Tracking

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `trackId` | `string` | `null` | Node `id` of an element to continuously track and lock into center frame. |
| `trackOffsetX` | `number` \| `length` | `0.0` | Horizontal pixel offset from the tracked element's bounding center. |
| `trackOffsetY` | `number` \| `length` | `0.0` | Vertical pixel offset from the tracked element's bounding center. |

#### 4. Procedural Camera Shake

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `shakeAmplitude` | `number` | `0.0` | Peak shake displacement in pixels (`0.0` = disabled, `15.0` = subtle, `50.0` = earthquake). |
| `shakeFrequency` | `number` | `4.0` | Oscillation frequency in Hertz (Hz). |
| `shakeDecay` | `number` | `0.0` | Exponential decay rate per second (`0.0` = continuous, `2.5` = dissipating shockwave). |
| `shakeOctaves` | `integer` | `3` | Number of fractal noise layers summed (`1` to `6`). |
| `shakeSeed` | `integer` | `42` | PRNG seed ensuring 100% reproducible frame rendering across scrub and export. |

#### 5. Lens Optical FX & HUD Chrome

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `vignette` | `number` | `0.0` | Radial edge darkness (`0.0` = clear, `1.0` = heavy dramatic dark lens falloff). |
| `blur` | `number` | `0.0` | Lens defocus blur radius in pixels. |
| `flash` | `number` | `0.0` | High-exposure flashover opacity (`0.0` = none, `1.0` = pure white screen burn). |
| `cinematicBars` | `number` | `null` | Target aspect ratio for cinematic letterbox bars (e.g. `2.39` for CinemaScope). |
| `viewfinder` | `boolean` | `false` | Renders on-screen camera HUD chrome: red `● REC` indicator, corner frame brackets, rule-of-thirds grid, and center reticle. |

### C. Example: Dynamic Tracking & Push-In

```json
{
  "tag": "camera",
  "attrs": {
    "trackId": "featured_card",
    "trackOffsetY": -20.0,
    "zoom": 1.4,
    "pitch": 6.0
  },
  "animations": [
    {
      "trigger": "0.5s",
      "duration": "1.5s",
      "easing": "easeOutCubic",
      "properties": {
        "attrs.zoom": { "from": 1.0, "to": 1.4 }
      }
    }
  ]
}
```

---

## 3. `cursor` Node

The `cursor` node simulates human mouse interactions: waypoint-driven motion, curved paths, dwell holds, click/double-click ripples, press states, and multiplayer name badges. Pointer art is embedded from the vector Bibata cursor set.

### A. Minimal Example

```json
{
  "tag": "cursor",
  "attrs": {
    "size": 36,
    "type": "default",
    "waypoints": [
      { "time": "0s", "x": 100, "y": 600 },
      { "time": "1.2s", "x": 450, "y": 320, "curve": 0.35, "easing": "easeInOut" },
      { "time": "1.6s", "action": "click", "rippleColor": "rgba(56, 189, 248, 0.7)" },
      { "time": "2.8s", "x": 800, "y": 320, "curve": -0.2 }
    ]
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `color` | `string` | `"#ffffff"` | Cursor body fill color. Recolors the SVG icon at render time. |
| `border` | `string` | `"#000000"` | Cursor outline stroke color. |
| `size` | `number` | `28` | Cursor icon bounding size in pixels (square). |
| `type` | `string` | `"default"` | Default cursor glyph (§D). Overridable per waypoint. |
| `rippleColor` | `string` | `"rgba(56, 189, 248, 0.5)"` | Default click ripple color. |
| `user` | `object` | `null` | Multiplayer user badge: `{ name: "Sarah", color: "#3b82f6" }`. |
| `target` | `string` | `null` | Root target element ID (e.g. `"#cta_btn"` or `"cta_btn"`). Positions static cursor over element bounds. |
| `anchor` | `string` | `"center"` | Anchor position on target: `"center"`, `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"`, `"top"`, `"bottom"`, `"left"`, `"right"`. |
| `offset` | `[number, number]` | `[0, 0]` | Coordinate pixel offset `[dx, dy]` from target anchor. |
| `click` | `boolean` | `false` | Renders a click ripple at target anchor when using root targeting without waypoints. |
| `x` / `y` | `number` \| `string` | `null` | Root coordinates in scene pixels or percentages (e.g. `"50%"`). |
| `waypoints` | `array` | `[]` | Choreographed motion path and click actions (§C). |

### C. Waypoint Schema (`attrs.waypoints`)

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `time` | `string` \| `number` | **Yes** | Waypoint timestamp in node-local time (e.g. `"1.5s"`, `"45f"`, `1.5`). |
| `target` | `string` \| `object` | No | Target element (e.g. `"#submit"` or `{ "id": "submit", "anchor": "center" }`). Auto-resolves layout bounds. |
| `x` / `y` | `number` \| `string` | No | Scene coordinates (in pixels or percentages e.g. `"75%"`) for the cursor hotspot. Omit for action-only markers. |
| `offset` | `[number, number]` | No | Coordinate pixel offset `[dx, dy]` from resolved target or coordinates. |
| `type` | `string` | No | Cursor glyph to switch to from this timestamp forward. |
| `curve` | `number` | No | Path curvature between previous waypoint and this point (`0.0` = straight line, `0.3` = gentle arc). |
| `easing` | `string` | No | Motion easing curve for this segment (defaults to `"easeInOut"`). |
| `hold` | `string` \| `number` | No | Dwell duration to pause at this point before departing. |
| `action` | `string` | No | Interaction: `"click"`, `"doubleClick"`, `"mouseDown"`, `"mouseUp"`. |
| `clickDuration` | `string` \| `number` | No | Length of click animation (default `0.3s`). Pins position during the click. |
| `rippleColor` | `string` | No | Custom ripple color for this specific click action. |

### D. Supported Cursor Types & Hotspots

| Type | Visual Glyph | Hotspot Anchor |
| :--- | :--- | :--- |
| `"default"` | Bibata arrow pointer (`left_ptr`) | Tip vertex `(60, 23)` |
| `"pointer"` | Pointing hand | Fingertip apex `(114, 30)` |
| `"text"` | I-beam text selector | Ink center `(128, 128)` |
| `"grab"` | Open hand | Palm center `(127, 128)` |
| `"grabbing"`| Closed fist | Grip center `(128, 128)` |
| `"move"` | 4-directional cross arrows | Center `(127, 128)` |
| `"pencil"` | Drawing stylus / marker | Writing corner `(43, 216)` |
| `"question"`| Arrow with help question mark | Ink center `(115, 127)` |
| `"wait"` | Spinning progress wheel | Center `(128, 128)` |
| `"watch"` | Arrow pointer with dial clock | Arrow tip `(82, 28)` |
| `"none"` | Invisible pointer | Hotspot active; ripples still trigger |

> [!NOTE]
> Waypoint `(x, y)` coordinates denote the cursor's **click hotspot** (tip vertex), not its top-left corner. When switching types mid-flight (e.g. from `default` to `pointer`), the tip stays glued to the target coordinate without jumping.

---

## 4. `callout` Node

The `callout` node renders spotlight annotations: a target dot with a pulsating halo ring, a leader line, and a text label bubble.

### A. Minimal Examples

#### Direct Node Targeting
```json
{
  "tag": "callout",
  "attrs": {
    "target": "#demo_card",
    "anchor": "top-right",
    "offset": [24, -16],
    "title": "Sub-Pixel Geometry",
    "text": "Anchored dynamically to #demo_card",
    "color": "#38bdf8"
  }
}
```

#### Explicit / Percentage Coordinates
```json
{
  "tag": "callout",
  "attrs": {
    "text": "Peak Revenue ($1.42M)",
    "x": "75%",
    "y": "40%",
    "color": "#38bdf8",
    "fontSize": 20
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `text` | `string` | *(required)* | Plain annotation text string. Bubbles automatically wrap long labels. |
| `target` | `string` | `null` | Target element ID (e.g. `"#card_id"` or `"card_id"`). Resolves target pin coordinates dynamically from computed layout bounds. |
| `anchor` | `string` | `"top-right"` | Pin location on target element: `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"`, `"top"`, `"bottom"`, `"left"`, `"right"`, `"center"`. |
| `offset` | `[number, number]` | `[0, 0]` | Coordinate pixel offset `[dx, dy]` from target anchor or coordinate. |
| `x` / `y` | `number` \| `string` | *(required if no target)* | Target point coordinates in scene pixels or percentages (e.g. `"75%"`). |
| `labelX` / `labelY`| `number` \| `string` | *auto* | Label bubble anchor in scene pixels or percentages. If omitted, calculated relative to target (§C). |
| `title` | `string` | `""` | Optional bold heading displayed inside the bubble above `text`. |
| `color` | `string` | `"#38bdf8"` | Accent color for leader line, target dot, halo ring, and bubble border. |
| `lineWidth` | `number` | `2` | Leader line and halo ring stroke thickness in pixels. `0` disables the line. |
| `dotRadius` | `number` | `6` | Radius in pixels for the center target dot. (Halo ring is `dotRadius + 5`). |
| `fontSize` | `number` | `20` | Label typography font size in pixels. Overridden by `style.fontSize` when set. |

### C. Auto-Anchor & Flip Logic

When `labelX` and `labelY` are omitted, the engine positions the bubble automatically:
- **Default Position**: 110 pixels above the target point `(x, y - 110)`.
- **Top Edge Flip**: If the target point sits within 170 pixels of the top frame boundary (`y < 170`), the bubble automatically flips to **110 pixels below** the target `(x, y + 110)`.

---

## 5. `compare` Node

The `compare` node composites two child scenes with an interactive before/after split slider, customizable divider line, central handle, and corner labels.

### A. Minimal Example

```json
{
  "tag": "compare",
  "attrs": {
    "position": 0.5,
    "direction": "horizontal",
    "beforeLabel": "ORIGINAL",
    "afterLabel": "ENHANCED",
    "dividerColor": "#ffffff",
    "dividerWidth": 3
  },
  "children": [
    {
      "tag": "img",
      "attrs": { "src": "assets/photo_before.jpg" },
      "style": { "width": "100%", "height": "100%", "objectFit": "cover" }
    },
    {
      "tag": "img",
      "attrs": { "src": "assets/photo_after.jpg" },
      "style": { "width": "100%", "height": "100%", "objectFit": "cover" }
    }
  ],
  "style": {
    "width": "1280px",
    "height": "720px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `position` | `number` | `0.5` | Divider split ratio from `0.0` to `1.0`. **Animatable** via property animations (§C). |
| `direction` | `string` | `"horizontal"` | Wipe axis: `"horizontal"` (before = left, after = right) or `"vertical"` (before = top, after = bottom). |
| `beforeLabel` | `string` | `null` | Label text for the top-left corner pill. Omit or pass `""` to hide. |
| `afterLabel` | `string` | `null` | Label text for the top-right corner pill. Omit or pass `""` to hide. |
| `dividerColor` | `string` | `"#ffffff"` | Fill color for the divider line and central handle disc. |
| `dividerWidth` | `number` | `3` | Thickness of the divider line in pixels. `0` hides the line while keeping the handle disc. |
| `showHandle` | `boolean` | `true` | Draw the 34px handle disc with chevrons at the divider position. Set `false` (optionally with `dividerWidth: 0` and no labels) for a perfectly clean wipe edge — nothing covers text/code layers. |
| `gutter` | `number` | `8` | Seam gutter half-width in px: each layer insets this far from the divider so glyphs are never sliced mid-stroke at rest frames. Collapses automatically at `position` 0/1 (full-bleed single-layer frames). Set `0` for a hard edge-to-edge wipe. |

### C. Layer Compositing & Animated Split Wipes

The `compare` node requires **exactly two child nodes** `[before, after]`:
1. The **after** child renders full-bleed into the container.
2. The **before** child renders into the container clipped by the divider threshold (`[0, width * position]` horizontally), minus the `gutter` inset on each side of the seam.
3. Divider chrome (line, 34px handle disc with chevrons `◂ ▸`, and corner pills) is drawn on top.

To create an animated split reveal, tween `attrs.position`:

```json
"animations": [
  {
    "trigger": "0.5s",
    "duration": "3.0s",
    "easing": "easeInOutCubic",
    "properties": {
      "attrs.position": {
        "from": 0.1,
        "to": 0.9
      }
    }
  }
]
```

### D. Layout Constraints & Best Practices

> [!IMPORTANT]
> **Intended for Full-Bleed Media (Images, Canvas, Full-Bleed SVGs)**:
> The `compare` node renders both child nodes with identical full-bounding-box dimensions (`width: "100%"`, `height: "100%"`) and clips them along the sliding divider line.
>
> **Do NOT use `compare` for side-by-side flex text cards or asymmetrical padding hacks**:
> Attempting to push text inside `compare` children using extreme or percentage paddings (e.g. `padding: "40px 52% 40px 48px"`) causes the Taffy layout engine to collapse the available text container width towards zero, forcing text to wrap vertically character-by-character.
>
> **Recommended Alternative for Comparing UI Cards / Bento Stages**:
> To compare two text/UI cards side-by-side (e.g. *Legacy vs Modern*, *Feature A vs Feature B*), use a standard **2-Up Comparative Bento Stage** with Flexbox instead of `compare`:
> ```json
> {
>   "tag": "div",
>   "style": {
>     "display": "flex",
>     "flexDirection": "row",
>     "gap": "32px",
>     "width": "100%",
>     "height": "100%"
>   },
>   "children": [
>     { "tag": "div", "style": { "flex": 1, "padding": "32px", "borderRadius": "16px", "backgroundColor": "#181825" }, "children": [ ... ] },
>     { "tag": "div", "style": { "flex": 1, "padding": "32px", "borderRadius": "16px", "backgroundColor": "#1e1e2e" }, "children": [ ... ] }
>   ]
> }
> ```
> Reserve `compare` strictly for before/after visual proof: full-bleed photos, shader render comparisons, resolution enhancements, or full-viewport canvas drawings.

