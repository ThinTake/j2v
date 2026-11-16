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
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::IDENTITY,
        },
        "fadeinup" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, d * (1.0 - eased), 0.0)),
        },
        "fadeindown" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, -d * (1.0 - eased), 0.0)),
        },
        "slideinleft" | "slideleft" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(-d * (1.0 - eased), 0.0, 0.0)),
        },
        "slideinright" | "slideright" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(d * (1.0 - eased), 0.0, 0.0)),
        },
        "fadeinleft" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(-d * (1.0 - eased), 0.0, 0.0)),
        },
        "fadeinright" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(d * (1.0 - eased), 0.0, 0.0)),
        },
        "scaleinx" | "flip" | "flipx" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_scale(Vec3::new(eased, 1.0, 1.0)),
        },
        "scaleiny" | "flipy" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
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
                opacity: eased.clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "bouncein" => {
            let val = if let Some(e) = easing {
                Easing::parse(e).evaluate(progress)
            } else {
                Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0, velocity: 0.0 }.evaluate(progress)
            };
            AnimatedTransformState {
                opacity: progress.clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(val, val, 1.0)),
            }
        }
        "popin" | "pop" => {
            let val = if let Some(e) = easing {
                Easing::parse(e).evaluate(progress)
            } else {
                Easing::Spring { stiffness: 220.0, damping: 10.0, mass: 1.0, velocity: 0.0 }.evaluate(progress)
            };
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
                opacity: eased.clamp(0.0, 1.0),
                transform: rot * sc,
            }
        }
        "slideinup" | "slideup" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, d * (1.0 - eased), 0.0)),
        },
        "slideindown" | "slidedown" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, -d * (1.0 - eased), 0.0)),
        },
        "typing" | "typewriter" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
        "wipeinleft" | "wipeinright" | "wipeinup" | "wipeindown" | "wipeleft" | "wiperight"
        | "wipeup" | "wipedown" | "wipein" | "wipe" | "circlein" | "circle" => AnimatedTransformState {
            // Reveal is performed by the painter as an animated clip-path
            // (see the matching arms next to the typewriter clipping); the
            // transform channel stays settled.
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
        "dropin" | "drop" => {
            // Gravity fall with air-stretch, then a squash-and-settle land.
            // The settle branch starts slightly past the fall branch's end
            // pose so the impact frame reads as a squash, not a snap.
            let fall = (d * 6.0).max(320.0);
            if progress < 0.65 {
                let t = (progress / 0.65).clamp(0.0, 1.0);
                let eased = t * t;
                AnimatedTransformState {
                    opacity: (progress / 0.15).clamp(0.0, 1.0),
                    transform: Mat4::from_translation(Vec3::new(0.0, -fall * (1.0 - eased), 0.0))
                        * Mat4::from_scale(Vec3::new(1.0 - 0.06 * eased, 1.0 + 0.15 * eased, 1.0)),
                }
            } else {
                let t = ((progress - 0.65) / 0.35).clamp(0.0, 1.0);
                let eased = Easing::EaseOut.evaluate(t);
                AnimatedTransformState {
                    opacity: 1.0,
                    transform: Mat4::from_scale(Vec3::new(
                        0.90 + 0.10 * eased,
                        1.18 - 0.18 * eased,
                        1.0,
                    )),
                }
            }
        }
        "blur" | "blurin" => AnimatedTransformState {
            opacity: eased.clamp(0.0, 1.0),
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
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::IDENTITY,
        },
        "fadeoutdown" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, d * eased, 0.0)),
        },
        "fadeoutup" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, -d * eased, 0.0)),
        },
        "slideoutleft" | "slideleft" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(-d * eased, 0.0, 0.0)),
        },
        "slideoutright" | "slideright" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(d * eased, 0.0, 0.0)),
        },
        "slideoutup" | "slideup" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, -d * eased, 0.0)),
        },
        "slideoutdown" | "slidedown" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(0.0, d * eased, 0.0)),
        },
        "fadeoutleft" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(-d * eased, 0.0, 0.0)),
        },
        "fadeoutright" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_translation(Vec3::new(d * eased, 0.0, 0.0)),
        },
        "scaleoutx" | "flip" | "flipx" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_scale(Vec3::new(1.0 - eased, 1.0, 1.0)),
        },
        "scaleouty" | "flipy" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::from_scale(Vec3::new(1.0, 1.0 - eased, 1.0)),
        },
        "zoomout" | "zoom" | "scaleout" | "scale" => {
            let scale = 1.0 - 0.2 * eased;
            AnimatedTransformState {
                opacity: (1.0 - eased).clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "popout" | "pop" => {
            let scale = (1.0 - eased).max(0.0);
            AnimatedTransformState {
                opacity: (1.0 - eased).clamp(0.0, 1.0),
                transform: Mat4::from_scale(Vec3::new(scale, scale, 1.0)),
            }
        }
        "bounceout" => {
            let val = if let Some(e) = easing {
                Easing::parse(e).evaluate(1.0 - progress).max(0.0)
            } else {
                Easing::Spring { stiffness: 180.0, damping: 12.0, mass: 1.0, velocity: 0.0 }.evaluate(1.0 - progress).max(0.0)
            };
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
                opacity: (1.0 - eased).clamp(0.0, 1.0),
                transform: rot * sc,
            }
        }
        "typing" | "typewriter" => AnimatedTransformState {
            opacity: 1.0,
            transform: Mat4::IDENTITY,
        },
        "wipeoutleft" | "wipeoutright" | "wipeoutup" | "wipeoutdown" | "wipeout" | "circleout" => {
            // Exit reveal is performed by the painter as an animated
            // clip-path; the transform channel stays settled.
            AnimatedTransformState {
                opacity: 1.0,
                transform: Mat4::IDENTITY,
            }
        }
        "dropout" | "drop" => {
            // Anticipation squash, then a gravity fall with fade.
            let fall = (d * 6.0).max(320.0);
            if progress < 0.3 {
                let t = (progress / 0.3).clamp(0.0, 1.0);
                AnimatedTransformState {
                    opacity: 1.0,
                    transform: Mat4::from_scale(Vec3::new(1.0 + 0.10 * t, 1.0 - 0.10 * t, 1.0)),
                }
            } else {
                let t = ((progress - 0.3) / 0.7).clamp(0.0, 1.0);
                let eased = t * t;
                AnimatedTransformState {
                    opacity: (1.0 - eased).clamp(0.0, 1.0),
                    transform: Mat4::from_translation(Vec3::new(0.0, fall * eased, 0.0))
                        * Mat4::from_scale(Vec3::new(1.10 - 0.10 * eased, 0.90 + 0.10 * eased, 1.0)),
                }
            }
        }
        "blur" | "blurout" => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
            transform: Mat4::IDENTITY,
        },
        _ => AnimatedTransformState {
            opacity: (1.0 - eased).clamp(0.0, 1.0),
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

    #[test]
    fn test_popin_honors_explicit_spring_and_clamps_opacity() {
        let def = evaluate_preset_in("popIn", 0.5, None, None);
        let custom = evaluate_preset_in("popIn", 0.5, Some("spring(120, 14)"), None);
        let diff: f32 = def
            .transform
            .to_cols_array()
            .iter()
            .zip(custom.transform.to_cols_array())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(diff > 1e-4, "explicit spring should change the curve");
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let s = evaluate_preset_in("popIn", t, Some("spring(220, 10)"), None);
            assert!((0.0..=1.0).contains(&s.opacity), "opacity in range at {t}");
            assert!(s.transform.to_cols_array().iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn test_drop_presets_endpoints() {
        // dropIn: transparent above the frame at start, settled identity at end.
        let start = evaluate_preset_in("dropIn", 0.0, None, None);
        assert_eq!(start.opacity, 0.0);
        let mid = evaluate_preset_in("dropIn", 0.05, None, None);
        assert!(mid.opacity > 0.0 && mid.opacity < 1.0);
        let fallen = evaluate_preset_in("dropIn", 0.3, None, None);
        assert_eq!(fallen.opacity, 1.0);
        let end = evaluate_preset_in("dropIn", 1.0, None, None);
        assert_eq!(end.opacity, 1.0);
        let max_diff: f32 = end
            .transform
            .to_cols_array()
            .iter()
            .zip(Mat4::IDENTITY.to_cols_array())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(max_diff < 1e-4, "settle must be identity, diff {}", max_diff);
        // dropOut: opaque at start, gone at end.
        let o_start = evaluate_preset_out("dropOut", 0.0, None, None);
        assert_eq!(o_start.opacity, 1.0);
        let o_end = evaluate_preset_out("dropOut", 1.0, None, None);
        assert_eq!(o_end.opacity, 0.0);
    }

    #[test]
    fn test_wipe_presets_hold_opacity_and_settle() {
        // Wipe/circle presets reveal via painter clips: opacity stays 1 and
        // the transform stays settled through the whole entrance/exit.
        for name in [
            "wipeInLeft",
            "wipeInRight",
            "wipeInUp",
            "wipeInDown",
            "wipe",
            "wipeIn",
            "circleIn",
            "circle",
        ] {
            for p in [0.0, 0.5, 1.0] {
                let s = evaluate_preset_in(name, p, None, None);
                assert_eq!(s.opacity, 1.0, "{} @ {}", name, p);
                assert_eq!(s.transform, Mat4::IDENTITY, "{} @ {}", name, p);
            }
        }
        for name in [
            "wipeOutLeft",
            "wipeOutRight",
            "wipeOutUp",
            "wipeOutDown",
            "wipeOut",
            "circleOut",
        ] {
            for p in [0.0, 0.5, 1.0] {
                let s = evaluate_preset_out(name, p, None, None);
                assert_eq!(s.opacity, 1.0, "{} @ {}", name, p);
                assert_eq!(s.transform, Mat4::IDENTITY, "{} @ {}", name, p);
            }
        }
    }
}

