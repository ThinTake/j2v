# Animation Presets & Easings Reference

This document provides a comprehensive technical reference for the J2V animation engine, covering entrance animations (`animationIn`), exit animations (`animationOut`), the complete preset catalog, easing curves, transform matrix mathematics, Oklab color interpolation, and the deterministic typewriter character reveal model.

---

## 1. Animation Model & Lifecycle Architecture

Visual nodes in J2V support declarative entrance and exit lifecycle animations via the `animationIn` and `animationOut` properties, arbitrary word-synced keyframe interpolation via `animations[]`, and continuous looping ambient motion via standard CSS Animations (`@keyframes` / `.animate-*`).

```mermaid
flowchart LR
    A["Node Inactive"] -->|"Start Time"| B["animationIn (0.0 -> 1.0)"]
    B --> C["Steady State (Node Active)"]
    C -->|"Duration - animationOut"| D["animationOut (0.0 -> 1.0)"]
    D -->|"End Time"| E["Node Culled"]
```

### Execution Pipeline & Invariants

1. **Pre-baked & Zero-Clone**: Node properties that animate across time are pre-baked during project preparation or computed via pure mathematical functions. Nodes without active animations follow an $O(1)$ zero-clone fast path.
2. **Transform Matrix Composition**: All visual spatial offsets are evaluated into a 4×4 affine transformation matrix (`glam::Mat4`) and combined with Skia surface canvas transforms.
3. **Deterministic Timelines**: All animation timings derive from scene-relative or global timeline seconds. Wall-clock timers (`setTimeout`, `requestAnimationFrame`) are not used.

---

## 2. Animation Schemas

### `animationIn` (Entrance Animation)

The `animationIn` object defines how a node arrives when it becomes active on the timeline.

