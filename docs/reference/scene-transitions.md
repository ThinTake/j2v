# Scene Transitions Reference

This document provides a comprehensive technical specification of scene transitions in the J2V engine, detailing the cut overlap timing model, the 27 transition presets (26 standard built-ins + `shader` supporting 25 curated GL-Transitions and custom GLSL), shared-element Magic Move (`morphId` / `preset: "morph"`), parametric mask controls, deterministic procedural seeding, and the project outro transition.

---

## 1. Scene Transition Mental Model

In J2V, a scene transition answers one question: **how does this scene arrive?**

Every transition is declared on the incoming scene via `scene.transition`. It governs the transition from the outgoing scene into the incoming scene.

```mermaid
flowchart LR
    subgraph Timeline["Timeline (Global Time)"]
        direction LR
        SceneA["Scene A (Outgoing)"]
        SceneB["Scene B (Incoming)"]
        Overlap["Cut Overlap Window (Shared)"]
    end
    SceneA -.-> Overlap
    Overlap -.-> SceneB
```

### Architectural Principles

1. **One Cut, One Effect**: J2V intentionally eliminates conflicting `exit` and `entrance` effect pairs between consecutive scenes. Exactly one composite effect operates across the cut window.
2. **Shared Overlap Window**: Cut duration is **shared**, not appended. Scene B begins rendering $D_{\text{overlap}}$ seconds before Scene A reaches its authored duration.
3. **Hardware-Free Skia Compositing**: Transition blends are executed directly on CPU raster surfaces (or GPU Vulkan/Metal contexts) without a headless browser.

---

## 2. Transition Hierarchy

Transitions exist at three distinct timeline points:

| Scope | Property | Operates Over | Visual Effect |
| :--- | :--- | :--- | :--- |
| **Scene 1 (Head)** | `scenes[0].transition` | Initial window of Scene 1 | Blends from `project.meta.background` into Scene 1. |
| **Scenes 2+ (Inter-Scene)** | `scenes[i].transition` | Overlap window of Scene $i-1$ and Scene $i$ | Blends outgoing Scene $i-1$ into incoming Scene $i$. |
| **Project Outro (Tail)** | `project.outro` | Trailing window of the final scene | Blends from final scene into `project.meta.background`. |

---

## 3. Timeline & Overlap Semantics

### Overlap Clamping Invariant

To ensure that transitions cannot swallow adjacent scenes or reverse the global timeline DAG, the engine clamps overlap duration:

$$\text{overlap} = \min\left(D_{\text{transition}}, \, 0.5 \times D_{\text{previous}}, \, 0.5 \times D_{\text{current}}\right)$$

- For Scene 1, overlap is clamped to $\min(D_{\text{transition}}, 0.5 \times D_{\text{scene1}})$.
- For `project.outro`, overlap is clamped to $\min(D_{\text{transition}}, 0.5 \times D_{\text{last\_scene}})$.
- If $D_{\text{transition}} \le 0$ or the preset is `"cut"`, overlap is strictly `0.0`.

### Total Video Duration Formula

Because transition overlap is subtracted from the timeline:

$$\text{Duration}_{\text{total}} = \sum_{i=0}^{N-1} \text{Duration}(\text{Scene}_i) - \sum_{i=1}^{N-1} \text{Overlap}(\text{Scene}_i)$$

> [!IMPORTANT]
> **Visual Handles**:
> Because incoming scenes begin rendering during the overlap window, key elements (titles, logos, chart annotations) should not sit at the very start or end of a scene without a safety margin. Allow a 0.5s–0.8s handle for transitions to resolve cleanly.

---

## 4. `SceneTransition` Schema

The `SceneTransition` struct (`crates/j2v-types/src/scene.rs`) defines the JSON schema for scene transitions and project outros.

```json
{
  "id": "scene-2",
  "duration": "5s",
  "transition": {
    "preset": "diagonalWipe",
    "duration": "0.8s",
    "easing": "easeInOut",
    "angle": 45.0,
    "feather": 0.25,
    "seed": 42
  },
  "nodes": []
}
```

