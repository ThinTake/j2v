# Animation & Transitions Catalog (`animationIn`, `animationOut`, `animations[]`, CSS `@keyframes`)

J2V provides four complementary animation layers on every node:
1. **`animationIn`**: Lifecycle entrance when the node mounts.
2. **`animations[]` (`PropertyAnimation`)**: Word-synced (`triggerBy: "vo@word:..."`) or time-synced mid-scene property keyframes (opacity, transform, colors, shadows, camera pan/zoom).
3. **`animationOut`**: Lifecycle exit before the node unmounts.
4. **CSS Animations (`@keyframes` & `.animate-*`)**: Continuous ambient looping motion (spinners, floating cards, pulsing glows, radar pings) running continuously with zero scripting overhead.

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
  - **CSS Style**: `opacity`, `transform` (`translateX/Y`, `scale`, `rotate`), `backgroundColor`, `borderColor`, `color`, `boxShadow`, `width`, `height`, `borderRadius`, `clipPath` (`inset()`/`circle()` wipe reveals — keep `from`/`to` the same shape and units), `filter`, `backdropFilter`, `zIndex`. (Colors interpolate in perceptual **Oklab** space).
  - **Camera Attrs**: `zoom`, `panX`, `panY`, `rotation`, `pitch`, `yaw`, `dolly`, `fov`, `vignette`, `blur`.
  - **Node Attrs**: `attrs.position` (on `'compare'`), `attrs.value`, `content`.

---

## 2. `animationIn` Presets (24)

`fadeIn`(`fade`), `fadeInUp`, `fadeInDown`, `fadeInLeft`, `fadeInRight`, `slideInUp`(`slideUp`), `slideInDown`, `slideInLeft`, `slideInRight`, `scaleIn`(`scale`,`zoomIn`,`zoom`: 0.8→1.0), `scaleInX`(`flip`,`flipX`), `scaleInY`(`flipY`), `popIn`(`pop`: spring overshoot), `bounceIn`, `bounce`, `rotateIn`(`spin`: -20°→0°), `blurIn`(`blur`), `typing`(`typewriter`: monotonic char reveal), `dropIn`(`drop`: gravity fall with air-stretch, then squash-and-settle land; `distance` scales the fall height, default `320px` floor), `wipeInLeft/Right/Up/Down`(`wipeLeft/Right/Up/Down`, `wipeIn`, `wipe`: edge wipe reveal, no keyframes needed), `circleIn`(`circle`: center bloom reveal).

```json
{"animationIn": {"preset": "fadeInUp", "duration": "0.55s", "delay": "0.1s", "easing": "cubic-bezier(0.16, 1, 0.3, 1)", "distance": 32}}
```

## 3. `animationOut` Presets (23)

`fadeOut`(`fade`), `fadeOutDown/Up/Left/Right`, `slideOutUp/Down/Left/Right`, `scaleOut`(`zoomOut`), `scaleOutX/Y`, `popOut`, `bounceOut`, `rotateOut`, `blurOut`, `dropOut`(`drop`: anticipation squash, then gravity fall + fade), `wipeOutLeft/Right/Up/Down`(`wipeOut`: edge wipe exit), `circleOut` (center collapse exit), `typewriter`(hold).

```json
{"animationOut": {"preset": "fadeOut", "duration": "0.3s", "easing": "easeIn"}}
```

## 4. Easings

`linear, ease, easeIn, easeOut, easeInOut` + `Sine/Quad/Cubic/Quart/Quint/Expo/Circ/Back/Elastic/Bounce` (`In/Out/InOut`), `spring`, `springSoft` / `springSnappy` / `springBouncy` / `springMolasses`, `spring(stiffness: 120, damping: 14)` (or `spring(120, 14, 1)` / `spring(120, 14, 1, 2.5)`), `cubic-bezier(x1,y1,x2,y2)`, `steps(n)`.

Springs fill the animation's `duration` (wall-clock speed); `stiffness`/`damping`/`mass` control shape and the curve lands exactly on 1. Example: `{"animationIn": {"preset": "popIn", "duration": "0.9s", "easing": "spring(220, 14)"}}`.

## 5. Scene Transitions (26)

`cut` (0 overlap), `fade`(`crossfade`), `dissolve`, `fadeToBlack`, `zoomIn`, `zoomOut`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `diagonalWipe`(`wipeDiagonal`, `angle` 45, `feather` 0.15), `blinds`(`count` 8, `direction`), `pixelate`, `paintBrush`, `liquidStreaks`(`intensity` 0.7), `liquidDrops`(`count` 7), `glitch`/`glitchReveal`(`count` 24, `intensity` 0.7), `pageTurn`, `inkDrop`(`color`: paint drop falls from above, lands, expands to fullscreen), `blockReveal`(`color`: heading-height band sweeps in → expands to fullscreen hold → slides off), `morph` (shared-element Magic Move — see below).

```json
{"transition": {"preset": "diagonalWipe", "duration": "0.6s", "easing": "easeInOutCubic", "angle": 45, "feather": 0.2}}
{"transition": {"preset": "inkDrop", "duration": "0.9s", "color": "#C8102E"}}
{"transition": {"preset": "blockReveal", "duration": "0.9s", "color": "#FF4F00"}}
```

> `inkDrop` and `blockReveal` are choreographed on raw cut progress (fixed fall/sweep/expand/exit beats), so `easing` is ignored and both default to `linear`. `inkDrop` without `color` renders a clean incoming-scene bubble; `blockReveal` without `color` falls back to `#111111`.

## 5b. Shared-Element Magic Move (`morphId` + `preset: "morph"`)

