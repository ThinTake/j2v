# Animation & Interpolation Engine: Easing, Presets, and Transforms

## 1. Overview

Motion in J2V is declarative and structured across three levels:
1. **Scene Transitions:** Crossfades, directional slides, and wipes between scenes.
2. **Preset Node Animations:** Rapid entrance (`animationIn`) and exit (`animationOut`) primitives (`fadeInUp`, `zoomIn`, `slideInLeft`).
3. **Keyframe Property Tracks:** Interpolation of arbitrary CSS properties (`opacity`, `transform`, `backgroundColor`, `borderRadius`, `fontSize`) over custom timelines.

```
Node Timeline: [resolvedStart ──────────────────────────────── resolvedEnd]
                ▲                      ▲                     ▲
                │                      │                     │
          animationIn             animations[]          animationOut
       (Entrance Preset)       (Keyframe Tracks)       (Exit Preset)
       duration: 0.8s          trigger: 1.5s           duration: 0.5s
       t in [0.0 .. 0.8]s      duration: 0.6s          t in [end-0.5 .. end]s
```

---

## 2. Easing & Timing Functions

All animations compute a normalized progress parameter $\tau \in [0.0, 1.0]$:
$$\tau = \text{clamp}\left(\frac{t - t_{\text{start}}}{\text{duration}}, 0.0, 1.0\right)$$
The eased progression factor $e \in [0.0, 1.0]$ is obtained via an easing function $e = E(\tau)$.

### 2.1 Easing Type & Cubic-Bezier Solver

```rust
// crates/j2v-animation/src/easing.rs

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    Ease,              // cubic-bezier(0.25, 0.1, 0.25, 1.0)
    EaseIn,            // cubic-bezier(0.42, 0.0, 1.0, 1.0)
    EaseOut,           // cubic-bezier(0.0, 0.0, 0.58, 1.0)
    EaseInOut,         // cubic-bezier(0.42, 0.0, 0.58, 1.0)
    CubicBezier(f32, f32, f32, f32),
    Spring { stiffness: f32, damping: f32, mass: f32 },
}

impl Easing {
    pub fn evaluate(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Ease => solve_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Easing::EaseIn => solve_cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
            Easing::EaseOut => solve_cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
            Easing::EaseInOut => solve_cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Easing::CubicBezier(x1, y1, x2, y2) => solve_cubic_bezier(*x1, *y1, *x2, *y2, t),
            Easing::Spring { stiffness, damping, mass } => solve_spring(*stiffness, *damping, *mass, t),
        }
    }
}

/// Solves cubic-bezier parametric curve using Newton-Raphson root finding
fn solve_cubic_bezier(p1x: f32, p1y: f32, p2x: f32, p2y: f32, x: f32) -> f32 {
    let mut t = x;
    // 5 iterations of Newton-Raphson are sufficient for sub-pixel precision
    for _ in 0..5 {
        let current_x = 3.0 * (1.0 - t).powi(2) * t * p1x
            + 3.0 * (1.0 - t) * t.powi(2) * p2x
            + t.powi(3);
        let dx = 3.0 * (1.0 - t).powi(2) * p1x
            + 6.0 * (1.0 - t) * t * (p2x - p1x)
            + 3.0 * t.powi(2) * (1.0 - p2x);

        if dx.abs() < 1e-6 {
            break;
        }
        t -= (current_x - x) / dx;
        t = t.clamp(0.0, 1.0);
    }

    3.0 * (1.0 - t).powi(2) * t * p1y
        + 3.0 * (1.0 - t) * t.powi(2) * p2y
        + t.powi(3)
}

fn solve_spring(stiffness: f32, damping: f32, mass: f32, t: f32) -> f32 {
    let omega0 = (stiffness / mass).sqrt();
    let zeta = damping / (2.0 * (stiffness * mass).sqrt());

    if zeta < 1.0 {
        // Under-damped
        let omega_d = omega0 * (1.0 - zeta.powi(2)).sqrt();
        let envelope = (-zeta * omega0 * t).exp();
        1.0 - envelope * ((omega_d * t).cos() + (zeta * omega0 / omega_d) * (omega_d * t).sin())
    } else {
        // Critically / over-damped
        1.0 - (-(omega0 * t)).exp() * (1.0 + omega0 * t)
    }
}
```

---

## 3. Preset Animation Mechanics

Presets provide high-level animation behaviors without requiring verbose keyframe declarations:

```rust
// crates/j2v-animation/src/presets.rs

use crate::easing::Easing;
use glam::{Mat4, Vec3};

pub struct AnimatedTransformState {
    pub opacity: f32,
    pub transform: Mat4,
}

pub fn evaluate_preset_in(
    preset: &str,
    progress: f32,
    distance: Option<f32>,
) -> AnimatedTransformState {
    let d = distance.unwrap_or(50.0);
    let eased = Easing::EaseOut.evaluate(progress);

    match preset {
        "fadeIn" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::IDENTITY,
        },
        "fadeInUp" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, d * (1.0 - eased), 0.0)),
        },
        "fadeInDown" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, -d * (1.0 - eased), 0.0)),
        },
        "slideInLeft" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::from_translation(Vec3::new(-d * (1.0 - eased), 0.0, 0.0)),
        },
        "slideInRight" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::from_translation(Vec3::new(d * (1.0 - eased), 0.0, 0.0)),
        },
        "zoomIn" | "scaleIn" => {
            let scale = 0.8 + 0.2 * eased;
            AnimatedTransformState {
                opacity: eased,
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "bounceIn" => {
            let spring_val = Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0 }.evaluate(progress);
            AnimatedTransformState {
                opacity: progress.clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(spring_val, spring_val, 1.0)),
            }
        }
        _ => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
    }
}
```

---

