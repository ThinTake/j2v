pub mod color;
pub mod css_animation;
pub mod easing;
pub mod interpolate;
pub mod motion_lerp;
pub mod presets;
pub mod transform;
pub mod transition;
pub mod typing;

pub use color::{
    lerp_color, lerp_color_hsl, lerp_color_oklab, lerp_color_oklch, ColorLerpOpts, ColorSpace,
    HueInterp,
};
pub use css_animation::{
    calculate_animation_progress, evaluate_css_animation, evaluate_css_transform_opacity,
    evaluate_css_transform_opacity_with_base, parse_animation_shorthand_list,
    parse_animation_specs, parse_single_animation_shorthand, style_has_animatable_paint_props,
    AnimationComposition, AnimationDirection, AnimationFillMode, AnimationIteration,
    AnimationPlayState, ParsedAnimationSpec,
};
pub use easing::Easing;
pub use interpolate::{
    evaluate_property_animations, lerp_box_shadow, lerp_box_shadow_with_opts, lerp_css_string,
    lerp_css_string_with_opts, lerp_property, lerp_property_with_opts, parse_time_secs,
    resolve_property_animation_exprs,
};
pub use presets::{evaluate_preset_in, evaluate_preset_out, AnimatedTransformState};
pub use transform::{
    apply_transform_origin, create_perspective_matrix, is_backface, parse_angle,
    parse_length_percent, parse_px_or_float, parse_transform_mat4, parse_transform_mat4_sized,
    parse_transform_origin, DecomposedTransform,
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

    #[test]
    fn test_percentage_translate_uses_element_size() {
        let cols = parse_transform_mat4_sized("translateX(-50%)", 940.0, 120.0).to_cols_array();
        assert_eq!(cols[12], -470.0);
        assert_eq!(cols[13], 0.0);

        let cols = parse_transform_mat4_sized("translate(-50%, -25%)", 200.0, 80.0).to_cols_array();
        assert_eq!(cols[12], -100.0);
        assert_eq!(cols[13], -20.0);

        // Mixing percentages with px still works.
        let cols = parse_transform_mat4_sized("translate(10px, 50%)", 200.0, 80.0).to_cols_array();
        assert_eq!(cols[12], 10.0);
        assert_eq!(cols[13], 40.0);

        // Without a reference box the old behaviour is preserved.
        assert_eq!(parse_transform_mat4("translateX(-50%)").to_cols_array()[12], 0.0);
    }
}
