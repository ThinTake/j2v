# How-To: Configure Scene Transitions & Outros

This guide explains how to configure cinematic scene transitions (dissolves, directional wipes, blinds, liquid distortions, glitch effects, and page turns) and project outro animations.

---

## 1. The Transition Mental Model

In J2V, a transition answers one question: **How does this scene arrive?**

```
Scene A: |====================|
Scene B:              |====================|
                      ^^^^^^^^
               Transition Overlap Window
```

- **One cut, one effect**: A single transition governs the cut between Scene A and Scene B. There is intentionally no separate `in`/`out` pair fighting over the same pixels.
- **Shared Overlap**: Transition duration is shared, not added. A `0.8s` cut into Scene B means Scene B begins `0.8s` before Scene A ends.
- **Scene 1 Entrance**: A `transition` on the very first scene animates its entrance from the project background canvas.
- **Project Outro**: The `project.outro` object animates the tail of the final scene into the project background canvas.

---

## 2. Configuration Properties

Configure transitions using the `transition` object on a scene:

```json
"transition": {
  "preset": "blinds",
  "duration": "0.8s",
  "easing": "easeInOut",
  "count": 12,
  "direction": "horizontal"
}
```

### Reference Table:
| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | `"fade"` | The transition effect (see catalog below). |
| `duration` | `string` | `"0.5s"` | Length of the cut (e.g. `"0.8s"`, `"600ms"`, `"24f"`). Clamped to 50% of the shorter adjacent scene. |
| `easing` | `string` | *(per preset)* | Interpolation curve: `linear`, `ease`, `easeIn`, `easeOut`, `easeInOut`, or `cubic-bezier(x1, y1, x2, y2)`. |
| `count` | `number` | *(per preset)* | Number of slats (`blinds`), paint strokes (`paintBrush`), droplets (`liquidDrops`), or slices (`glitch`). |
| `angle` | `number` | `45.0` | Direction of travel in degrees for `diagonalWipe`. |
| `feather` | `number` | `0.15` | Edge softness for masks (`0.0` = crisp razor edge, `1.0` = ultra-soft blend). |
| `direction` | `string` | `"horizontal"` | Slat orientation for `blinds` (`"horizontal"` or `"vertical"`). |
| `intensity` | `number` | `0.7` | Effect displacement strength (`0.0` to `1.0`) for `glitch` and `liquidStreaks`. |
| `seed` | `number` | *(hash of id)* | Deterministic PRNG seed for procedural masks and glitch slices. |

---

## 3. Transition Preset Catalog

### A. Classic Blends & Transforms
- `cut`: Instantaneous switch (zero overlap).
- `fade` (or `crossfade`): Smooth linear crossfade between scenes (default).
- `dissolve`: Film-style soft dissolve.
- `fadeToBlack`: Fades Scene A to complete black mid-cut, then reveals Scene B.
- `slideLeft` / `slideRight` / `slideUp` / `slideDown`: Camera push where Scene B slides in, pushing Scene A away.
- `zoomIn`: Scene A holds while Scene B punches in from 1.5× scale.
- `zoomOut`: Scene A shrinks away while Scene B expands into view.

### B. Wipes & Geometric Masks
- `wipeLeft` / `wipeRight` / `wipeUp` / `wipeDown`: Crisp directional edge reveal.
- `diagonalWipe`: Soft-edged diagonal reveal. Supports `angle` (e.g. `45` or `135`) and `feather` (e.g. `0.3`).
- `blinds`: Venetian blind slats. Configure `count` (e.g. `8`) and `direction` (`"horizontal"` or `"vertical"`).
- `pixelate`: Coarse mosaic dissolve that flips pixels in stable pseudo-random blocks.

### C. Artistic & Procedural Distortions
- `paintBrush`: Multi-stroke brush reveal sweeping across the canvas with bristle jitter. Tune with `count`.
- `liquidStreaks`: Vertical fluid distortion that settles into a clean frame. Tune with `intensity`.
- `liquidDrops`: Expanding organic surface-tension droplets. Tune with `count`.
- `glitch`: RGB channel separation, horizontal slice displacements, and scanlines snapping into clean Scene B.
- `glitchReveal`: Mid-cut glitch chaos settling to clean frames on both boundaries.
- `pageTurn`: Simulated 2D corner curl with shadow and backface flap.
- `inkDrop`: A single paint drop falls from above, lands, and expands to cover the frame. Pass `color` (e.g. `"#C8102E"`) for the drop + rim; without it the bubble reveals Scene B directly.
- `blockReveal`: A solid `color` band sweeps in at heading height, expands to a fullscreen hold, then slides off revealing Scene B. See `examples/animations/` for runnable demos.
- `morph`: Shared-element Magic Move — nodes with the same `morphId` in adjacent scenes interpolate as one element (box + `borderRadius` + Oklab `backgroundColor`, content crossfade on top). See §4b below and `examples/morph-magic-move-demo.json`.