## 4. 2D Transform Decomposition & Matrix Interpolation

When keyframing CSS transforms (e.g. from `"translateX(0px) rotate(0deg)"` to `"translateX(100px) rotate(45deg) scale(1.2)"`), direct 4x4 matrix lerping causes distortion. `j2v-animation` decomposes transforms into fundamental components:

$$\text{Transform} = \text{Translation}(T_x, T_y) \times \text{Rotation}(\theta) \times \text{Scale}(S_x, S_y) \times \text{Skew}(\phi_x, \phi_y)$$

```rust
// crates/j2v-animation/src/transform.rs

use glam::{Mat4, Vec2, Vec3};

#[derive(Debug, Clone, Copy)]
pub struct DecomposedTransform {
    pub translation: Vec2,
    pub scale: Vec2,
    pub rotation: f32, // Radians
    pub skew: Vec2,
}

impl DecomposedTransform {
    pub fn identity() -> Self {
        Self {
            translation: Vec2::ZERO,
            scale: Vec2::ONE,
            rotation: 0.0,
            skew: Vec2::ZERO,
        }
    }

    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, t),
            scale: self.scale.lerp(other.scale, t),
            rotation: self.rotation + (other.rotation - self.rotation) * t,
            skew: self.skew.lerp(other.skew, t),
        }
    }

    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_translation(Vec3::new(self.translation.x, self.translation.y, 0.0))
            * Mat4::from_rotation_z(self.rotation)
            * Mat4::from_scale(Vec3::new(self.scale.x, self.scale.y, 1.0))
    }
}
```

---

## 5. High-Fidelity Color Interpolation (Oklab)

Standard RGB interpolation produces dull, greyish colors in intermediate frames (e.g., transitioning between blue `#0000ff` and yellow `#ffff00` passes through an ugly dark grey).

`j2v-animation` interpolates colors in the **Oklab** perceptual color space:

```rust
// crates/j2v-animation/src/color.rs

use skia_safe::Color4f;

/// Interpolates two colors in Oklab color space for perceptually uniform gradients
pub fn lerp_color_oklab(c1: Color4f, c2: Color4f, t: f32) -> Color4f {
    let lab1 = srgb_to_oklab(c1.r, c1.g, c1.b);
    let lab2 = srgb_to_oklab(c2.r, c2.g, c2.b);

    let l = lab1[0] + (lab2[0] - lab1[0]) * t;
    let a = lab1[1] + (lab2[1] - lab1[1]) * t;
    let b = lab1[2] + (lab2[2] - lab1[2]) * t;
    let alpha = c1.a + (c2.a - c1.a) * t;

    let (r, g, b) = oklab_to_srgb(l, a, b);
    Color4f::new(r, g, b, alpha)
}

fn srgb_to_oklab(r: f32, g: f32, b: f32) -> [f32; 3] {
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    [
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    ]
}

fn oklab_to_srgb(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;

    let l = l_.powi(3);
    let m = m_.powi(3);
    let s = s_.powi(3);

    (
        (+4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s).clamp(0.0, 1.0),
        (-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s).clamp(0.0, 1.0),
        (-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s).clamp(0.0, 1.0),
    )
}
```

---

## 6. Scene Transition Engine

Transitions composite outgoing Scene $A$ and incoming Scene $B$ during the overlap window. Both scenes render to reused scratch surfaces (`RenderContext::scratch_pair`, allocated once), then `j2v-render/src/transition_blend.rs` composites once onto the main canvas. Steady-state frames keep the direct-draw fast path. All procedural noise is seeded (default: hash of the scene id) so a given (cut, frame) always renders identical pixels.

Pure cut math (eased progress, deterministic slat/stroke/drop/slice layouts) lives in `j2v-animation/src/transition.rs`, unit-tested without Skia.

| Transition | Params | Technique |
| :--- | :--- | :--- |
| **`cut`** | — | Hard cut, no overlap |
| **`fade` / `dissolve`** | — | Alpha crossfade |
| **`fadeToBlack`** | — | Two-phase dip through black |
| **`slideLeft/Right/Up/Down`** | — | Both scenes translate, fully opaque |
| **`wipeLeft/Right/Up/Down`** | — | Hard-edge clip reveal |
| **`diagonalWipe`** | `angle` deg, `feather` 0..1 | `save_layer` + `DstIn` axial gradient mask |
| **`zoomIn` / `zoomOut`** | — | Centered scale + fade |
| **`blinds`** | `count` slats, `direction` h/v | Union of staggered slat rects as one clip path |
| **`pixelate`** | — | Coarse mosaic of both snapshots, per-block A/B select by stable hash |
| **`paintBrush`** | `count` strokes | Stroke bands + jittered bristle dots as one clip path |
| **`liquidStreaks`** | `intensity` 0..1 | Vertical strip blits with sinusoidal offsets + settle veil |
| **`liquidDrops`** | `count` | Union of expanding droplet discs as one clip path |
| **`glitch`** | `intensity` 0..1 | Slice displacement + RGB channel-split ghosts + scanlines; snaps to clean $B$ at $p = 1$ |
| **`glitchReveal`** | `intensity` 0..1 | Same machinery under a $\sin(\pi p)$ envelope — resolves clean |
| **`pageTurn`** | — | Half-plane clip of $A$, blurred fold shadow on $B$, gradient backface flap (2D approximation; viewport-clipped, blur sigma capped for CPU budgets) |

Easing (`linear | ease | easeIn | easeOut | easeInOut | cubic-bezier(...)`) applies to the 0..1 cut progress. Defaults: `easeInOut` for wipes/masks/slides, `linear` for glitch, `easeOut` for pixelate/dissolve. Measured 1080p blend cost: 5–90ms per cut frame (CPU raster).
