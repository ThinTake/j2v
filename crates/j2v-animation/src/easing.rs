#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    Ease,      // cubic-bezier(0.25, 0.1, 0.25, 1.0)
    EaseIn,    // cubic-bezier(0.42, 0.0, 1.0, 1.0)
    EaseOut,   // cubic-bezier(0.0, 0.0, 0.58, 1.0)
    EaseInOut, // cubic-bezier(0.42, 0.0, 0.58, 1.0)
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInQuint,
    EaseOutQuint,
    EaseInOutQuint,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
    SpringSimple,
    Steps(usize, bool),
    CubicBezier(f32, f32, f32, f32),
    Spring { stiffness: f32, damping: f32, mass: f32, velocity: f32 },
}

impl Easing {
    pub fn parse(s: &str) -> Self {
        // Shared authoring syntax lives in j2v-types (validator uses it too).
        // Render keeps the historical silent-fallback to EaseOut for unknown
        // strings; validation is where strictness lives.
        match j2v_types::EasingSpec::parse(s) {
            Ok(j2v_types::EasingSpec::Spring { stiffness, damping, mass, velocity }) => {
                Easing::Spring { stiffness, damping, mass, velocity }
            }
            Ok(j2v_types::EasingSpec::CubicBezier(nums)) => {
                Easing::CubicBezier(nums[0], nums[1], nums[2], nums[3])
            }
            Ok(j2v_types::EasingSpec::Steps { count, start }) => {
                Easing::Steps(count, start)
            }
            Ok(j2v_types::EasingSpec::Named(name)) => {
                let clean = name.to_lowercase().replace(['-', '_'], "");
                match clean.as_str() {
                    "linear" => Easing::Linear,
            "ease" => Easing::Ease,
            "easein" => Easing::EaseIn,
            "easeout" => Easing::EaseOut,
            "easeinout" => Easing::EaseInOut,
            "easeinsine" => Easing::EaseInSine,
            "easeoutsine" => Easing::EaseOutSine,
            "easeinoutsine" => Easing::EaseInOutSine,
            "easeinquad" => Easing::EaseInQuad,
            "easeoutquad" => Easing::EaseOutQuad,
            "easeinoutquad" => Easing::EaseInOutQuad,
            "easeincubic" => Easing::EaseInCubic,
            "easeoutcubic" => Easing::EaseOutCubic,
            "easeinoutcubic" => Easing::EaseInOutCubic,
            "easeinquart" => Easing::EaseInQuart,
            "easeoutquart" => Easing::EaseOutQuart,
            "easeinoutquart" => Easing::EaseInOutQuart,
            "easeinquint" => Easing::EaseInQuint,
            "easeoutquint" => Easing::EaseOutQuint,
            "easeinoutquint" => Easing::EaseInOutQuint,
            "easeinexpo" => Easing::EaseInExpo,
            "easeoutexpo" => Easing::EaseOutExpo,
            "easeinoutexpo" => Easing::EaseInOutExpo,
            "easeincirc" => Easing::EaseInCirc,
            "easeoutcirc" => Easing::EaseOutCirc,
            "easeinoutcirc" => Easing::EaseInOutCirc,
            "easeinback" => Easing::EaseInBack,
            "easeoutback" => Easing::EaseOutBack,
            "easeinoutback" => Easing::EaseInOutBack,
            "easeinelastic" => Easing::EaseInElastic,
            "easeoutelastic" => Easing::EaseOutElastic,
            "easeinoutelastic" => Easing::EaseInOutElastic,
            "easeinbounce" => Easing::EaseInBounce,
            "easeoutbounce" => Easing::EaseOutBounce,
            "easeinoutbounce" => Easing::EaseInOutBounce,
            "spring" => Easing::SpringSimple,
                    _ => Easing::EaseOut,
                }
            }
            Err(_) => Easing::EaseOut,
        }
    }