---

## 4. Complete Recipe: Multi-Scene Showcase with Outro

Save as `transition-showcase.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Transitions Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#000000"
  },
  "outro": {
    "preset": "fadeToBlack",
    "duration": "1.0s"
  },
  "scenes": [
    {
      "id": "scene-intro",
      "duration": "3.5s",
      "background": "#1e1b4b",
      "transition": {
        "preset": "zoomIn",
        "duration": "0.8s"
      },
      "nodes": [
        {
          "tag": "text",
          "content": "ACT I: THE BEGINNING",
          "style": {
            "fontSize": "56px",
            "fontWeight": 800,
            "color": "#818cf8",
            "left": "200px",
            "top": "480px"
          }
        }
      ]
    },
    {
      "id": "scene-feature",
      "duration": "4.0s",
      "background": "#0f172a",
      "transition": {
        "preset": "diagonalWipe",
        "duration": "0.9s",
        "angle": 45,
        "feather": 0.25,
        "easing": "easeInOut"
      },
      "nodes": [
        {
          "tag": "text",
          "content": "ACT II: DIAGONAL WIPE",
          "style": {
            "fontSize": "56px",
            "fontWeight": 800,
            "color": "#38bdf8",
            "left": "200px",
            "top": "480px"
          }
        }
      ]
    },
    {
      "id": "scene-climax",
      "duration": "3.5s",
      "background": "#18181b",
      "transition": {
        "preset": "glitch",
        "duration": "0.6s",
        "intensity": 0.8,
        "count": 32
      },
      "nodes": [
        {
          "tag": "text",
          "content": "ACT III: GLITCH PUNCH",
          "style": {
            "fontSize": "56px",
            "fontWeight": 800,
            "color": "#f43f5e",
            "left": "200px",
            "top": "480px"
          }
        }
      ]
    }
  ]
}
```

---

## 4b. Recipe: Shared-Element Magic Move

Keep the same `morphId` on one element per scene; the cut flies it from A to B while everything else crossfades underneath (matched nodes are skipped in both base passes, so endpoints never ghost).

```json
{
  "id": "scene-b",
  "transition": {"preset": "morph", "duration": "1s"},
  "nodes": [
    {"tag": "div", "id": "hero-b", "morphId": "title",
     "style": {"position": "absolute", "left": "112px", "top": "72px",
               "width": "200px", "height": "120px",
               "backgroundColor": "#7C3AED", "borderRadius": "24px"}}
  ]
}
```

- Pair it with scene A holding `{"tag": "div", "id": "hero-a", "morphId": "title", "style": {"position": "absolute", "left": "600px", "top": "400px", "width": "200px", "height": "120px", "backgroundColor": "#2563EB", "borderRadius": "8px"}}`.
- Explicit `preset: "morph"` always runs when `duration > 0`. Or skip the preset: any shared `morphId` plus a non-`cut` transition with `duration > 0` auto-triggers (base uses that preset's blend).
- Easing is fixed `cubic-bezier(0.22, 1, 0.36, 1)`; `transition.easing` is ignored. Box, radius, and Oklab background interpolate; leaf content crossfades via offscreen surfaces.
- One `morphId` per scene — duplicates warn (`/scenes/i/nodes/.../morphId`) and only the first pairs.
- Full three-cut demo: `examples/morph-magic-move-demo.json` (`j2v strip` / `j2v render` it to see explicit morph, auto-trigger, and multi-pair coverage).

---

## 5. Verification & Testing

### 1. View Calculated Overlaps
Check how transition overlaps alter scene start times:
```bash
j2v duration transition-showcase.json --json
```

### 2. Inspect a Transition Midpoint
To preview the exact blend at the center of the diagonal wipe (between Scene 1 and Scene 2):
```bash
# Scene 2 begins at Scene 1 tail minus 0.9s overlap (around 2.6s)
j2v frame transition-showcase.json --time 3.0s -o wipe-midpoint.png
```

### 3. Generate Contact Sheet
Inspect the visual cut flow across scenes:
```bash
j2v strip transition-showcase.json -n 9 -c 3 -o cuts-flow.png
```
