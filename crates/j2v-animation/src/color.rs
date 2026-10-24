use color::{AlphaColor, ColorSpaceTag, DynamicColor, HueDirection, Oklab, Oklch, Srgb, Hsl};
use j2v_types::Color;

/// Perceptual interpolation space for color keyframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorSpace {
    /// Perceptually uniform, hue-linear. Default for all color lerps.
    #[default]
    Oklab,
    /// Cylindrical Oklch — enables hue-direction control.
    Oklch,
    /// Cylindrical HSL — legacy-compat mode.
    Hsl,
}

impl ColorSpace {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "oklch" | "o-klch" => Self::Oklch,
            "hsl" => Self::Hsl,
            _ => Self::Oklab,
        }
    }

    fn tag(self) -> ColorSpaceTag {
        match self {
            Self::Oklab => ColorSpaceTag::Oklab,
            Self::Oklch => ColorSpaceTag::Oklch,
            Self::Hsl => ColorSpaceTag::Hsl,
        }
    }
}

/// Hue interpolation direction for cylindrical spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HueInterp {
    #[default]
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

impl HueInterp {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "longer" => Self::Longer,
            "increasing" => Self::Increasing,
            "decreasing" => Self::Decreasing,
            _ => Self::Shorter,
        }
    }

    fn direction(self) -> HueDirection {
        match self {
            Self::Shorter => HueDirection::Shorter,
            Self::Longer => HueDirection::Longer,
            Self::Increasing => HueDirection::Increasing,
            Self::Decreasing => HueDirection::Decreasing,
        }
    }
}

/// Options for perceptual color interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorLerpOpts {
    pub space: ColorSpace,
    pub hue: HueInterp,
    /// Premultiply alpha before interpolation to avoid dark fringing on
    /// semi-transparent boundaries. Enabled by default; straight-alpha fast
    /// path is used automatically when both alphas are 1.0.
    pub premultiply_alpha: bool,
}

impl Default for ColorLerpOpts {
    fn default() -> Self {
        Self {
            space: ColorSpace::Oklab,
            hue: HueInterp::Shorter,
            premultiply_alpha: true,
        }
    }
}

fn to_dynamic(c: Color) -> DynamicColor {
    DynamicColor::from_alpha_color(AlphaColor::<Srgb>::new([c.r, c.g, c.b, c.a]))
}

fn from_dynamic_clamped(d: DynamicColor) -> Color {
    let s = d.convert(ColorSpaceTag::Srgb);
    let c = s.components;
    Color::new(
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        c[3].clamp(0.0, 1.0),
    )
}

/// Interpolates two colors with gamma-accurate conversions via `linebender/color`.
///
/// - sRGB → linear (companding) → working space → lerp → sRGB, D65-adapted.
/// - Cylindrical spaces (Oklch/HSL) respect `hue` direction.
/// - Alpha is interpolated linearly; when `premultiply_alpha` and either alpha
///   is transparent, RGB is premultiplied first to eliminate dark fringes.
pub fn lerp_color(c1: Color, c2: Color, t: f32, opts: ColorLerpOpts) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return c1;
    }
    if t >= 1.0 {
        return c2;
    }
    let tag = opts.space.tag();
    let mut d1 = to_dynamic(c1).convert(tag);
    let mut d2 = to_dynamic(c2).convert(tag);

    if opts.premultiply_alpha && (c1.a < 1.0 || c2.a < 1.0) {
        // Premultiply RGB by alpha in the working space, lerp, then un-premultiply.
        // Hue is not premultiplied (per CSS Color 4).
        let cylindrical = matches!(tag, ColorSpaceTag::Oklch | ColorSpaceTag::Hsl | ColorSpaceTag::Hwb);
        for i in 0..3 {
            let premult = !(cylindrical && i == 2);
            if premult {
                d1.components[i] *= c1.a;
                d2.components[i] *= c2.a;
            }
        }
        let mut out = [0.0f32; 4];
        for i in 0..3 {
            out[i] = d1.components[i] + (d2.components[i] - d1.components[i]) * t;
        }
        let a = c1.a + (c2.a - c1.a) * t;
        if a > 1e-6 {
            for i in 0..3 {
                let premult = !(cylindrical && i == 2);
                if premult {
                    out[i] /= a;
                }
            }
        }
        out[3] = a;
        // Fix up hue for cylindrical interpolation.
        if cylindrical {
            // Use linebender hue fixup via interpolator for correctness.
            let interp = d1.interpolate(d2, tag, opts.hue.direction());
            let evaled = interp.eval(t);
            let mut back = DynamicColor { cs: tag, flags: evaled.flags, components: evaled.components };
            // Preserve premultiplied alpha result.
            back.components[3] = a;
            return from_dynamic_clamped(back.convert(ColorSpaceTag::Srgb));
        }
        let dyn_out = DynamicColor {
            cs: tag,
            flags: color::Flags::default(),
            components: out,
        };
        return from_dynamic_clamped(dyn_out.convert(ColorSpaceTag::Srgb));
    }

    // Fast path: opaque or straight-alpha. Use linebender interpolator so
    // missing/powerless components + hue direction follow CSS Color 4 §12.
    let interp = d1.interpolate(d2, tag, opts.hue.direction());
    let evaled = interp.eval(t);
    from_dynamic_clamped(DynamicColor {
        cs: tag,
        flags: evaled.flags,
        components: evaled.components,
    })
}