### Parameter Reference

| Property | Type | Default | Valid Range | Description |
| :--- | :--- | :--- | :--- | :--- |
| `preset` | `string` | `"fade"` | 27 Presets | Preset identifier (see §5, §10 & §11). Unknown names throw a validation error. |
| `duration` | `string` | `"0.5s"` | $> 0$ | Overlap duration (`"0.8s"`, `"800ms"`, `"24f"`). Subject to clamping. |
| `easing` | `string` | Per preset | Named / Bézier | Curve applied to cut progress $p \in [0, 1]$. |
| `count` | `integer` | Per preset | $1 \le n \le 128$ | Slat count (`blinds`), stroke bands (`paintBrush`), drops (`liquidDrops`), or slices (`glitch`). |
| `angle` | `number` | `45.0` | Any (degrees) | Angle of travel for `diagonalWipe` / `wipeDiagonal`. |
| `feather` | `number` | `0.15` | $0.0 \le f \le 1.0$ | Soft-edge gradient blur width for `diagonalWipe`. |
| `direction` | `string` | `"horizontal"` | `"horizontal"` \| `"vertical"` | Orientation for `blinds` slats. |
| `intensity` | `number` | `0.7` | $0.0 \le i \le 1.0$ | Distortion amplitude for `glitch`, `glitchReveal`, and `liquidStreaks`. |
| `color` | `string` | Per preset | CSS color (`#rrggbb`, named, `rgb()`) | Solid paint for `inkDrop` (falling drop + rim) and `blockReveal` (band/block). Without it, `inkDrop` renders a clean incoming-scene bubble and `blockReveal` falls back to `#111111`. |
| `seed` | `integer` | Scene ID hash | 64-bit unsigned | Deterministic seed for procedural shaders and geometric layouts. |
| `glTransition` | `string` | `null` | 25 Bundled Names | Embedded curated GL-Transition (`preset: "shader"`), e.g. `"crosszoom"`, `"burn"`, `"swirl"`, `"doomScreen"`. |
| `src` | `string` | `null` | File path | Relative path to a custom `.glsl` transition file (`preset: "shader"`). |
| `glsl` | `string` | `null` | Inline source | Inline GLSL transition shader code adhering to `vec4 transition(vec2 uv)`. |
| `uniforms` | `object` | `{}` | Key-value map | Custom uniform parameters passed directly to the transition shader. |

---

## 5. Catalog of 26 Standard Built-in Presets

