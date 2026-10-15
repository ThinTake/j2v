#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    Ease,      // cubic-bezier(0.25, 0.1, 0.25, 1.0)
    EaseIn,    // cubic-bezier(0.42, 0.0, 1.0, 1.0)
    EaseOut,   // cubic-bezier(0.0, 0.0, 0.58, 1.0)
    EaseInOut, // cubic-bezier(0.42, 0.0, 0.58, 1.0)
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
    SpringSimple,
    Steps(usize, bool),
    CubicBezier(f32, f32, f32, f32),
    Spring { stiffness: f32, damping: f32, mass: f32 },
}

impl Easing {
    pub fn parse(s: &str) -> Self {
        let trimmed = s.trim();
        let clean = trimmed.to_lowercase().replace(['-', '_'], "");
        match clean.as_str() {
            "linear" => Easing::Linear,
            "ease" => Easing::Ease,
            "easein" => Easing::EaseIn,
            "easeout" => Easing::EaseOut,
            "easeinout" => Easing::EaseInOut,
            "easeincubic" => Easing::EaseInCubic,
            "easeoutcubic" => Easing::EaseOutCubic,
            "easeinoutcubic" => Easing::EaseInOutCubic,
            "easeinback" => Easing::EaseInBack,
            "easeoutback" => Easing::EaseOutBack,
            "easeinoutback" => Easing::EaseInOutBack,
            "easeinelastic" => Easing::EaseInElastic,
            "easeoutelastic" => Easing::EaseOutElastic,
            "easeinbounce" => Easing::EaseInBounce,
            "easeoutbounce" => Easing::EaseOutBounce,
            "easeinoutbounce" => Easing::EaseInOutBounce,
            "spring" => Easing::SpringSimple,
            _ => {
                if trimmed.starts_with("cubic-bezier(") && trimmed.ends_with(')') {
                    let inner = &trimmed[13..trimmed.len() - 1];
                    let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
                    if parts.len() == 4 {
                        if let (Ok(x1), Ok(y1), Ok(x2), Ok(y2)) = (
                            parts[0].parse::<f32>(),
                            parts[1].parse::<f32>(),
                            parts[2].parse::<f32>(),
                            parts[3].parse::<f32>(),
                        ) {
                            return Easing::CubicBezier(x1, y1, x2, y2);
                        }
                    }
                }
                if trimmed.starts_with("steps(") && trimmed.ends_with(')') {
                    let inner = &trimmed[6..trimmed.len() - 1];
                    let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
                    if let Ok(n) = parts[0].parse::<usize>() {
                        if n >= 1 {
                            let is_start = parts.get(1).map(|p| p.eq_ignore_ascii_case("start") || p.eq_ignore_ascii_case("jump-start")).unwrap_or(false);
                            return Easing::Steps(n, is_start);
                        }
                    }
                }
                Easing::EaseOut // Default
            }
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
            Easing::Spring { stiffness, damping, mass } => {
                solve_spring(*stiffness, *damping, *mass, t)
            }
        }
    }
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

fn solve_spring(stiffness: f32, damping: f32, mass: f32, t: f32) -> f32 {
    let omega0 = (stiffness / mass).sqrt();
    let zeta = damping / (2.0 * (stiffness * mass).sqrt());

    if zeta < 1.0 {
        // Under-damped spring
        let omega_d = omega0 * (1.0 - zeta.powi(2)).sqrt();
        let envelope = (-zeta * omega0 * t).exp();
        1.0 - envelope * ((omega_d * t).cos() + (zeta * omega0 / omega_d) * (omega_d * t).sin())
    } else {
        // Critically / over-damped
        1.0 - (-(omega0 * t)).exp() * (1.0 + omega0 * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