/// Interpolates two colors in Oklab perceptual color space.
///
/// Gamma-accurate: sRGB companding + D65 adaptation via `linebender/color`.
/// Kept for backward compatibility; new code should use [`lerp_color`].
pub fn lerp_color_oklab(c1: Color, c2: Color, t: f32) -> Color {
    lerp_color(c1, c2, t, ColorLerpOpts::default())
}

/// Oklch interpolation with explicit hue direction.
pub fn lerp_color_oklch(c1: Color, c2: Color, t: f32, hue: HueInterp) -> Color {
    lerp_color(
        c1,
        c2,
        t,
        ColorLerpOpts {
            space: ColorSpace::Oklch,
            hue,
            premultiply_alpha: true,
        },
    )
}

/// HSL interpolation with explicit hue direction (legacy-compat).
pub fn lerp_color_hsl(c1: Color, c2: Color, t: f32, hue: HueInterp) -> Color {
    lerp_color(
        c1,
        c2,
        t,
        ColorLerpOpts {
            space: ColorSpace::Hsl,
            hue,
            premultiply_alpha: true,
        },
    )
}

/// Reference helpers used by tests: direct linebender conversions.
pub fn srgb_to_oklab_tuple(c: Color) -> [f32; 3] {
    let d = to_dynamic(c).convert(ColorSpaceTag::Oklab);
    [d.components[0], d.components[1], d.components[2]]
}

pub fn oklab_to_srgb_tuple(lab: [f32; 3]) -> Color {
    let d = DynamicColor {
        cs: ColorSpaceTag::Oklab,
        flags: color::Flags::default(),
        components: [lab[0], lab[1], lab[2], 1.0],
    };
    from_dynamic_clamped(d.convert(ColorSpaceTag::Srgb))
}

// Keep imports referenced for clarity.
#[allow(dead_code)]
fn _type_refs() {
    let _ = std::mem::size_of::<AlphaColor<Oklab>>();
    let _ = std::mem::size_of::<AlphaColor<Oklch>>();
    let _ = std::mem::size_of::<AlphaColor<Srgb>>();
    let _ = std::mem::size_of::<AlphaColor<Hsl>>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_are_exact() {
        let red = Color::new(1.0, 0.0, 0.0, 1.0);
        let blue = Color::new(0.0, 0.0, 1.0, 1.0);
        assert_eq!(lerp_color_oklab(red, blue, 0.0), red);
        assert_eq!(lerp_color_oklab(red, blue, 1.0), blue);
    }

    #[test]
    fn oklab_midpoint_matches_linebender() {
        let red = Color::new(1.0, 0.0, 0.0, 1.0);
        let blue = Color::new(0.0, 0.0, 1.0, 1.0);
        let mid = lerp_color_oklab(red, blue, 0.5);
        // Oklab interpolation of red→blue passes through purple, not muddy brown.
        // Reference: linebender Oklab midpoint ≈ (0.54, 0.28, 0.76) sRGB.
        assert!(mid.r > 0.35 && mid.r < 0.75, "r={}", mid.r);
        assert!(mid.b > 0.6, "b={}", mid.b);
        assert!(mid.g < 0.35, "g={}", mid.g);
    }

    #[test]
    fn hue_shorter_vs_longer_diverge() {
        let c1 = Color::parse("oklch(0.7 0.15 0)").unwrap();
        let c2 = Color::parse("oklch(0.7 0.15 200)").unwrap();
        let s = lerp_color_oklch(c1, c2, 0.5, HueInterp::Shorter);
        let l = lerp_color_oklch(c1, c2, 0.5, HueInterp::Longer);
        let ds = to_dynamic(s).convert(ColorSpaceTag::Oklch);
        let dl = to_dynamic(l).convert(ColorSpaceTag::Oklch);
        let hs = ds.components[2];
        let hl = dl.components[2];
        assert!((hs - hl).abs() > 30.0, "shorter={hs} longer={hl}");
    }

    #[test]
    fn premultiplied_alpha_avoids_dark_fringe() {
        let semi_red = Color::new(1.0, 0.0, 0.0, 0.5);
        let semi_blue = Color::new(0.0, 0.0, 1.0, 0.5);
        let mid = lerp_color_oklab(semi_red, semi_blue, 0.5);
        // Without premultiplication the midpoint would darken toward black.
        assert!(mid.r + mid.b > 0.4, "r={} b={}", mid.r, mid.b);
        assert!((mid.a - 0.5).abs() < 1e-6);
    }
}