Presets fall into four categories: **Basic Cuts**, **Slides & Wipes**, **Procedural & Graphic Masks**, and **Shared-Element Magic Move**. (For custom fragment shader and GL-Transitions, see [§10. Custom GLSL & GL-Transitions](#10-custom-glsl--gl-transitions-preset-shader). For Magic Move interpolation math, see [§11. Shared-Element Magic Move](#11-shared-element-magic-move-morphid--preset-morph).)

### 1. Basic Cuts

| Preset | Aliases | Default Easing | Description |
| :--- | :--- | :--- | :--- |
| `cut` | — | `linear` | Instant switch at the boundary. Overlap is strictly zero; `duration` is ignored. |
| `fade` | `crossfade` | `easeInOut` | Standard linear crossfade. Scene A holds while Scene B fades in over top. |
| `dissolve` | — | `easeOut` | Film-style dissolve with a gentle non-linear S-curve. |
| `fadeToBlack` | — | `easeInOut` | Dips fully to solid black at the 50% midpoint ($p=0.5$), then fades up into Scene B. |
| `zoomIn` | — | `easeInOut` | Scene A remains static while Scene B enters scaled down from $1.5\times$ to $1.0\times$ with an opacity fade. |
| `zoomOut` | — | `easeInOut` | Scene A scales down from $1.0\times$ to $0.5\times$ with a fade-out while Scene B scales up from $0.5\times$ to $1.0\times$. |

---

### 2. Slides & Wipes

All slide transitions perform full-frame compositing where both outgoing and incoming scenes remain 100% opaque.

| Preset | Aliases | Default Easing | Transform / Clip Geometry | Description |
| :--- | :--- | :--- | :--- | :--- |
| `slideLeft` | — | `easeInOut` | A: $-W \cdot E(p)$, B: $W \cdot (1 - E(p))$ | Horizontal push: Scene A exits left while Scene B enters from right. |
| `slideRight` | — | `easeInOut` | A: $+W \cdot E(p)$, B: $-W \cdot (1 - E(p))$ | Horizontal push: Scene A exits right while Scene B enters from left. |
| `slideUp` | — | `easeInOut` | A: $-H \cdot E(p)$, B: $H \cdot (1 - E(p))$ | Vertical push: Scene A exits upward while Scene B enters from bottom. |
| `slideDown` | — | `easeInOut` | A: $+H \cdot E(p)$, B: $-H \cdot (1 - E(p))$ | Vertical push: Scene A exits downward while Scene B enters from top. |
| `wipeLeft` | — | `easeInOut` | $\text{Rect}(0, 0, W \cdot E(p), H)$ | Hard linear reveal growing horizontally from the left border. |
| `wipeRight` | — | `easeInOut` | $\text{Rect}(W \cdot (1 - E(p)), 0, W \cdot E(p), H)$ | Hard linear reveal growing horizontally from the right border. |
| `wipeUp` | — | `easeInOut` | $\text{Rect}(0, H \cdot (1 - E(p)), W, H \cdot E(p))$ | Hard linear reveal growing vertically from the bottom edge upward. |
| `wipeDown` | — | `easeInOut` | $\text{Rect}(0, 0, W, H \cdot E(p))$ | Hard linear reveal growing vertically from the top edge downward. |
| `diagonalWipe` | `wipeDiagonal` | `easeInOut` | Linear gradient mask along `angle` | Diagonal frontier travel with tunable soft edge (`feather`). |

---

### 3. Procedural & Graphic Transitions

Procedural transitions use mathematical geometries and pseudo-random noise fields to build clip paths and shaders.

| Preset | Default Easing | Key Parameters | Description |
| :--- | :--- | :--- | :--- |
| `blinds` | `easeInOut` | `count` (2–64, def: 8), `direction` | Venetian blinds. Rectangular slats open with staggered timing. Vertical slats open left-to-right; horizontal slats open from center outward. |
| `pixelate` | `easeOut` | `seed` | Coarse mosaic pixelation. Both scenes quantize into large cells; cells flip from A to B based on a deterministic hash threshold. |
| `paintBrush` | `easeInOut` | `count` (1–8, def: 3), `seed` | Horizontal brush stroke bands sweep left-to-right. Includes fibrous bristle fringes and dry-brush scratch flicks. |
| `liquidStreaks` | `easeInOut` | `intensity` (0–1, def: 0.7), `seed` | Vertical displacement strips with sinusoidal wave offsets. Wave amplitude peaks at mid-cut ($p=0.5$) and resolves cleanly to Scene B. |
| `liquidDrops` | `easeInOut` | `count` (1–64, def: 7), `seed` | Expanding circular droplets with surface-tension rims pop in with staggered delays until their union covers the entire frame. |
| `glitch` | `linear` | `intensity` (0–1, def: 0.7), `count` (4–128, def: 24), `seed` | Horizontal slice displacement, red/cyan chromatic aberration ghosts, and scanline noise. Ramps in intensity and snaps to clean Scene B. |
| `glitchReveal` | `linear` | `intensity` (0–1, def: 0.7), `count` (4–128, def: 24), `seed` | Symmetrical glitch chaos peaking at $p=0.5$ and resolving to clean frames at both endpoints ($p=0$ and $p=1$). |
| `pageTurn` | `easeInOut` | — | 2D corner curl geometry traveling diagonally from top-right to bottom-left, complete with fold shadow and backface flap. |
| `inkDrop` | `linear` (timing is choreographed; `easing` is ignored) | `color`, `seed` | A single hero drop falls with a gravity ease from above the frame, lands at ~42% height, then expands as a circle until it covers the frame. `color` paints the falling drop and a thin rim; without it the bubble shows the incoming scene directly. |
| `blockReveal` | `linear` (timing is choreographed; `easing` is ignored) | `color` | A solid band sweeps in from the left at heading height, expands vertically to a fullscreen color hold, then slides off to the right revealing the incoming scene beneath. Defaults to `#111111` without `color`. |
| `morph` | `linear` (fixed `cubic-bezier(0.22, 1.0, 0.36, 1.0)` runs internally; `easing` is ignored) | `duration` only | Shared-element Magic Move. Nodes sharing `morphId` across the cut interpolate as one element (see §11); all other layers crossfade as the base. |

---

## 6. Parameter Tuning Matrix

The table below summarizes which optional parameters apply to each transition preset:

| Preset | `count` | `direction` | `angle` | `feather` | `intensity` | `color` | `seed` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `cut`, `fade`, `crossfade`, `dissolve` | — | — | — | — | — | — | — |
| `fadeToBlack`, `zoomIn`, `zoomOut` | — | — | — | — | — | — | — |
| `slideLeft`, `slideRight`, `slideUp`, `slideDown` | — | — | — | — | — | — | — |
| `wipeLeft`, `wipeRight`, `wipeUp`, `wipeDown` | — | — | — | — | — | — | — |
| `diagonalWipe` / `wipeDiagonal` | — | — | **Yes** | **Yes** | — | — | — |
| `blinds` | **Yes** (slats) | **Yes** | — | — | — | — | — |
| `pixelate` | — | — | — | — | — | — | **Yes** |
| `paintBrush` | **Yes** (bands) | — | — | — | — | — | **Yes** |
| `liquidStreaks` | — | — | — | — | **Yes** | — | **Yes** |
| `liquidDrops` | **Yes** (drops) | — | — | — | — | — | **Yes** |
| `glitch` / `glitchReveal` | **Yes** (slices)| — | — | — | **Yes** | — | **Yes** |
| `pageTurn` | — | — | — | — | — | — | — |
| `inkDrop` | — | — | — | — | — | **Yes** | **Yes** |
| `blockReveal` | — | — | — | — | — | **Yes** | — |
| `morph` | — | — | — | — | — | — | — |
| `shader` | — | — | — | — | — | — | *(custom)* |

> [!NOTE]
> The `shader` preset is parameterized via `glTransition` (selecting from 25 bundled GL-Transitions, with short aliases `"circle"` and `"doom"`), custom `.glsl` file (`src`), or inline source (`glsl`), plus an open-ended `uniforms` map (e.g. `amplitude`, `speed`, `strength`, `radius`, `bars`, `color`) rather than the fixed procedural parameters in the matrix above. If custom shaders declare a `seed` uniform, it can also be supplied via `uniforms.seed`. See [§10. Custom GLSL & GL-Transitions](#10-custom-glsl--gl-transitions-preset-shader).

---

## 7. Deterministic Procedural PRNG Architecture

To guarantee that video renders are **100% reproducible and byte-identical across runs, threads, and operating systems**, J2V avoids system random number generators (`rand::thread_rng`).

### Hash Function (`hash01`)

All procedural variations (bristle paths, droplet radii, glitch slice heights, and mosaic flips) compute via `j2v-animation::transition::hash01`:

```rust
pub fn hash01(seed: u64, index: u64, salt: u64) -> f32 {
    let mut z = seed
        .wrapping_add(index.wrapping_mul(0x9E3779B97F4A7C15))
        .wrapping_add(salt.wrapping_mul(0xBF58476D1CE4E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    ((z >> 11) as f64 / ((1u64 << 53) as f64)) as f32
}
```

### Seed Fallback Strategy

When a transition omits the `seed` property:
1. **Scene Transitions**: The seed defaults to the **64-bit FNV-1a hash** of the incoming scene's `id`.
2. **Project Outro**: The seed defaults to the FNV-1a hash of `"outro"`.

This ensures distinct, reproducible patterns for each cut without manual seed configuration.

---

## 8. Project Outro Transition

The `outro` field at the project root defines the video conclusion, transitioning the final scene into the project background (`project.meta.background`).

```json
{
  "version": "1.0",
  "meta": {
    "title": "Outro Demo",
    "background": "#000000"
  },
  "outro": {
    "preset": "fadeToBlack",
    "duration": "0.8s",
    "easing": "easeInOut"
  },
  "scenes": [
    { "id": "final-scene", "duration": "4s", "nodes": [] }
  ]
}
```

- Plays during the final $D_{\text{outro}}$ seconds of the last scene.
- Clamped to half of the last scene's duration: $\min(D_{\text{outro}}, 0.5 \times D_{\text{last}})$.
- Compatible with all presets (e.g., `fadeToBlack`, `zoomOut`, `slideDown`, `shader`).

---

## 9. CLI Inspection & Diagnostic Commands

Use the J2V CLI to inspect transition timings and verify rendered frames:

```powershell
# 1. Print resolved scene timings, overlap windows, and total project duration in JSON
j2v duration project.json --json

# 2. Extract single keyframe at the exact midpoint of a scene cut
j2v frame project.json -t 4.25s -o cut_midpoint.png

# 3. Generate a contact sheet filmstrip spanning the transition window
j2v strip project.json -n 8 -c 4 -o transition_filmstrip.png
```

---

## 10. Custom GLSL & GL-Transitions (`preset: "shader"`)

J2V supports custom scene transition shaders adhering to the open **[GL-Transitions specification](https://gl-transitions.com)** (`vec4 transition(vec2 uv)`).

### A. Usage with Curated Built-in Transitions

You can specify any of the 25 bundled GL-Transitions directly by name without external files:

```json
{
  "transition": {
    "preset": "shader",
    "glTransition": "ripple",
    "duration": "0.8s",
    "uniforms": {
      "amplitude": 35.0,
      "speed": 10.0
    }
  }
}
```

### B. Usage with Custom `.glsl` File or Inline Source

```json
{
  "transition": {
    "preset": "shader",
    "src": "transitions/custom-wipe.glsl",
    "duration": "0.7s",
    "uniforms": {
      "smoothness": 0.2
    }
  }
}
```

### C. Curated Bundled Transitions List

| Name | Aliases | Effect Description |
| :--- | :--- | :--- |
| `ripple` | — | Sinusoidal radial water ripple expanding outwards |
| `burn` | — | Color luminance burn dissolve |
| `dreamy` | — | Soft dreamlike crossfade |
| `crosszoom` | — | Zoom blur in/out crossfade |
| `swirl` | — | Rotational vortex twist |
| `morph` | — | Chromatic displacement morph |
| `wind` | — | Horizontal particle wind streaks |
| `circlecrop` | `circle` | Expanding radial iris reveal |
| `hexagonalize` | — | Hexagonal pixelate mosaic |
| `doomScreen` | `doom` | Classic Doom vertical melting bars |
| `waterdrop` | — | Expanding droplet ripple |
| `directionalwarp` | — | Angled motion warp |
| `kaleidoscope` | — | Symmetrical kaleidoscopic reflection |
| `pixelize` | — | Block pixelate mosaic dissolve |
| `cube` | — | 3D simulated cube rotation |
| `luma` | — | Luminance threshold wipe |
| `glitchMemories` | — | Chromatic block glitch displacement |
| `directionalwipe` | — | Smooth angled wipe |
| `angular` | — | Clock-hand radar sweep |
| `fadeColor` | — | Fade through solid color |
| `crossHatch` | — | Diagonally hatching grid reveal |
| `pinwheel` | — | Rotating pinwheel blades |
| `polar` | — | Polar coordinate swirl |
| `stereo` | — | Stereo 3D chromatic displacement |
| `wipe` | — | Linear directional wipe |

---

## 11. Shared-Element Magic Move (`morphId` / `preset: "morph"`)

Magic Move animates an element that exists in both scenes as one continuous object instead of crossfading two snapshots. Give the outgoing and incoming nodes the same `morphId`; during the cut the renderer interpolates the resolved Taffy box, `borderRadius`, and `backgroundColor`/`color` (Oklab), then crossfades the inner content on top.

```json
{
  "scenes": [
    {
      "id": "a", "duration": "2s",
      "nodes": [
        {"tag": "div", "id": "hero", "morphId": "title",
         "style": {"position": "absolute", "left": "600px", "top": "400px",
                   "width": "200px", "height": "120px",
                   "backgroundColor": "#2563EB", "borderRadius": "8px"}}
      ]
    },
    {
      "id": "b", "duration": "2s",
      "transition": {"preset": "morph", "duration": "1s"},
      "nodes": [
        {"tag": "div", "id": "hero", "morphId": "title",
         "style": {"position": "absolute", "left": "112px", "top": "72px",
                   "width": "200px", "height": "120px",
                   "backgroundColor": "#7C3AED", "borderRadius": "24px"}}
      ]
    }
  ]
}
```

### Triggering

| Incoming `transition.preset` | Shared `morphId`? | `duration` | Result |
| :--- | :---: | :---: | :--- |
| `morph` | yes or no | `> 0` | Magic Move runs (explicit). |
| `fade` / `dissolve` / any non-`cut` | yes | `> 0` | Magic Move auto-runs; base is that preset's blend. |
| any | no | `> 0` | Normal transition, no overlay. |
| `cut` | yes | any | No overlay (`cut` has zero overlap). |
| any | any | `0` | No overlay. |

`easing` is ignored on the `morph` path; progress always eases as fixed `cubic-bezier(0.22, 1.0, 0.36, 1.0)` (`j2v_animation::Easing::CubicBezier(0.22, 1, 0.36, 1)`).

### What interpolates at progress `p` (`e = cubic(0.22,1,0.36,1)(p)`)

- **Bounding rect:** `lerp(abs_bounds_a, abs_bounds_b, e)` from each scene's `ComputedSceneLayout` (`abs_node_bounds`, Taffy + HarfBuzz measurement).
- **`borderRadius`:** uniform `borderRadius` first, else mean of per-corner radii; `%` resolves against mean `(w+h)/2`.
- **`backgroundColor`/`color`:** Oklab lerp (`j2v_animation::lerp_color_oklab`); a missing side falls back to the present side so the morph never flashes through black.
- **Inner content:** leaf pairs render each node into offscreen Skia surfaces at `1-e` / `e` alpha, scaled into the interpolated rect and composited on top. Container pairs fall back to the interpolated background rect.

Non-matched nodes render through the normal base blend (`fade`/`dissolve` crossfade, default `0.5s`) with matched `morphId` nodes skipped in both passes (skip-list into `painter.rs`, AST never mutated), so endpoints never ghost.

### Authoring rules (`morphId`)

- Node field is `morphId` (camelCase; `morph_id` accepted). Trimmed, non-empty, case-sensitive.
- Must be **unique within a scene** (children recurse). Duplicates emit a validation warning at `/scenes/i/nodes/.../morphId` and the renderer pairs the first occurrence in document order.
- Pairing is by id across **adjacent** scenes only; unmatched ids render normally.
- See `examples/morph-magic-move-demo.json` for a runnable three-cut showcase (explicit `morph`, auto-trigger on `fade`, multi-pair + radius/color/content coverage).

> [!NOTE]
> The bundled GL-Transition named `"morph"` (`preset: "shader", glTransition: "morph"`) is unrelated chromatic-displacement shader noise. Shared-element Magic Move is `preset: "morph"` with `morphId` nodes — no `glTransition` involved.