    pub fn evaluate(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Ease => solve_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Easing::EaseIn => t * t,
            Easing::EaseOut => t * (2.0 - t),
            Easing::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    -1.0 + (4.0 - 2.0 * t) * t
                }
            }
            Easing::EaseInSine => 1.0 - (t * std::f32::consts::FRAC_PI_2).cos(),
            Easing::EaseOutSine => (t * std::f32::consts::FRAC_PI_2).sin(),
            Easing::EaseInOutSine => (1.0 - (std::f32::consts::PI * t).cos()) * 0.5,
            Easing::EaseInQuad => t * t,
            Easing::EaseOutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Easing::EaseInOutQuad => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) * 0.5
                }
            }
            Easing::EaseInCubic => t * t * t,
            Easing::EaseOutCubic => {
                let t1 = t - 1.0;
                t1 * t1 * t1 + 1.0
            }
            Easing::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    (t - 1.0) * (2.0 * t - 2.0) * (2.0 * t - 2.0) + 1.0
                }
            }
            Easing::EaseInQuart => t * t * t * t,
            Easing::EaseOutQuart => 1.0 - (1.0 - t).powi(4),
            Easing::EaseInOutQuart => {
                if t < 0.5 {
                    8.0 * t * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(4) * 0.5
                }
            }
            Easing::EaseInQuint => t.powi(5),
            Easing::EaseOutQuint => 1.0 - (1.0 - t).powi(5),
            Easing::EaseInOutQuint => {
                if t < 0.5 {
                    16.0 * t.powi(5)
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(5) * 0.5
                }
            }
            Easing::EaseInExpo => {
                if t <= 0.0 {
                    0.0
                } else {
                    2.0f32.powf(10.0 * t - 10.0)
                }
            }
            Easing::EaseOutExpo => {
                if t >= 1.0 {
                    1.0
                } else {
                    1.0 - 2.0f32.powf(-10.0 * t)
                }
            }
            Easing::EaseInOutExpo => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else if t < 0.5 {
                    2.0f32.powf(20.0 * t - 10.0) * 0.5
                } else {
                    (2.0 - 2.0f32.powf(-20.0 * t + 10.0)) * 0.5
                }
            }
            Easing::EaseInCirc => 1.0 - (1.0 - t * t).sqrt(),
            Easing::EaseOutCirc => (1.0 - (t - 1.0) * (t - 1.0)).sqrt(),
            Easing::EaseInOutCirc => {
                if t < 0.5 {
                    (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) * 0.5
                } else {
                    ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) * 0.5
                }
            }
            Easing::EaseInBack => {
                let s = 1.70158;
                t * t * ((s + 1.0) * t - s)
            }
            Easing::EaseOutBack => {
                let s = 1.70158;
                let t1 = t - 1.0;
                t1 * t1 * ((s + 1.0) * t1 + s) + 1.0
            }
            Easing::EaseInOutBack => {
                let s = 1.70158 * 1.525;
                let mut t2 = t * 2.0;
                if t2 < 1.0 {
                    0.5 * (t2 * t2 * ((s + 1.0) * t2 - s))
                } else {
                    t2 -= 2.0;
                    0.5 * (t2 * t2 * ((s + 1.0) * t2 + s) + 2.0)
                }
            }
            Easing::EaseInElastic => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let p = (t - 1.0) - 0.075;
                    -(2.0f32.powf(10.0 * (t - 1.0))) * ((p * 2.0 * std::f32::consts::PI / 0.3).sin())
                }
            }
            Easing::EaseOutElastic => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let p = t - 0.075;
                    2.0f32.powf(-10.0 * t) * ((p * 2.0 * std::f32::consts::PI / 0.3).sin()) + 1.0
                }
            }
            Easing::EaseInOutElastic => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let c = (2.0 * std::f32::consts::PI) / 0.45;
                    if t < 0.5 {
                        -(2.0f32.powf(20.0 * t - 10.0)
                            * ((20.0 * t - 11.125) * c).sin())
                            * 0.5
                    } else {
                        (2.0f32.powf(-20.0 * t + 10.0)
                            * ((20.0 * t - 11.125) * c).sin())
                            * 0.5
                            + 1.0
                    }
                }
            }
            Easing::EaseInBounce => 1.0 - bounce_out(1.0 - t),
            Easing::EaseOutBounce => bounce_out(t),
            Easing::EaseInOutBounce => {
                if t < 0.5 {
                    (1.0 - bounce_out(1.0 - 2.0 * t)) * 0.5
                } else {
                    (1.0 + bounce_out(2.0 * t - 1.0)) * 0.5
                }
            }
            Easing::SpringSimple => {
                1.0 - (t * 4.5 * std::f32::consts::PI).cos() * (-t * 6.0).exp()
            }
            Easing::Steps(n, is_start) => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else if *is_start {
                    ((t * *n as f32).floor() + 1.0) / *n as f32
                } else {
                    (t * *n as f32).floor() / *n as f32
                }
            }
            Easing::CubicBezier(x1, y1, x2, y2) => solve_cubic_bezier(*x1, *y1, *x2, *y2, t),
            Easing::Spring { stiffness, damping, mass, velocity } => {
                if t <= 0.0 {
                    return 0.0;
                }
                if t >= 1.0 {
                    return 1.0;
                }
                let rest = spring_rest_time(*stiffness, *damping, *mass);
                solve_spring_physical(*stiffness, *damping, *mass, *velocity, t * rest)
            }
        }
    }
}

