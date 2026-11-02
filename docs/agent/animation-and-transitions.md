# Animation & Transitions Catalog (`animationIn`, `animationOut`, `animations[]`)

J2V provides three complementary animation layers on every node:
1. **`animationIn`**: Lifecycle entrance when the node mounts.
2. **`animations[]` (`PropertyAnimation`)**: Word-synced (`triggerBy: "vo@word:..."`) or time-synced mid-scene property keyframes (opacity, transform, colors, shadows, camera pan/zoom).
3. **`animationOut`**: Lifecycle exit before the node unmounts.

---

## 1. Word-Synced Mid-Scene Keyframes (`animations[]`)

Use `animations: [...]` to choreograph focus shifts, spotlight ignitions, row highlights, and camera moves on exact spoken words without unmounting nodes:

```json
"animations": [
  {
    "triggerBy": "voice1@word:Meet",
    "duration": "0.6s",
    "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
    "properties": {
      "transform": {"from": "translate(420px, 280px) scale(1.38)", "to": "translate(0px, 0px) scale(1.0)"},
      "backgroundColor": {"from": "#111a2e", "to": "#162642"},
      "borderColor": {"from": "#23304a", "to": "#38bdf8"},
      "boxShadow": {"from": "0 0px 0px rgba(56,189,248,0)", "to": "0 24px 56px rgba(56,189,248,0.24)"}
    }
  },
  {
    "triggerBy": "voice1@word:without",
    "duration": "0.5s",
    "easing": "easeOutCubic",
    "properties": {
      "opacity": {"from": 1.0, "to": 0.45},
      "transform": {"from": "scale(1.0)", "to": "scale(0.96)"}
    }
  }
]
```

- **Triggering**: `triggerBy` accepts any relative or word expression (`"vo@word:skia"`, `"vo@word:skia~end + 0.2s"`, `["step1@end", "vo@word:next"]`). Omitting both `triggerBy` and `trigger` chains the keyframe immediately after the previous keyframe in the array.
- **Pre-Trigger Seeding**: On the first keyframe for a property, providing `"from"` seeds the node's initial state at `t = 0s` before `triggerBy` fires. Use seeding for **Hero dock moves** (`transform: "translate(420px,280px) scale(1.38)" → "translate(0,0) scale(1.0)"`) and **camera pull-backs** (`zoom: 1.35 → 1.0`) — NEVER to pre-mount unread text cards at `opacity: 0.28` (spoiler anti-pattern; see `agent/motion-recipes` §1). Dimming (`1.0 → 0.45`) is only for receding already-read cards. `j2v validate` warns on any node on screen at scene start whose later-triggered `opacity.from < 0.6`.
- **Animatable Targets**:
  - **CSS Style**: `opacity`, `transform` (`translateX/Y`, `scale`, `rotate`), `backgroundColor`, `borderColor`, `color`, `boxShadow`, `width`, `height`, `borderRadius`, `filter`, `backdropFilter`, `zIndex`. (Colors interpolate in perceptual **Oklab** space).
  - **Camera Attrs**: `zoom`, `panX`, `panY`, `rotation`, `pitch`, `yaw`, `dolly`, `fov`, `vignette`, `blur`.
  - **Node Attrs**: `attrs.position` (on `'compare'`), `attrs.value`, `content`.

---

## 2. `animationIn` Presets (18)

`fadeIn`(`fade`), `fadeInUp`, `fadeInDown`, `fadeInLeft`, `fadeInRight`, `slideInUp`(`slideUp`), `slideInDown`, `slideInLeft`, `slideInRight`, `scaleIn`(`scale`,`zoomIn`,`zoom`: 0.8→1.0), `scaleInX`(`flip`,`flipX`), `scaleInY`(`flipY`), `popIn`(`pop`: spring overshoot), `bounceIn`, `bounce`, `rotateIn`(`spin`: -20°→0°), `blurIn`(`blur`), `typing`(`typewriter`: monotonic char reveal).

```json
{"animationIn": {"preset": "fadeInUp", "duration": "0.55s", "delay": "0.1s", "easing": "cubic-bezier(0.16, 1, 0.3, 1)", "distance": 32}}
```

## 3. `animationOut` Presets (17)

`fadeOut`(`fade`), `fadeOutDown/Up/Left/Right`, `slideOutUp/Down/Left/Right`, `scaleOut`(`zoomOut`), `scaleOutX/Y`, `popOut`, `bounceOut`, `rotateOut`, `blurOut`, `typewriter`(hold).

```json
{"animationOut": {"preset": "fadeOut", "duration": "0.3s", "easing": "easeIn"}}
```

## 4. Easings

`linear, ease, easeIn, easeOut, easeInOut` + `Sine/Quad/Cubic/Quart/Quint/Expo/Circ/Back/Elastic/Bounce` (`In/Out/InOut`), `spring`, `cubic-bezier(x1,y1,x2,y2)`, `steps(n)`.

## 5. Scene Transitions (23)

`cut` (0 overlap), `fade`(`crossfade`), `dissolve`, `fadeToBlack`, `zoomIn`, `zoomOut`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `diagonalWipe`(`wipeDiagonal`, `angle` 45, `feather` 0.15), `blinds`(`count` 8, `direction`), `pixelate`, `paintBrush`, `liquidStreaks`(`intensity` 0.7), `liquidDrops`(`count` 7), `glitch`/`glitchReveal`(`count` 24, `intensity` 0.7), `pageTurn`.

```json
{"transition": {"preset": "diagonalWipe", "duration": "0.6s", "easing": "easeInOutCubic", "angle": 45, "feather": 0.2}}
```
