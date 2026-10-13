pub mod color;
pub mod easing;
pub mod interpolate;
pub mod presets;
pub mod transform;
pub mod transition;
pub mod typing;

pub use color::lerp_color_oklab;
pub use easing::Easing;
pub use interpolate::{evaluate_property_animations, lerp_css_string, parse_time_secs};
pub use presets::{evaluate_preset_in, evaluate_preset_out, AnimatedTransformState};
pub use transform::{
    apply_transform_origin, create_perspective_matrix, is_backface, parse_angle,
    parse_px_or_float, parse_transform_mat4, parse_transform_origin, DecomposedTransform,
};
pub use typing::{
    caret_visible_at, hash01, typed_char_count, typing_duration, DEFAULT_HUMANIZE,
    DEFAULT_TYPING_SEED,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cubic_bezier_easing() {
        let ease = Easing::Ease;
        assert_eq!(ease.evaluate(0.0), 0.0);
        assert_eq!(ease.evaluate(1.0), 1.0);
        let mid = ease.evaluate(0.5);
        assert!(mid > 0.5 && mid < 1.0);
    }

    #[test]
    fn test_fade_in_preset() {
        let state_start = evaluate_preset_in("fadeIn", 0.0, None, None);
        assert_eq!(state_start.opacity, 0.0);

        let state_end = evaluate_preset_in("fadeIn", 1.0, None, None);
        assert_eq!(state_end.opacity, 1.0);
    }

    #[test]
    fn test_transform_css_parsing() {
        let t = DecomposedTransform::parse_css("translateX(100px) translateY(50px) scale(2)");
        assert_eq!(t.translation.x, 100.0);
        assert_eq!(t.translation.y, 50.0);
        assert_eq!(t.scale.x, 2.0);
        assert_eq!(t.scale.y, 2.0);
    }
}