/// Natural rest time (seconds of spring-time) for the fill-the-window
/// semantics. `duration` controls wall-clock speed; `k`/`c`/`m` control
/// shape. Clamped to [0.15, 4.0] so extreme parameters stay sane.
pub fn spring_rest_time(stiffness: f32, damping: f32, mass: f32) -> f32 {
    let k = stiffness.clamp(1.0, 1000.0).max(0.001) as f64;
    let c = damping.clamp(0.0, 200.0).max(0.0) as f64;
    let m = mass.clamp(0.1, 10.0).max(0.001) as f64;
    let omega0 = (k / m).sqrt();
    if !omega0.is_finite() || omega0 <= 0.0 {
        return 1.0;
    }
    let mut zeta = c / (2.0 * (k * m).sqrt());
    if !zeta.is_finite() {
        zeta = 1.0;
    }
    zeta = zeta.max(0.02);
    let tol: f64 = 0.001;
    let log = -tol.ln();
    let rest = if (zeta - 1.0).abs() < 1e-4 {
        log / omega0
    } else if zeta < 1.0 {
        log / (zeta * omega0)
    } else {
        let root = omega0 * (zeta - (zeta * zeta - 1.0).sqrt());
        if root <= 1e-9 {
            log / omega0
        } else {
            log / root
        }
    };
    (rest * 1.2).clamp(0.15, 4.0) as f32
}

fn solve_spring_physical(
    stiffness: f32,
    damping: f32,
    mass: f32,
    velocity: f32,
    tau: f32,
) -> f32 {
    let k = stiffness.clamp(1.0, 1000.0).max(0.001) as f64;
    let c = damping.clamp(0.0, 200.0).max(0.0) as f64;
    let m = mass.clamp(0.1, 10.0).max(0.001) as f64;
    let v0 = (velocity as f64).clamp(-20.0, 20.0);
    let t = tau.max(0.0) as f64;
    let omega0 = (k / m).sqrt();
    let mut zeta = c / (2.0 * (k * m).sqrt());
    if !zeta.is_finite() {
        zeta = 1.0;
    }
    zeta = zeta.max(0.02);
    let x = if (zeta - 1.0).abs() < 1e-4 {
        // Critically damped: x = 1 - e^{-wt}(1 + wt) + v0 t e^{-wt}.
        1.0 - (-omega0 * t).exp() * (1.0 + omega0 * t) + v0 * t * (-omega0 * t).exp()
    } else if zeta < 1.0 {
        let wd = omega0 * (1.0 - zeta * zeta).sqrt();
        if wd <= 1e-9 {
            1.0 - (-zeta * omega0 * t).exp()
        } else {
            1.0 - (-zeta * omega0 * t).exp()
                * ((wd * t).cos() + ((zeta * omega0 - v0) / wd) * (wd * t).sin())
        }
    } else {
        let wd = omega0 * (zeta * zeta - 1.0).sqrt();
        if wd <= 1e-9 {
            1.0 - (-omega0 * t).exp() * (1.0 + omega0 * t)
        } else {
            1.0 - (-zeta * omega0 * t).exp()
                * ((wd * t).cosh() + ((zeta * omega0 - v0) / wd) * (wd * t).sinh())
        }
    };
    if !x.is_finite() {
        return 1.0;
    }
    x as f32
}

