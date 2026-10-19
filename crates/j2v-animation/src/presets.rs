use glam::{Mat4, Vec3};
use crate::easing::Easing;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimatedTransformState {
    pub opacity: f32,
    pub transform: Mat4,
}

pub fn evaluate_preset_in(
    preset: &str,
    progress: f32,
    easing: Option<&str>,
    distance: Option<f32>,
) -> AnimatedTransformState {
    let d = distance.unwrap_or(40.0);
    let easing_fn = easing.map(Easing::parse).unwrap_or(Easing::EaseOut);
    let eased = easing_fn.evaluate(progress);

    match preset.to_lowercase().as_str() {
        "fadein" | "fade" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::IDENTITY,
        },
        "fadeinup" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, d * (1.0 - eased), 0.0)),
        },
        "fadeindown" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, -d * (1.0 - eased), 0.0)),
        },
        "slideinleft" | "slideleft" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(-d * (1.0 - eased), 0.0, 0.0)),
        },
        "slideinright" | "slideright" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(d * (1.0 - eased), 0.0, 0.0)),
        },
        "fadeinleft" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(-d * (1.0 - eased), 0.0, 0.0)),
        },
        "fadeinright" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(d * (1.0 - eased), 0.0, 0.0)),
        },
        "scaleinx" | "flip" | "flipx" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_scale(Vec3::new(eased, 1.0, 1.0)),
        },
        "scaleiny" | "flipy" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_scale(Vec3::new(1.0, eased, 1.0)),
        },
        "bounce" => {
            let bounce_fn = Easing::EaseOutBounce;
            let val = bounce_fn.evaluate(progress);
            AnimatedTransformState {
                opacity: 1.0,
                transform: Mat4::from_translation(Vec3::new(0.0, -100.0 * (1.0 - val), 0.0)),
            }
        },
        "zoomin" | "zoom" | "scalein" | "scale" => {
            let scale = 0.8 + 0.2 * eased;
            AnimatedTransformState {
                opacity: eased,
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "bouncein" => {
            let spring = Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0 };
            let val = spring.evaluate(progress);
            AnimatedTransformState {
                opacity: progress.clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(val, val, 1.0)),
            }
        }
        "popin" | "pop" => {
            let spring = Easing::Spring { stiffness: 220.0, damping: 10.0, mass: 1.0 };
            let val = spring.evaluate(progress);
            AnimatedTransformState {
                opacity: progress.clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(val, val, 1.0)),
            }
        }
        "rotatein" | "spin" => {
            let angle = (1.0 - eased) * -0.35;
            let scale = 0.7 + 0.3 * eased;
            let rot = Mat4::from_rotation_z(angle);
            let sc = Mat4::from_scale(Vec3::new(scale, scale, 1.0));
            AnimatedTransformState {
                opacity: eased,
                transform: rot * sc,
            }
        }
        "slideinup" | "slideup" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, d * (1.0 - eased), 0.0)),
        },
        "slideindown" | "slidedown" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::from_translation(Vec3::new(0.0, -d * (1.0 - eased), 0.0)),
        },
        "typing" | "typewriter" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
        "blur" | "blurin" => AnimatedTransformState {
            opacity: eased,
            transform: Mat4::IDENTITY,
        },
        _ => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
    }
}

pub fn evaluate_preset_out(
    preset: &str,
    progress: f32, // 0.0 (just starting exit) to 1.0 (fully exited)
    easing: Option<&str>,
    distance: Option<f32>,
) -> AnimatedTransformState {
    let d = distance.unwrap_or(40.0);
    let easing_fn = easing.map(Easing::parse).unwrap_or(Easing::EaseIn);
    let eased = easing_fn.evaluate(progress);

    match preset.to_lowercase().as_str() {
        "fadeout" | "fade" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::IDENTITY,
        },
        "fadeoutdown" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(0.0, d * eased, 0.0)),
        },
        "fadeoutup" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(0.0, -d * eased, 0.0)),
        },
        "slideoutleft" | "slideleft" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(-d * eased, 0.0, 0.0)),
        },
        "slideoutright" | "slideright" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(d * eased, 0.0, 0.0)),
        },
        "slideoutup" | "slideup" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(0.0, -d * eased, 0.0)),
        },
        "slideoutdown" | "slidedown" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(0.0, d * eased, 0.0)),
        },
        "fadeoutleft" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(-d * eased, 0.0, 0.0)),
        },
        "fadeoutright" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_translation(Vec3::new(d * eased, 0.0, 0.0)),
        },
        "scaleoutx" | "flip" | "flipx" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_scale(Vec3::new(1.0 - eased, 1.0, 1.0)),
        },
        "scaleouty" | "flipy" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::from_scale(Vec3::new(1.0, 1.0 - eased, 1.0)),
        },
        "zoomout" | "zoom" | "scaleout" | "scale" => {
            let scale = 1.0 - 0.2 * eased;
            AnimatedTransformState {
                opacity: 1.0 - eased,
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "popout" | "pop" => {
            let scale = (1.0 - eased).max(0.0);
            AnimatedTransformState {
                opacity: 1.0 - eased,
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "bounceout" => {
            let spring = Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0 };
            let val = spring.evaluate(1.0 - progress).max(0.0);
            AnimatedTransformState {
                opacity: (1.0 - progress).clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(val, val, 1.0)),
            }
        }
        "rotateout" | "spin" => {
            let angle = eased * 0.35;
            let scale = 1.0 - 0.3 * eased;
            let rot = Mat4::from_rotation_z(angle);
            let sc = Mat4::from_scale(Vec3::new(scale, scale, 1.0));
            AnimatedTransformState {
                opacity: 1.0 - eased,
                transform: rot * sc,
            }
        }
        "typing" | "typewriter" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
        "blur" | "blurout" => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::IDENTITY,
        },
        _ => AnimatedTransformState {
            opacity: 1.0 - eased,
            transform: Mat4::IDENTITY,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typing_and_typewriter_presets_in_and_out() {
        let state_in = evaluate_preset_in("typing", 0.5, None, None);
        assert_eq!(state_in.opacity, 1.0);
        assert_eq!(state_in.transform, Mat4::IDENTITY);

        let state_out = evaluate_preset_out("typewriter", 0.5, None, None);
        assert_eq!(state_out.opacity, 1.0);
        assert_eq!(state_out.transform, Mat4::IDENTITY);
    }

    #[test]
    fn test_blur_presets_in_and_out() {
        let state_in = evaluate_preset_in("blur", 0.5, Some("linear"), None);
        assert!((state_in.opacity - 0.5).abs() < 1e-4);
        assert_eq!(state_in.transform, Mat4::IDENTITY);

        let state_out = evaluate_preset_out("blurOut", 0.5, Some("linear"), None);
        assert!((state_out.opacity - 0.5).abs() < 1e-4);
        assert_eq!(state_out.transform, Mat4::IDENTITY);
    }
}

