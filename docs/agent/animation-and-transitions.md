# Animation & Transitions Catalog

Entrance `animationIn {preset, duration~0.6s, delay, easing~easeOut, distance~40, typing options}`. Exit `animationOut {preset, duration~0.35s, easing~easeIn}`.

## animationIn (18)

`fadeIn`(`fade`), `fadeInUp`, `fadeInDown`, `fadeInLeft`, `fadeInRight`, `slideInUp`(`slideUp`), `slideInDown`, `slideInLeft`, `slideInRight`, `scaleIn`(`scale`,`zoomIn`,`zoom`: 0.8→1.0), `scaleInX`(`flip`,`flipX`), `scaleInY`(`flipY`), `popIn`(`pop`: spring overshoot), `bounceIn`, `bounce`, `rotateIn`(`spin`: -20°→0°), `blurIn`(`blur`), `typing`(`typewriter`: monotonic char reveal).

## animationOut (17)

`fadeOut`(`fade`), `fadeOutDown/Up/Left/Right`, `slideOutUp/Down/Left/Right`, `scaleOut`(`zoomOut`), `scaleOutX/Y`, `popOut`, `bounceOut`, `rotateOut`, `blurOut`, `typewriter`(hold).

## Easings

`linear, ease, easeIn, easeOut, easeInOut` + Sine/Quad/Cubic/Quart/Quint/Expo/Circ/Back/Elastic/Bounce In/Out/InOut, `spring`, `cubic-bezier(x1,y1,x2,y2)`, `steps(n)`. Case-insensitive, kebab-case OK.

## Scene Transitions (23)

`cut` (0 overlap), `fade`(`crossfade`), `dissolve`, `fadeToBlack`, `zoomIn`, `zoomOut`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `diagonalWipe`(`wipeDiagonal`, `angle` 45, `feather` 0.15), `blinds`(`count` 8, `direction`), `pixelate`, `paintBrush`, `liquidStreaks`(`intensity` 0.7), `liquidDrops`(`count` 7), `glitch`/`glitchReveal`(`count` 24, `intensity` 0.7), `pageTurn`.

```json
{"transition": {"preset": "diagonalWipe", "duration": "0.8s", "easing": "easeInOut", "angle": 45, "feather": 0.2}}
{"animationIn": {"preset": "fadeInUp", "duration": "0.6s", "easing": "easeOutCubic", "distance": 40}}
```

Transforms: `translateX/Y/Z, translate(), scale(), rotate()/rotateZ (deg|rad|turn), skewX/Y, perspective(), matrix()`. Origin: `center|top|left|%|px`. Typing: `speed` (chars/s), `caret`, punctuation pauses, newline slowdown.
