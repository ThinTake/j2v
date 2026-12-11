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

---

## 6. `presenter` Node

The `presenter` node directs human-style explanations: pointing, tracing lines, circling / underlining / boxing elements with tip-locked ink, connecting two elements with a curved arrow, and resting out of the way. Pointer motion uses Fitts's-law travel windows with `cubic-bezier(0.22, 1.0, 0.36, 1.0)` easing plus deterministic `humanize` micro-drift, so parallel Skia workers render frames out of order with pure `frame = f(t)` evaluation.

### A. Minimal Example

```json
{
  "tag": "presenter",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "attrs": {
    "tool": "pencil",
    "color": "#F97316",
    "size": 36,
    "strokeWidth": 3.5,
    "roughness": 1.4,
    "humanize": 0.6,
    "seed": 42,
    "actions": [
      { "at": "vo@word:latency", "do": "point", "target": "#kpi-latency", "anchor": "center" },
      { "at": "vo@word:spikes + 0.1s", "do": "circle", "target": "#kpi-latency", "padding": 8 },
      { "at": "vo@word:handler", "do": "trace", "target": "#api-code:line(4)", "ink": "underline" },
      { "at": "vo@word:chart", "do": "connect", "from": "#kpi-latency", "to": "#p99-chart" },
      { "at": "vo@word:thanks", "do": "rest" }
    ]
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `tool` | `string` | `"pencil"` | Pointer tool: `"pencil"` \| `"pointer"` \| `"default"` \| `"laser"` \| `"highlighter"` \| `"none"`. `laser` renders a glowing core + halo + 6-sample fading trail; `none` hides the pointer (ink still paints). |
| `color` | `string` | `"#F97316"` | Primary ink & laser color. |
| `pointerColor` | `string` | `"#FFFFFF"` | Bibata cursor body fill override. |
| `pointerBorder` | `string` | `"#0F172A"` | Bibata cursor outline override. |
| `size` | `number` | `34` | Pointer glyph size in px. |
| `strokeWidth` | `number` | `3.5` | Ink stroke width in px. |
| `roughness` | `number` | `1.4` | Hand-drawn wobble (`0.0` = clean). Ink uses `roughness`, `seed`, `iterations: 2`. |
| `humanize` | `number` | `0.5` | Organic drift & arc intensity `0.0..1.0`. `0` disables micro-drift and travel-arc bow. |
| `seed` | `integer` | `42` | Deterministic PRNG seed (travel-arc sign, ink wobble, drift phase). |
| `autoHide` | `string` \| `number` | `null` | Fade pointer out after idle hold > `autoHide` (e.g. `"1.5s"`). |
| `actions` | `array` | `[]` | Ordered gesture list (§C). `at` / `until` accept full timeline expressions (`"vo@word:latency"`, `"1.5s"`, `"45f"`), resolved to scene-relative seconds. |

### C. Action Fields (`attrs.actions[*]`)

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `at` | `string` \| `number` | **Yes** | Action start (timeline expression). |
| `until` | `string` \| `number` | `null` | Action end; overrides `duration`. |
| `duration` | `string` \| `number` | verb default | Explicit draw/hold length. Defaults: `point 0.0s`, `tap 0.35s`, `trace 1.0s`, `circle`/`box`/`underline`/`bracket`/`cross 0.75s`, `connect 0.65s`, `rest 0.45s`. |
| `do` | `string` | `"point"` | Verb: `point` \| `tap` \| `trace` \| `circle` \| `box` \| `underline` \| `bracket` \| `cross` \| `connect` \| `rest`. |
| `tool` | `string` | node `tool` | Per-action pen override (`"pencil"` \| `"pointer"` \| `"default"` \| `"laser"` \| `"highlighter"` \| `"none"`). The pen swaps exactly at the action's `at` with a quick scale-pop; travel into the action keeps the previous pen. Use `"tool": "none"` for ghost ink with no visible pointer. |
| `target` | `string` | `null` | Target element with optional sub-target (§D): `"#card"`, `"#code:line(4)"`, `"#copy:text(\"0.48ms\")"`. |
| `anchor` | `string` | `"center"` | Anchor on target for `point`/`tap`: `"center"`, `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"`, `"top"`, `"bottom"`, `"left"`, `"right"`. |
| `offset` | `[number, number]` | `[0, 0]` | Pixel offset `[dx, dy]` from anchor / target. |
| `from` / `to` | `string` | `null` | `connect` endpoints (closest edge-centers linked with a curved arrow; `curve > 0` bows left, `< 0` bows right). |
| `ink` | `string` | `"none"` | `trace` ink: `"none"` \| `"underline"` \| `"highlight"` (horizontal midline band). Ink verbs keep paint by default. |
| `color` | `string` | node `color` | Per-action ink override. |
| `keepInk` | `boolean` | `true` for ink verbs | Keep stroke visible after the action ends. |
| `fadeAfter` | `string` \| `number` | `null` | Fade kept ink out over `0.5s` starting `fadeAfter` after action end. |
| `padding` | `number` | `8` | Outset around target rect in px for ink verbs. |
| `curve` | `number` | `0.25` | Arc curvature for `connect` / travel bows. |