```json
{
  "tag": "h1",
  "content": "Autonomous Video Engine",
  "animationIn": {
    "preset": "fadeInUp",
    "duration": "0.8s",
    "delay": "0.2s",
    "easing": "easeOutCubic",
    "distance": 60.0
  }
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | **Required** | Preset identifier (e.g., `"fadeIn"`, `"slideInLeft"`, `"popIn"`, `"typing"`). |
| `duration` | `string` | `"0.6s"` | Total entrance duration. Accepts seconds (`"0.8s"`), milliseconds (`"800ms"`), or frames (`"24f"`). |
| `delay` | `string` | `"0s"` | Time offset after node start time before animation commences. |
| `easing` | `string` | `"easeOut"` | Easing curve or cubic-bezier / spring definition applied to progress $p \in [0, 1]$. |
| `distance` | `number` | `40.0` | Spatial pixel travel distance for directional slide/fade transitions. |
| `speed` | `number` | `None` | Typing speed in characters per second. When specified for `"typing"`, overrides `duration`. |
| `typing` | `boolean` | `false` | Explicit flag to enable typewriter character reveal mode on text nodes. |
| `caret` | `boolean` | `false` | Whether to render a blinking typewriter cursor at the current text head. |

---

### `animationOut` (Exit Animation)

The `animationOut` object defines how a node departs before its lifecycle ends.

```json
{
  "tag": "div",
  "animationOut": {
    "preset": "fadeOutDown",
    "duration": "0.5s",
    "easing": "easeInQuad",
    "distance": 50.0
  }
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | **Required** | Preset identifier (e.g., `"fadeOut"`, `"slideOutRight"`, `"zoomOut"`). |
| `duration` | `string` | `"0.6s"` | Duration of the exit transition prior to node removal. |
| `easing` | `string` | `"easeIn"` | Easing curve applied to exit progress $p \in [0, 1]$. |
| `distance` | `number` | `40.0` | Spatial pixel travel distance for directional slide/fade transitions. |

---

## 3. Complete Preset Catalog

J2V includes 30 built-in presets evaluated by `evaluate_preset_in` and `evaluate_preset_out` in `j2v-animation::presets`. Case-insensitive parsing and fuzzy typo tolerance are enforced by the engine validator.

### Entrance Presets (`animationIn`)

In the formulas below, $p \in [0, 1]$ represents normalized elapsed progress, $E(p)$ represents the eased progress value, and $d$ represents the configured `distance` (default: `40.0`).

| Preset | Aliases | Opacity | Transform Formula | Description |
| :--- | :--- | :--- | :--- | :--- |
| `fadeIn` | `fade` | $E(p)$ | $\mathbf{I}$ | Pure opacity fade from 0 to 1. |
| `fadeInUp` | — | $E(p)$ | $T(0, d \cdot (1 - E(p)))$ | Fades in while rising upward from $+d$ to 0. |
| `fadeInDown` | — | $E(p)$ | $T(0, -d \cdot (1 - E(p)))$ | Fades in while descending from $-d$ to 0. |
| `fadeInLeft` | — | $E(p)$ | $T(-d \cdot (1 - E(p)), 0)$ | Fades in while sliding from left ($-d$ to 0). |
| `fadeInRight` | — | $E(p)$ | $T(d \cdot (1 - E(p)), 0)$ | Fades in while sliding from right ($+d$ to 0). |
| `slideInUp` | `slideUp` | $E(p)$ | $T(0, d \cdot (1 - E(p)))$ | Slides upward from offset $+d$ into final position. |
| `slideInDown` | `slideDown` | $E(p)$ | $T(0, -d \cdot (1 - E(p)))$ | Slides downward from offset $-d$ into final position. |
| `slideInLeft` | `slideLeft` | $E(p)$ | $T(-d \cdot (1 - E(p)), 0)$ | Slides rightward from offset $-d$ into final position. |
| `slideInRight` | `slideRight` | $E(p)$ | $T(d \cdot (1 - E(p)), 0)$ | Slides leftward from offset $+d$ into final position. |
| `scaleIn` | `scale`, `zoomIn`, `zoom` | $E(p)$ | $S(0.8 + 0.2 \cdot E(p))$ | Uniform scale expansion from 80% to 100%. |
| `scaleInX` | `flip`, `flipX` | $E(p)$ | $S_x(E(p)), S_y(1.0)$ | Horizontal card-flip reveal around vertical axis. |
| `scaleInY` | `flipY` | $E(p)$ | $S_x(1.0), S_y(E(p))$ | Vertical card-flip reveal around horizontal axis. |
| `popIn` | `pop` | $\text{clamp}(p, 0, 1)$ | $S(\text{Spring}_{k=220, c=10, m=1}(p))$ | High-energy spring pop with natural overshoot. |
| `bounceIn` | — | $\text{clamp}(p, 0, 1)$ | $S(\text{Spring}_{k=180, c=12, m=1}(p))$ | Balanced spring bounce scaling from 0 to 1. |
| `bounce` | — | $1.0$ | $T(0, -100 \cdot (1 - \text{BounceOut}(p)))$ | Vertical bouncing drop along the Y axis. |
| `rotateIn` | `spin` | $E(p)$ | $R_z(-0.35 \cdot (1 - E(p))) \cdot S(0.7 + 0.3 \cdot E(p))$ | Rotates $-20^\circ \to 0^\circ$ while scaling $0.7 \to 1.0$. |
| `blurIn` | `blur` | $E(p)$ | $\mathbf{I}$ | Opacity and Skia blur filter dissipation. |
| `typing` | `typewriter` | $1.0$ | $\mathbf{I}$ | Monotonic character reveal with humanized pauses. |

---

### Exit Presets (`animationOut`)

During exit animations, progress $p$ advances from $0.0$ (just beginning exit) to $1.0$ (fully exited). Eased progress $E(p)$ defaults to `easeIn`.

| Preset | Aliases | Opacity | Transform Formula | Description |
| :--- | :--- | :--- | :--- | :--- |
| `fadeOut` | `fade` | $1 - E(p)$ | $\mathbf{I}$ | Pure opacity fade out from 1 to 0. |
| `fadeOutDown` | — | $1 - E(p)$ | $T(0, d \cdot E(p))$ | Fades out while dropping downward from 0 to $+d$. |
| `fadeOutUp` | — | $1 - E(p)$ | $T(0, -d \cdot E(p))$ | Fades out while ascending upward from 0 to $-d$. |
| `fadeOutLeft` | — | $1 - E(p)$ | $T(-d \cdot E(p), 0)$ | Fades out while translating leftward ($0 \to -d$). |
| `fadeOutRight` | — | $1 - E(p)$ | $T(d \cdot E(p), 0)$ | Fades out while translating rightward ($0 \to +d$). |
| `slideOutUp` | `slideUp` | $1 - E(p)$ | $T(0, -d \cdot E(p))$ | Slides upward out of frame. |
| `slideOutDown` | `slideDown` | $1 - E(p)$ | $T(0, d \cdot E(p))$ | Slides downward out of frame. |
| `slideOutLeft` | `slideLeft` | $1 - E(p)$ | $T(-d \cdot E(p), 0)$ | Slides leftward out of frame. |
| `slideOutRight` | `slideRight` | $1 - E(p)$ | $T(d \cdot E(p), 0)$ | Slides rightward out of frame. |
| `scaleOut` | `scale`, `zoomOut`, `zoom` | $1 - E(p)$ | $S(1.0 - 0.2 \cdot E(p))$ | Scales down uniformly from 100% to 80%. |
| `scaleOutX` | `flip`, `flipX` | $1 - E(p)$ | $S_x(1 - E(p)), S_y(1.0)$ | Horizontal card flip out around vertical axis. |
| `scaleOutY` | `flipY` | $1 - E(p)$ | $S_x(1.0), S_y(1 - E(p))$ | Vertical card flip out around horizontal axis. |
| `popOut` | `pop` | $1 - E(p)$ | $S(\max(0, 1 - E(p)))$ | Quick shrink collapse to scale 0. |
| `bounceOut` | — | $\text{clamp}(1 - p, 0, 1)$ | $S(\max(0, \text{Spring}_{180, 12, 1}(1 - p)))$ | Damped reverse spring contraction. |
| `rotateOut` | `spin` | $1 - E(p)$ | $R_z(0.35 \cdot E(p)) \cdot S(1.0 - 0.3 \cdot E(p))$ | Rotates $0^\circ \to +20^\circ$ while scaling $1.0 \to 0.7$. |
| `blurOut` | `blur` | $1 - E(p)$ | $\mathbf{I}$ | Fades out into blur dispersion. |
| `typewriter` | `typing` | $1.0$ | $\mathbf{I}$ | Identity transform hold. |

---

## 4. Easing Curves & Mathematics

All easing calculations take normalized progress $t \in [0, 1]$ and evaluate to an eased scalar value. Easing identifiers are case-insensitive and allow kebab-case (e.g., `ease-in-out-sine` resolves to `easeInOutSine`).

```json
"easing": "cubic-bezier(0.25, 0.1, 0.25, 1.0)"
```

### 1. Standard Named Easings

| Easing Name | Mathematical Definition $E(t)$ |
| :--- | :--- |
| `linear` | $t$ |
| `ease` | $\text{CubicBezier}(0.25, 0.1, 0.25, 1.0)$ |
| `easeIn` / `ease-in` | $t^2$ |
| `easeOut` / `ease-out` | $t \cdot (2 - t)$ |
| `easeInOut` / `ease-in-out` | $2t^2$ if $t < 0.5$, else $-1 + (4 - 2t) \cdot t$ |
| `easeInSine` | $1 - \cos(t \cdot \frac{\pi}{2})$ |
| `easeOutSine` | $\sin(t \cdot \frac{\pi}{2})$ |
| `easeInOutSine` | $\frac{1 - \cos(\pi \cdot t)}{2}$ |
| `easeInQuad` | $t^2$ |
| `easeOutQuad` | $1 - (1 - t)^2$ |
| `easeInOutQuad` | $2t^2$ if $t < 0.5$, else $1 - \frac{(-2t + 2)^2}{2}$ |
| `easeInCubic` | $t^3$ |
| `easeOutCubic` | $(t - 1)^3 + 1$ |
| `easeInOutCubic` | $4t^3$ if $t < 0.5$, else $(t - 1)(2t - 2)^2 + 1$ |
| `easeInQuart` | $t^4$ |
| `easeOutQuart` | $1 - (1 - t)^4$ |
| `easeInOutQuart` | $8t^4$ if $t < 0.5$, else $1 - \frac{(-2t + 2)^4}{2}$ |
| `easeInQuint` | $t^5$ |
| `easeOutQuint` | $1 - (1 - t)^5$ |
| `easeInOutQuint` | $16t^5$ if $t < 0.5$, else $1 - \frac{(-2t + 2)^5}{2}$ |
| `easeInExpo` | $0$ if $t \le 0$, else $2^{10(t - 1)}$ |
| `easeOutExpo` | $1$ if $t \ge 1$, else $1 - 2^{-10t}$ |
| `easeInOutExpo` | Half-scaled exponential curve switching at $t = 0.5$ |
| `easeInCirc` | $1 - \sqrt{1 - t^2}$ |
| `easeOutCirc` | $\sqrt{1 - (t - 1)^2}$ |
| `easeInOutCirc` | Circular arcs mirrored around $t = 0.5$ |
| `easeInBack` | $t^2 \cdot ((s + 1)t - s)$ with $s = 1.70158$ |
| `easeOutBack` | $(t - 1)^2 \cdot ((s + 1)(t - 1) + s) + 1$ |
| `easeInOutBack` | Overshoot curve with adjusted constant $s = 1.70158 \times 1.525$ |
| `easeInElastic` | Damped sinusoidal oscillation growing to 1 at $t=1$ |
| `easeOutElastic` | Damped sinusoidal oscillation starting from 0 and settling at 1 |
| `easeInOutElastic` | Dual-sided elastic oscillation |
| `easeInBounce` | $1 - \text{BounceOut}(1 - t)$ |
| `easeOutBounce` | Multi-stage quadratic bounce approximation |
| `easeInOutBounce` | Half-scale bounce-in followed by half-scale bounce-out |
| `spring` | Simple damped harmonic oscillator: $1 - \cos(4.5\pi t) \cdot e^{-6t}$ |

---

### 2. Cubic-Bezier Parser & Solver

Custom cubic Bézier curves match CSS syntax:
```css
cubic-bezier(x1, y1, x2, y2)
```

The engine solves for parameter $u$ given input $t$ using **Newton-Raphson root finding** (up to 6 iterations, convergence threshold $|\Delta x| < 10^{-6}$):

$$x(u) = 3(1-u)^2 u \, x_1 + 3(1-u) u^2 \, x_2 + u^3$$
$$E(t) = y(u) = 3(1-u)^2 u \, y_1 + 3(1-u) u^2 \, y_2 + u^3$$

---

### 3. Stepped Easings

Discrete step progression is configured via:
```css
steps(number_of_steps[, start | jump-start])
```

- `steps(4)` or `steps(4, end)`: Splits duration into 4 intervals, holding value until the end of each interval.
- `steps(4, start)`: Jumps immediately to the next increment at the beginning of each interval.

---

### 4. Physical Spring Solver

The spring physics engine solves the second-order differential equation for a damped harmonic oscillator:

$$m \frac{d^2 x}{dt^2} + c \frac{dx}{dt} + k x = 0$$

- Undamped angular frequency: $\omega_0 = \sqrt{\frac{k}{m}}$
- Damping ratio: $\zeta = \frac{c}{2\sqrt{k \cdot m}}$

```rust
// Under-damped spring (zeta < 1.0)
let omega_d = omega0 * (1.0 - zeta.powi(2)).sqrt();
let envelope = (-zeta * omega0 * t).exp();
1.0 - envelope * ((omega_d * t).cos() + (zeta * omega0 / omega_d) * (omega_d * t).sin())
```

### 4b. Parameterized Springs (authorable)

Any `easing` field (`animationIn.easing`, `animationOut.easing`, `animations[].easing`, `transition.easing`, cursor/counter/progress easing) accepts:

```json
"easing": "spring(stiffness: 120, damping: 14)"
"easing": "spring(120, 14, 1)"
"easing": "springSnappy"
```

| Param | Aliases | Default | Range | Meaning |
| :--- | :--- | :--- | :--- | :--- |
| `stiffness` | `k` | `180` | `1..1000` | Higher = faster, snappier |
| `damping` | `c` | `12` | `0.1..200` | Higher = less oscillation |
| `mass` | `m` | `1` | `0.1..10` | Higher = slower, heavier |
| `velocity` | `v` | `0` | `-20..20` | Initial normalized velocity |

- Separators `,` or `;`; named args accept `:` or `=`.
- `"spring"` alone keeps the legacy simple curve for bit-compatible renders.
- Presets: `springSoft (120, 20, 1)`, `springSnappy (220, 14, 1)`, `springBouncy (220, 10, 1)`, `springMolasses (60, 18, 1)`.
- **Semantics: a spring fills the animation's `duration`; it does not have an independent duration.** The solver evaluates the physical spring at `τ = t * T_rest` (natural rest time, clamped to `[0.15s, 4.0s]`) and forces `evaluate(0) = 0`, `evaluate(1) = 1` exactly — no end-of-cut snap.
- Out-of-range values are clamped at render time; `validate` warns.
- Overshoot on `transition.easing` (`spring`/`elastic`/`back`) warns because blend masks clamp progress to `0..1`.

```json
{ "animationIn": { "preset": "popIn", "duration": "0.9s", "easing": "spring(220, 14)" } }
```

---

## 5. CSS Transform Decomposition & Matrix Math

Transforms in J2V evaluate through `j2v-animation::transform` into column-major 4×4 matrices (`glam::Mat4`).

### Supported Functions

| Transform Function | Supported Arguments | Internal Operation |
| :--- | :--- | :--- |
| `translateX(x)` | `px`, `%`, float | Translation along X axis. Percentage resolves against element width. |
| `translateY(y)` | `px`, `%`, float | Translation along Y axis. Percentage resolves against element height. |
| `translateZ(z)` | `px`, float | Translation along Z axis (depth). |
| `translate(x, y)` | `px`, `%`, float | 2D translation matrix. |
| `translate3d(x, y, z)` | `px`, `%`, float | Full 3D translation matrix. |
| `scaleX(s)` | float | Scaling along X axis. |
| `scaleY(s)` | float | Scaling along Y axis. |
| `scaleZ(s)` | float | Scaling along Z axis. |
| `scale(sx[, sy])` | float | 2D uniform or non-uniform scale. |
| `scale3d(sx, sy, sz)` | float | 3D scale matrix. |
| `rotateX(a)` | `deg`, `rad`, `turn`, `grad` | Rotation around X axis. |
| `rotateY(a)` | `deg`, `rad`, `turn`, `grad` | Rotation around Y axis. |
| `rotateZ(a)`, `rotate(a)` | `deg`, `rad`, `turn`, `grad` | 2D rotation around Z axis. |
| `rotate3d(x, y, z, a)` | vector + angle | Rotation around normalized arbitrary vector axis. |
| `skewX(a)` | `deg`, `rad`, `turn`, `grad` | Shear transformation parallel to the X axis: $[1, 0, 0, 0], [\tan(a), 1, 0, 0], \dots$ |
| `skewY(a)` | `deg`, `rad`, `turn`, `grad` | Shear transformation parallel to the Y axis: $[1, \tan(a), 0, 0], [0, 1, 0, 0], \dots$ |
| `skew(ax[, ay])` | angles | Combined X and Y shear matrix product. |
| `perspective(d)` | `px`, float | Projection matrix with focal distance: $M_{3, 2} = -1 / d$. |
| `matrix(...)` | 6 floats | 2D affine transformation matrix: $[a, b, c, d, e, f]$. |
| `matrix3d(...)` | 16 floats | Full 4×4 column-major 3D transformation matrix. |

### Transform Origin Pivot Wrapping

When `transform-origin` (or `perspective-origin`) is specified, the matrix is pivoted around origin point $(o_x, o_y)$:

$$\mathbf{M}_{\text{effective}} = \mathbf{T}(o_x, o_y, 0) \cdot \mathbf{M} \cdot \mathbf{T}(-o_x, -o_y, 0)$$

Origin coordinates accept keywords (`top`, `bottom`, `left`, `right`, `center`), percentages (`"50% 50%"`), and pixel dimensions.

---

## 6. Oklab Perceptual Color Interpolation

When color properties (`color`, `backgroundColor`, `borderColor`) interpolate across keyframes, J2V calculates transitions in the **Oklab color space** (`j2v-animation::color`) rather than standard sRGB.

```mermaid
flowchart LR
    C1["Color 1 (sRGB)"] --> S1["sRGB -> linear LMS -> Oklab (L1, a1, b1)"]
    C2["Color 2 (sRGB)"] --> S2["sRGB -> linear LMS -> Oklab (L2, a2, b2)"]
    S1 --> LERP["Component-wise Lerp in Oklab: L(t), a(t), b(t), alpha(t)"]
    S2 --> LERP
    LERP --> OUT["Oklab -> linear LMS -> sRGB (Clamped)"]
```

### Why Oklab Matters

Naïve sRGB linear interpolation causes noticeable rendering artifacts:
1. **Hue Shift & Muddy Grays**: Transitioning between complementary colors (e.g., blue to yellow) in sRGB produces a dark, muddy gray intermediate hue.
2. **Brightness Dips**: sRGB channels are non-linear with respect to human perception; interpolating directly produces an artificial dip in perceived brightness mid-transition.

Oklab matches human visual perception uniformly:
- **$L$ (Perceptual Lightness)**: Ensures constant perceived luminosity throughout transitions.
- **$a$ (Green–Red)** and **$b$ (Blue–Yellow)**: Form orthogonal chromatic axes for clean, vibrant color blending.

---

## 7. Deterministic Typewriter Engine

The `typing` and `typewriter` animation presets utilize a specialized cost model implemented in `j2v-animation::typing`. It reproduces human typing rhythm deterministically without relying on runtime timers or system entropy.

### Character Budgeting & Pauses

Every character in the target text incurs a base execution cost that is dynamically modulated:

1. **Deterministic Micro-Jitter**: Each character index $i$ computes a platform-independent pseudo-random hash via 32-bit wrapping integer arithmetic (`hash01(i, seed)`):
   $$\text{jitter} = 1.0 + (\text{hash01}(i, \text{seed}) - 0.5) \cdot 2.0 \cdot 0.4 \cdot (0.25 + 0.75 \cdot \text{humanize})$$
2. **Newline Pauses**: If the preceding character was `\n`, cost scales up by $1.0 + 5.0 \cdot \text{humanize}$ (~6× cost).
3. **Punctuation Pauses**: If the preceding character was a sentence delimiter (`.`, `,`, `;`, `:`, `!`, `?`), cost scales up by $1.0 + 2.0 \cdot \text{humanize}$ (~3× cost).
4. **Word Boundary Pauses**: Beginning a new word after whitespace scales cost by $1.0 + 0.4 \cdot \text{humanize}$ (~1.4× cost).

### Normalization Invariant

The sum of all character costs is calculated upfront and normalized to the specified `duration` (or derived from `speed` in chars/second). As a result:
- The typing animation **guarantees exact frame-accurate completion** at the authored duration timestamp.
- The reveal sequence is strictly monotonic: the number of displayed characters never decreases between successive frames.

### Blinking Caret Timing

When `"caret": true` is configured, caret visibility derives strictly from the node's local timeline elapsed time:

$$\text{visible} = \left\lfloor t_{\text{local}} \cdot 1.6 \right\rfloor \pmod 2 == 0$$

This produces a consistent, frame-rate independent ~0.8s cursor flash cycle.

---

## 8. CSS Keyframe Animations Engine

The CSS animation subsystem (`j2v-animation::css_animation`) implements full CSS Animations Level 1 runtime evaluation. It compiles keyframe stops from project stylesheets and provides high-performance interpolation across frames.

### Interpolation Pipeline & Stop Resolution

For each active animation running on a node:
1. **Local Time Resolution**: Elapsed animation time is computed relative to the node's start time and adjusted by `animation-delay`:
   $$t_{\text{elapsed}} = (t_{\text{node}} - t_{\text{delay}})$$
   If $t_{\text{elapsed}} < 0$, the animation is either inactive (if `animation-fill-mode: none | forwards`) or clamped to Stop 0 (if `animation-fill-mode: backwards | both`).
2. **Iteration & Direction**:
   - The current iteration cycle is $k = \lfloor t_{\text{elapsed}} / d_{\text{cycle}} \rfloor$.
   - Direction modes (`normal`, `reverse`, `alternate`, `alternate-reverse`) determine whether the cycle progress $p \in [0, 1]$ runs forward ($p$) or backward ($1 - p$).
3. **Stop Matching**:
   - Finds surrounding keyframe stops $S_a, S_b$ such that $\text{offset}_a \le p \le \text{offset}_b$.
   - Computes local segment progress $t_{\text{seg}} = (p - \text{offset}_a) / (\text{offset}_b - \text{offset}_a)$.
   - Evaluates the stop's easing curve (defaulting to the animation's `animation-timing-function`).
4. **Property Interpolation**:
   - **Transforms**: Fast decomposition into translation $(dx, dy)$, scale $(sx, sy)$, and rotation ($\theta$). Interpolates components linearly and reconstructs the transform string or matrix. Percentage translations (e.g. `translateY(-25%)`) resolve against node dimensions.
   - **Opacity**: Direct scalar linear interpolation clamped to $[0.0, 1.0]$.
   - **Colors**: Perceptual interpolation in Oklab space (`j2v-animation::color`).
   - **Filter & Box Shadows**: Component-wise token interpolation.

### Zero-Allocation Fast Path

Transform and opacity are handled by `evaluate_css_transform_opacity_with_base`, which avoids cloning the node's `Style`. Animation specs are parsed once per node/frame and reused by the styling and transform/opacity evaluators. Styling channels (color, shadows, filters, etc.) use a cloned `Style`, but transform/opacity are never written there, preventing double application.

