#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    Ease,      // cubic-bezier(0.25, 0.1, 0.25, 1.0)
    EaseIn,    // cubic-bezier(0.42, 0.0, 1.0, 1.0)
    EaseOut,   // cubic-bezier(0.0, 0.0, 0.58, 1.0)
    EaseInOut, // cubic-bezier(0.42, 0.0, 0.58, 1.0)
    CubicBezier(f32, f32, f32, f32),
    Spring { stiffness: f32, damping: f32, mass: f32 },
}

impl Easing {
    pub fn parse(s: &str) -> Self {
        let trimmed = s.trim();
        match trimmed.to_lowercase().as_str() {
            "linear" => Easing::Linear,
            "ease" => Easing::Ease,
            "easein" | "ease-in" => Easing::EaseIn,
            "easeout" | "ease-out" => Easing::EaseOut,
            "easeinout" | "ease-in-out" => Easing::EaseInOut,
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
                Easing::EaseOut // Default
            }
        }
    }

    pub fn evaluate(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Ease => solve_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Easing::EaseIn => solve_cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
            Easing::EaseOut => solve_cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
            Easing::EaseInOut => solve_cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Easing::CubicBezier(x1, y1, x2, y2) => solve_cubic_bezier(*x1, *y1, *x2, *y2, t),
            Easing::Spring { stiffness, damping, mass } => {
                solve_spring(*stiffness, *damping, *mass, t)
            }
        }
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