Verb behavior:
- `point`: hover with `micro_drift(t, seed, humanize)` until the next action departs (Fitts travel window `[t_k - dt.min(gap), t_k]`, `dt = (0.22 + 0.00035 * d).clamp(0.25, 0.75)`).
- `tap`: click dip `scale 1.0 -> 0.85 -> 1.0` + ripple.
- `trace`: sweeps the tip across `target` (`rect.bottom + 4` for `underline`, vertical midline for `highlight`). When `ink` is set the tip locks to the ink stroke (a multi-line range inks every line in order and the tip travels line by line); with `ink: "none"` it sweeps straight from entry to exit.
- `circle`, `box`, `underline`, `bracket`, `cross`: builds a `StrokePath` via `build_rect_stroke_path` on `rect.with_outset(padding)`; tip locks to `stroke.sample_at(eased_p)`.
- `connect`: builds a `StrokePath` via `build_connector_stroke_path` (shaft + arrowhead); tip locks to the leading edge.
- `rest`: fades the pointer out in place over its duration (`0.45s` default, opacity `1.0 -> 0.0`), staying where the previous gesture ended (`keepInk` strokes stay).
- `tool` switching: an action-level `"tool"` swaps the pen exactly at that action's `at` with a quick scale-pop. Travel into the action still uses the previous pen, so author the switch on the word where the new pen should start drawing. Pair `"ink": "highlight"` traces with `"tool": "highlighter"` for the nib visual.

### D. Shared Sub-Element Target Selector (`#id:subtarget`)

`<presenter>`, `<cursor>`, and `<callout>` share one resolver (`crates/j2v-render/src/target.rs`). Both `"#api-code:line(4)"` and `"api-code:line(4)"` parse identically. 1-based indexing for humans; `0` or out-of-bounds returns `None` and the caller falls back gracefully (never panics).

| Syntax | Example | Resolves to |
| :--- | :--- | :--- |
| `#id` (whole) | `"#kpi-latency"` | Node layout rect. |
| `#id:line(n)` | `"#code:line(4)"` | 1-based code line `n` (`line_height = fontSize * 1.55`, header chrome + padding + scroll offset). |
| `#id:lines(a..b)` | `"#code:lines(4..6)"` | Inclusive 1-based line range. |
| `#id:text("...")` | `"#copy:text(\"latency\")"` | First case-insensitive substring match in `p`/`h1`-`h6`/`span`/`div`/`li` via Skia paragraph rects. |
| `#id:row(r)` | `"#tbl:row(2)"` | 1-based table row (`0` = header), even-split from table attrs + node rect. |
| `#id:cell(r,c)` | `"#tbl:cell(2,1)"` | 1-based `(row, col)` cell. |
| `#id:#svg_id` | `"#diagram:#db_node"` | Nested SVG element `id`, mapped from `viewBox` space into the node rect via `objectFit`. Tracks moving SMIL-animated elements live across frames (respecting `smil`, `speed`, `timeOffset`, and `onFrame`-baked `time`). |
| `#id:nodeId` | `"#arch:api"` | Sub-node box inside a `<diagram>` / `<flow>` node. |
| `#id:from->to` | `"#arch:api->db"` | Directed edge bounding rect inside a `<diagram>` / `<flow>` node. |

> [!NOTE]
> `presenter` renders as a scene overlay (like `cursor`/`callout`): never clip it to a `0x0` box, and target coordinates are rebased by the scene origin so nested padded containers resolve correctly.

---

### E. Narration Pacing — Let Every Gesture Finish

Gestures are anchored to words (`"at": "vo@word:latency"`), but ink draws in **seconds**. If two anchors land closer together than draw + travel time, the pointer visibly jumps (travel windows clamp to the available gap) even though ink always completes over its own `duration`.

**Gap rule**: space consecutive `at` anchors by at least **draw `duration` + ~0.3s travel**. At the default narration pace (~150 WPM / 2.5 words per second) that means **~4–5 words between gesture anchors**:

```json
{ "at": "vo@word:latency", "do": "point", "target": "#kpi-latency" },
{ "at": "vo@word:spikes", "do": "circle", "target": "#kpi-latency", "padding": 8 },
{ "at": "vo@word:handler", "do": "trace", "target": "#api-code:line(4)", "ink": "underline" }
```

- `point` holds for free (`duration 0.0s`), so it needs no gap after it — only travel *into* the next gesture (~0.25–0.75s by distance).
- Ink verbs (`circle`/`box`/`underline`/`bracket`/`cross` 0.75s, `trace` 1.0s, `connect` 0.65s, `tap` 0.35s) always paint to completion even when the pointer departs early; only the pointer's travel compresses.
- A multi-line `trace` draws every line inside one `duration` — budget ~1.5–2.0s (or an explicit `"duration"`) for ranges of 3+ lines so the tip doesn't rush.
- Put `rest` on the **final word** (`"thanks"`) and keep the presenter at `"duration": "until:vo@end + 0.5s"` so the 0.45s fade-out completes on screen inside the scene tail.
- Exact aligner timings can shift words ±0.3s versus the offline estimate — keep a word of margin around tight sequences, then verify with `j2v frame -t "vo@word:<anchor> + 0.4s" --inspect-overlay` and the settled-frame spot-checks in `agent/review-and-qa.md`.