fn bounce_out(mut t: f32) -> f32 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        t -= 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        t -= 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        t -= 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

/// Solves cubic-bezier parametric curve using Newton-Raphson root finding
fn solve_cubic_bezier(p1x: f32, p1y: f32, p2x: f32, p2y: f32, x: f32) -> f32 {
    let mut t = x;
    for _ in 0..6 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_polynomial_easing_families() {
        assert_eq!(Easing::parse("easeInOutSine"), Easing::EaseInOutSine);
        assert_eq!(Easing::parse("ease-in-out-sine"), Easing::EaseInOutSine);
        assert_eq!(Easing::parse("easeOutQuad"), Easing::EaseOutQuad);
        assert_eq!(Easing::parse("easeInOutQuart"), Easing::EaseInOutQuart);
        assert_eq!(Easing::parse("easeOutQuint"), Easing::EaseOutQuint);
        assert_eq!(Easing::parse("easeInExpo"), Easing::EaseInExpo);
        assert_eq!(Easing::parse("easeInOutCirc"), Easing::EaseInOutCirc);
        assert_eq!(Easing::parse("easeInOutElastic"), Easing::EaseInOutElastic);

        for easing in [
            Easing::EaseInSine,
            Easing::EaseOutSine,
            Easing::EaseInOutSine,
            Easing::EaseInQuad,
            Easing::EaseOutQuad,
            Easing::EaseInOutQuad,
            Easing::EaseInQuart,
            Easing::EaseOutQuart,
            Easing::EaseInOutQuart,
            Easing::EaseInQuint,
            Easing::EaseOutQuint,
            Easing::EaseInOutQuint,
            Easing::EaseInExpo,
            Easing::EaseOutExpo,
            Easing::EaseInOutExpo,
            Easing::EaseInCirc,
            Easing::EaseOutCirc,
            Easing::EaseInOutCirc,
            Easing::EaseInOutElastic,
        ] {
            assert!((easing.evaluate(0.0) - 0.0).abs() < 1e-4, "{easing:?} at 0");
            assert!((easing.evaluate(1.0) - 1.0).abs() < 1e-4, "{easing:?} at 1");
        }
    }

    #[test]
    fn test_easings_bit_identical_to_ts() {
        // Sampled at midpoint t = 0.5
        assert_eq!(Easing::Linear.evaluate(0.5), 0.5);
        assert_eq!(Easing::EaseIn.evaluate(0.5), 0.25);
        assert_eq!(Easing::EaseOut.evaluate(0.5), 0.75);
        assert_eq!(Easing::EaseInOut.evaluate(0.5), 0.5);
        assert_eq!(Easing::EaseInCubic.evaluate(0.5), 0.125);
        assert_eq!(Easing::EaseOutCubic.evaluate(0.5), 0.875);
        assert_eq!(Easing::EaseInOutCubic.evaluate(0.5), 0.5);

        // Steps
        let steps_end = Easing::Steps(4, false);
        assert_eq!(steps_end.evaluate(0.1), 0.0);
        assert_eq!(steps_end.evaluate(0.3), 0.25);
        assert_eq!(steps_end.evaluate(0.6), 0.5);
        assert_eq!(steps_end.evaluate(1.0), 1.0);

        // Easing parse
        assert_eq!(Easing::parse("ease-in"), Easing::EaseIn);
        assert_eq!(Easing::parse("easeIn"), Easing::EaseIn);
        assert_eq!(Easing::parse("ease_out"), Easing::EaseOut);
        assert_eq!(Easing::parse("easeInOut"), Easing::EaseInOut);
        assert_eq!(Easing::parse("spring"), Easing::SpringSimple);
    }

    #[test]
    fn test_parameterized_spring_parses() {
        assert_eq!(
            Easing::parse("spring(stiffness: 120, damping: 14)"),
            Easing::Spring { stiffness: 120.0, damping: 14.0, mass: 1.0, velocity: 0.0 }
        );
        assert_eq!(
            Easing::parse("spring(120, 14, 1)"),
            Easing::Spring { stiffness: 120.0, damping: 14.0, mass: 1.0, velocity: 0.0 }
        );
        assert_eq!(
            Easing::parse("springSnappy"),
            Easing::Spring { stiffness: 220.0, damping: 14.0, mass: 1.0, velocity: 0.0 }
        );
        // Malformed springs keep the historical silent fallback.
        assert_eq!(Easing::parse("spring(stiffness: nope)"), Easing::EaseOut);
    }

    #[test]
    fn test_spring_endpoints_exact() {
        for (k, c, m) in [(120.0, 14.0, 1.0), (220.0, 10.0, 1.0), (60.0, 18.0, 1.0), (300.0, 30.0, 0.5)] {
            let e = Easing::Spring { stiffness: k, damping: c, mass: m, velocity: 0.0 };
            assert_eq!(e.evaluate(0.0), 0.0, "k={k} c={c} m={m} at 0");
            assert_eq!(e.evaluate(1.0), 1.0, "k={k} c={c} m={m} at 1");
        }
    }

    #[test]
    fn test_spring_regimes() {
        // Under-damped overshoots above 1 at least once.
        let under = Easing::Spring { stiffness: 220.0, damping: 10.0, mass: 1.0, velocity: 0.0 };
        let mut overshoot = false;
        for i in 0..=100 {
            if under.evaluate(i as f32 / 100.0) > 1.0 {
                overshoot = true;
                break;
            }
        }
        assert!(overshoot, "under-damped spring should overshoot");

        // Critically / over-damped never overshoot.
        for (k, c, m) in [(180.0, 30.0, 1.0), (60.0, 40.0, 1.0), (100.0, 60.0, 1.0)] {
            let e = Easing::Spring { stiffness: k, damping: c, mass: m, velocity: 0.0 };
            for i in 0..=100 {
                let v = e.evaluate(i as f32 / 100.0);
                assert!(v <= 1.0 + 1e-4, "no overshoot k={k} c={c} t={i}: {v}");
                assert!(v.is_finite());
            }
        }

        // Over-damped is monotonic (non-decreasing samples).
        let over = Easing::Spring { stiffness: 100.0, damping: 60.0, mass: 1.0, velocity: 0.0 };
        let mut prev = 0.0;
        for i in 0..=100 {
            let v = over.evaluate(i as f32 / 100.0);
            assert!(v + 1e-4 >= prev, "monotonic at {i}: {prev} -> {v}");
            prev = v;
        }
    }

    #[test]
    fn test_spring_rest_time_and_finiteness() {
        assert!((spring_rest_time(180.0, 12.0, 1.0) - 1.0).is_finite());
        assert!(spring_rest_time(180.0, 12.0, 1.0) >= 0.15);
        assert!(spring_rest_time(180.0, 12.0, 1.0) <= 4.0);
        assert!(spring_rest_time(1.0, 200.0, 10.0) <= 4.0);
        assert!(spring_rest_time(1000.0, 0.1, 0.1) <= 4.0);
        // Grid: no NaN/Inf.
        for k in [1.0, 60.0, 180.0, 1000.0] {
            for c in [0.1, 5.0, 12.0, 200.0] {
                let e = Easing::Spring { stiffness: k, damping: c, mass: 1.0, velocity: 0.0 };
                for i in 0..=20 {
                    let v = e.evaluate(i as f32 / 20.0);
                    assert!(v.is_finite(), "k={k} c={c} i={i}: {v}");
                }
            }
        }
    }

    #[test]
    fn test_spring_velocity_initial_slope() {
        let still = Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0, velocity: 0.0 };
        let pushed = Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0, velocity: 5.0 };
        assert_eq!(still.evaluate(0.0), 0.0);
        assert_eq!(pushed.evaluate(0.0), 0.0);
        // Positive initial velocity starts faster.
        assert!(pushed.evaluate(0.02) > still.evaluate(0.02));
        assert_eq!(pushed.evaluate(1.0), 1.0);
    }
}