Give the same `morphId` to one node in scene A and one node in scene B — the renderer flies it across the cut instead of crossfading two copies:

```json
{"tag": "div", "id": "hero-a", "morphId": "title",
 "style": {"position": "absolute", "left": "600px", "top": "400px",
           "width": "200px", "height": "120px", "backgroundColor": "#2563EB"}}
{"transition": {"preset": "morph", "duration": "1s"}}
{"tag": "div", "id": "hero-b", "morphId": "title",
 "style": {"position": "absolute", "left": "112px", "top": "72px",
           "width": "200px", "height": "120px", "backgroundColor": "#7C3AED"}}
```

- **Trigger:** explicit `preset: "morph"`, or auto when adjacent scenes share any `morphId` and the incoming transition is non-`cut` with `duration > 0`. `cut` / zero-duration never morphs.
- **What moves:** absolute Taffy box `lerp(a, b, e)`, `borderRadius` lerp, `backgroundColor` Oklab lerp, leaf content crossfade (`1-e`/`e` offscreen surfaces scaled into the interp rect) on top; everything else crossfades underneath with matched nodes skipped (no ghosting).
- **Easing:** fixed `cubic-bezier(0.22, 1, 0.36, 1)`; `transition.easing` is ignored.
- **Rules:** one `morphId` per scene (duplicates warn at `/scenes/i/nodes/.../morphId`, first wins); pairing is adjacent-scenes only. Runnable: `examples/morph-magic-move-demo.json`.

---

## 6. Cover Reveals: In-Scene Recipes (`examples/animations/`)

When the reveal must carry content (a title on the cover color, narration-synced beats), build it in-scene instead of as a transition:

- **Ink-drop cover** (`01-ink-drop-cover.json`): a circle `div` (`borderRadius: 50%`) mounts with `animationIn: {"preset": "dropIn"}`, then a chained `animations[]` keyframe scales it `1 → 16` (`easeInOutCubic`) until it owns the frame; the cover title mounts on top with `popIn`. Set `allowOverflow: true` on the growing disc.
- **Heading-block expand** (`02-heading-block-expand.json`): an overlay `div` seeded at the heading bar's box animates `width: 0 → 1920px` (sweep), then `top/height → 0/1080px` (expand to fullscreen) via two chained `animations[]` keyframes; chapter content mounts on the cover with `popIn`.
- **Transition cuts** (`03-ink-drop-transition.json`, `04-block-reveal-transition.json`): the same two effects as one-line scene transitions with `color` set to the chapter accent.

Copy the pattern that fits: transitions for fast chapter cuts, in-scene recipes when the cover must hold a title or sync to `@word:` beats.

---

## 7. Wipe Reveals: `clipPath` Keyframes + One-Line Presets (`examples/animations/`)

Two complementary tools for the classic text/image wipe:

- **One-line mount/unmount** — `animationIn: {"preset": "wipeInLeft"}` (or `wipeInRight/Up/Down`, generic `wipeIn`, `circleIn`) reveals any node from an edge or the center; `animationOut: {"preset": "circleOut"}` (or `wipeOut…`) exits the same way. No keyframes, works on text, cards, and images. The wipe edge honors the animation's `easing` curve (`easeInOutCubic` for a slow-fast-slow reveal). See `07-wipe-preset-showcase.json`.
- **`clipPath` keyframes in `animations[]`** — for choreographed wipes synced to `@word:` beats or trailing a passing block: `{"properties": {"clipPath": {"from": "inset(0% 100% 0% 0%)", "to": "inset(0% 0% 0% 0%)"}}}`. Keep `from`/`to` the same function and units (`inset`↔`inset`, `%`↔`%`); mismatched shapes snap at the midpoint. The classic bar-reveals-text combo (band sweeps while the headline wipes in behind it) is `06-bar-reveals-text.json`; plain directional wipes are `05-text-wipe-reveal.json`.

> Both paths are paint-only (no layout reflow): the clip re-parses per frame against the node's settled box.

## 8. Choosing Transitions (Evolution Over Cut)

- **Chapter breaks (new idea):** cover/evolution (`inkDrop`, `blockReveal`,
  heading-block expand, camera zoom-through + incoming mount on the same
  `@word:`). The viewer feels one idea becoming the next.
- **Inside-beat continuity (same idea):** plain `fade`/`cut`, `compare`
  wipes, `counter` rolls, `svg` draw/highlight. The camera stays, the proof updates.
- **Never** use `glitch`/`pixelate`/`liquidStreaks` in news/business/STEM —
  reserve stylized transitions for launches/shorts beats that earn them.

---

## 9. Continuous Ambient Motion: CSS Animations (`@keyframes` & `.animate-*`)

While `animationIn` and `animationOut` govern node mounting lifecycles, and `animations[]` handles precise word-triggered narrative focal shifts, standard **CSS Animations** deliver continuous, ambient life to visual centerpieces without requiring Rhai scripting:

- **Built-in utility classes**: Add `"attrs": { "class": "animate-float" }` or `"animate-pulse"`, `"animate-spin"`, `"animate-glow"`, `"animate-bounce"`.
- **Custom `@keyframes`**: Place `@keyframes` in `project.styles`:
  ```css
  @keyframes subtle-tilt {
    0%, 100% { transform: rotate(0deg); }
    50% { transform: rotate(2deg); }
  }
  .tilt-card { animation: subtle-tilt 4s ease-in-out infinite; }
  ```
- **Coexistence rule**: A node can combine all layers simultaneously! For example, mount with `animationIn: {"preset": "popIn"}`, float continuously with `.animate-float`, and later shift opacity/transform with `animations[]` triggered on a spoken word.

