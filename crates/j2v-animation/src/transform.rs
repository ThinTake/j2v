use glam::{Mat4, Vec2, Vec3, Vec4};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecomposedTransform {
    pub translation: Vec2,
    pub scale: Vec2,
    pub rotation: f32, // Radians
    pub skew: Vec2,
}

impl Default for DecomposedTransform {
    fn default() -> Self {
        Self::identity()
    }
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

    /// Parses basic 2D CSS transform strings for backward compatibility.
    pub fn parse_css(s: &str) -> Self {
        let mut transform = Self::identity();
        let trimmed = s.trim();

        for part in trimmed.split(')') {
            let item = part.trim();
            if item.is_empty() {
                continue;
            }

            if let Some(open) = item.find('(') {
                let name = &item[..open].trim().to_lowercase();
                let arg = item[open + 1..].trim();

                match name.as_str() {
                    "translatex" => {
                        if let Ok(v) = parse_px_or_float(arg) {
                            transform.translation.x = v;
                        } else if let Some(pct) = arg.strip_suffix('%').and_then(|p| p.trim().parse::<f32>().ok()) {
                            transform.translation.x = pct;
                        }
                    }
                    "translatey" => {
                        if let Ok(v) = parse_px_or_float(arg) {
                            transform.translation.y = v;
                        } else if let Some(pct) = arg.strip_suffix('%').and_then(|p| p.trim().parse::<f32>().ok()) {
                            transform.translation.y = pct;
                        }
                    }
                    "translate" => {
                        let subparts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                        if let Some(x_str) = subparts.first() {
                            if let Ok(vx) = parse_px_or_float(x_str) {
                                transform.translation.x = vx;
                            }
                        }
                        if let Some(y_str) = subparts.get(1) {
                            if let Ok(vy) = parse_px_or_float(y_str) {
                                transform.translation.y = vy;
                            }
                        }
                    }
                    "scale" => {
                        let subparts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                        if let Some(s_str) = subparts.first() {
                            if let Ok(v) = s_str.parse::<f32>() {
                                transform.scale.x = v;
                                transform.scale.y = v;
                            }
                        }
                        if let Some(sy_str) = subparts.get(1) {
                            if let Ok(vy) = sy_str.parse::<f32>() {
                                transform.scale.y = vy;
                            }
                        }
                    }
                    "scalex" => {
                        if let Ok(v) = arg.parse::<f32>() {
                            transform.scale.x = v;
                        }
                    }
                    "scaley" => {
                        if let Ok(v) = arg.parse::<f32>() {
                            transform.scale.y = v;
                        }
                    }
                    "rotate" | "rotatez" => {
                        if let Some(rad) = parse_angle(arg) {
                            transform.rotation = rad;
                        }
                    }
                    _ => {}
                }
            }
        }

        transform
    }
}

/// Parses an angle token (`45deg`, `1.5rad`, `0.5turn`, `100grad`, or bare number).
/// Returns radians.
pub fn parse_angle(s: &str) -> Option<f32> {
    let s = s.trim().to_lowercase();
    if let Some(rest) = s.strip_suffix("deg") {
        rest.trim().parse::<f32>().ok().map(|d| d.to_radians())
    } else if let Some(rest) = s.strip_suffix("grad") {
        rest.trim()
            .parse::<f32>()
            .ok()
            .map(|g| g * (std::f32::consts::PI / 200.0))
    } else if let Some(rest) = s.strip_suffix("rad") {
        rest.trim().parse::<f32>().ok()
    } else if let Some(rest) = s.strip_suffix("turn") {
        rest.trim()
            .parse::<f32>()
            .ok()
            .map(|t| t * std::f32::consts::TAU)
    } else {
        s.parse::<f32>().ok().map(|d| d.to_radians())
    }
}

/// Parses a pixel or bare float token (`100px`, `100`, `-50px`).
pub fn parse_px_or_float(s: &str) -> Result<f32, std::num::ParseFloatError> {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix("px") {
        rest.trim().parse::<f32>()
    } else {
        s.parse::<f32>()
    }
}

/// Parses a CSS length token, resolving percentages against `reference`.
///
/// `translateX(-50%)` is a common centring idiom: the percentage is relative
/// to the element's own width (height for the vertical axis).
pub fn parse_length_percent(s: &str, reference: f32) -> Option<f32> {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix('%') {
        rest.trim()
            .parse::<f32>()
            .ok()
            .map(|p| p / 100.0 * reference)
    } else {
        parse_px_or_float(s).ok()
    }
}

/// Parses full 2D and 3D CSS transform strings into a combined `glam::Mat4`.
/// Supports:
/// - `translateX`, `translateY`, `translateZ`, `translate`, `translate3d`
/// - `scaleX`, `scaleY`, `scaleZ`, `scale`, `scale3d`
/// - `rotateX`, `rotateY`, `rotateZ`, `rotate`, `rotate3d`
/// - `skewX`, `skewY`, `skew`
/// - `perspective`
/// - `matrix`, `matrix3d`
///
/// Percentages in `translate*` are resolved against `width`/`height`, the
/// element's border-box size (CSS transform reference box). Use
/// [`parse_transform_mat4`] when no size is available; percentages then
/// resolve to zero.
pub fn parse_transform_mat4_sized(s: &str, width: f32, height: f32) -> Mat4 {
    let mut accumulated = Mat4::IDENTITY;
    let trimmed = s.trim();

    for part in trimmed.split(')') {
        let item = part.trim();
        if item.is_empty() {
            continue;
        }

        if let Some(open) = item.find('(') {
            let name = item[..open].trim().to_lowercase();
            let arg = item[open + 1..].trim();

            let m = match name.as_str() {
                "rotatex" => parse_angle(arg)
                    .map(Mat4::from_rotation_x)
                    .unwrap_or(Mat4::IDENTITY),
                "rotatey" => parse_angle(arg)
                    .map(Mat4::from_rotation_y)
                    .unwrap_or(Mat4::IDENTITY),
                "rotatez" | "rotate" => parse_angle(arg)
                    .map(Mat4::from_rotation_z)
                    .unwrap_or(Mat4::IDENTITY),
                "rotate3d" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    if parts.len() >= 4 {
                        let x = parts[0].parse::<f32>().unwrap_or(0.0);
                        let y = parts[1].parse::<f32>().unwrap_or(0.0);
                        let z = parts[2].parse::<f32>().unwrap_or(0.0);
                        let angle = parse_angle(parts[3]).unwrap_or(0.0);
                        let axis = Vec3::new(x, y, z).normalize_or_zero();
                        if axis.length_squared() > 0.0001 {
                            Mat4::from_axis_angle(axis, angle)
                        } else {
                            Mat4::IDENTITY
                        }
                    } else {
                        Mat4::IDENTITY
                    }
                }
                "translatex" => {
                    let x = parse_length_percent(arg, width).unwrap_or(0.0);
                    Mat4::from_translation(Vec3::new(x, 0.0, 0.0))
                }
                "translatey" => {
                    let y = parse_length_percent(arg, height).unwrap_or(0.0);
                    Mat4::from_translation(Vec3::new(0.0, y, 0.0))
                }
                "translatez" => {
                    let z = parse_px_or_float(arg).unwrap_or(0.0);
                    Mat4::from_translation(Vec3::new(0.0, 0.0, z))
                }
                "translate" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    let x = parts
                        .first()
                        .and_then(|p| parse_length_percent(p, width))
                        .unwrap_or(0.0);
                    let y = parts
                        .get(1)
                        .and_then(|p| parse_length_percent(p, height))
                        .unwrap_or(0.0);
                    Mat4::from_translation(Vec3::new(x, y, 0.0))
                }
                "translate3d" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    let x = parts
                        .first()
                        .and_then(|p| parse_length_percent(p, width))
                        .unwrap_or(0.0);
                    let y = parts
                        .get(1)
                        .and_then(|p| parse_length_percent(p, height))
                        .unwrap_or(0.0);
                    let z = parts
                        .get(2)
                        .and_then(|p| parse_px_or_float(p).ok())
                        .unwrap_or(0.0);
                    Mat4::from_translation(Vec3::new(x, y, z))
                }
                "scalex" => {
                    let s = arg.parse::<f32>().unwrap_or(1.0);
                    Mat4::from_scale(Vec3::new(s, 1.0, 1.0))
                }
                "scaley" => {
                    let s = arg.parse::<f32>().unwrap_or(1.0);
                    Mat4::from_scale(Vec3::new(1.0, s, 1.0))
                }
                "scalez" => {
                    let s = arg.parse::<f32>().unwrap_or(1.0);
                    Mat4::from_scale(Vec3::new(1.0, 1.0, s))
                }
                "scale" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    let sx = parts.first().and_then(|p| p.parse::<f32>().ok()).unwrap_or(1.0);
                    let sy = parts.get(1).and_then(|p| p.parse::<f32>().ok()).unwrap_or(sx);
                    Mat4::from_scale(Vec3::new(sx, sy, 1.0))
                }
                "scale3d" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    let sx = parts.first().and_then(|p| p.parse::<f32>().ok()).unwrap_or(1.0);
                    let sy = parts.get(1).and_then(|p| p.parse::<f32>().ok()).unwrap_or(1.0);
                    let sz = parts.get(2).and_then(|p| p.parse::<f32>().ok()).unwrap_or(1.0);
                    Mat4::from_scale(Vec3::new(sx, sy, sz))
                }
                "skewx" => {
                    let rad = parse_angle(arg).unwrap_or(0.0);
                    Mat4::from_cols(
                        Vec4::new(1.0, 0.0, 0.0, 0.0),
                        Vec4::new(rad.tan(), 1.0, 0.0, 0.0),
                        Vec4::Z,
                        Vec4::W,
                    )
                }
                "skewy" => {
                    let rad = parse_angle(arg).unwrap_or(0.0);
                    Mat4::from_cols(
                        Vec4::new(1.0, rad.tan(), 0.0, 0.0),
                        Vec4::new(0.0, 1.0, 0.0, 0.0),
                        Vec4::Z,
                        Vec4::W,
                    )
                }
                "skew" => {
                    let parts: Vec<&str> = arg.split(',').map(|p| p.trim()).collect();
                    let rx = parts.first().and_then(|p| parse_angle(p)).unwrap_or(0.0);
                    let ry = parts.get(1).and_then(|p| parse_angle(p)).unwrap_or(0.0);
                    let mx = Mat4::from_cols(
                        Vec4::new(1.0, 0.0, 0.0, 0.0),
                        Vec4::new(rx.tan(), 1.0, 0.0, 0.0),
                        Vec4::Z,
                        Vec4::W,
                    );
                    let my = Mat4::from_cols(
                        Vec4::new(1.0, ry.tan(), 0.0, 0.0),
                        Vec4::new(0.0, 1.0, 0.0, 0.0),
                        Vec4::Z,
                        Vec4::W,
                    );
                    mx * my
                }
                "perspective" => {
                    let d = parse_px_or_float(arg).unwrap_or(0.0);
                    if d > 0.001 {
                        Mat4::from_cols(
                            Vec4::new(1.0, 0.0, 0.0, 0.0),
                            Vec4::new(0.0, 1.0, 0.0, 0.0),
                            Vec4::new(0.0, 0.0, 1.0, -1.0 / d),
                            Vec4::new(0.0, 0.0, 0.0, 1.0),
                        )
                    } else {
                        Mat4::IDENTITY
                    }
                }
                "matrix" => {
                    let parts: Vec<f32> = arg
                        .split(',')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .collect();
                    if parts.len() >= 6 {
                        Mat4::from_cols(
                            Vec4::new(parts[0], parts[1], 0.0, 0.0),
                            Vec4::new(parts[2], parts[3], 0.0, 0.0),
                            Vec4::Z,
                            Vec4::new(parts[4], parts[5], 0.0, 1.0),
                        )
                    } else {
                        Mat4::IDENTITY
                    }
                }
                "matrix3d" => {
                    let parts: Vec<f32> = arg
                        .split(',')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .collect();
                    if parts.len() >= 16 {
                        let mut arr = [0.0f32; 16];
                        arr.copy_from_slice(&parts[..16]);
                        Mat4::from_cols_array(&arr)
                    } else {
                        Mat4::IDENTITY
                    }
                }
                _ => Mat4::IDENTITY,
            };

            accumulated = accumulated * m;
        }
    }

    accumulated
}

/// Parses a CSS transform without a reference box; percentage translations
/// resolve to zero. Prefer [`parse_transform_mat4_sized`] when the element
/// size is known.
pub fn parse_transform_mat4(s: &str) -> Mat4 {
    parse_transform_mat4_sized(s, 0.0, 0.0)
}

/// Parses a CSS transform origin coordinate component (horizontal or vertical).
fn parse_origin_coord(token: &str, size: f32, is_vertical: bool) -> Option<f32> {
    let t = token.trim().to_lowercase();
    match t.as_str() {
        "left" if !is_vertical => Some(0.0),
        "right" if !is_vertical => Some(size),
        "top" if is_vertical => Some(0.0),
        "bottom" if is_vertical => Some(size),
        "center" => Some(size * 0.5),
        _ => {
            if let Some(rest) = t.strip_suffix('%') {
                rest.trim().parse::<f32>().ok().map(|p| size * (p / 100.0))
            } else if let Some(rest) = t.strip_suffix("px") {
                rest.trim().parse::<f32>().ok()
            } else {
                t.parse::<f32>().ok()
            }
        }
    }
}

/// Parses CSS `transform-origin` and `perspective-origin` strings into pixel (x, y) coordinates.
///
/// Supports keywords (`"top left"`, `"center bottom"`), percentages (`"50% 100%"`),
/// pixels (`"120px 40px"`), and single-value shorthand (`"top"`, `"center"`, `"20%"`).
/// Default is center `(width * 0.5, height * 0.5)`.
pub fn parse_transform_origin(s: &str, width: f32, height: f32) -> (f32, f32) {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.is_empty() {
        return (width * 0.5, height * 0.5);
    }

    if tokens.len() == 1 {
        let t = tokens[0].to_lowercase();
        match t.as_str() {
            "top" => (width * 0.5, 0.0),
            "bottom" => (width * 0.5, height),
            "left" => (0.0, height * 0.5),
            "right" => (width, height * 0.5),
            "center" => (width * 0.5, height * 0.5),
            _ => {
                let x = parse_origin_coord(tokens[0], width, false).unwrap_or(width * 0.5);
                (x, height * 0.5)
            }
        }
    } else {
        let t0 = tokens[0].to_lowercase();
        let t1 = tokens[1].to_lowercase();

        // If first token is a vertical keyword (top/bottom), flip order
        if t0 == "top" || t0 == "bottom" {
            let y = parse_origin_coord(&t0, height, true).unwrap_or(height * 0.5);
            let x = parse_origin_coord(&t1, width, false).unwrap_or(width * 0.5);
            (x, y)
        } else {
            let x = parse_origin_coord(&t0, width, false).unwrap_or(width * 0.5);
            let y = parse_origin_coord(&t1, height, true).unwrap_or(height * 0.5);
            (x, y)
        }
    }
}

/// Wraps a transform matrix around a pivot point `(ox, oy)`.
///
/// Formula: `T(ox, oy, 0) * M * T(-ox, -oy, 0)`.
pub fn apply_transform_origin(m: Mat4, origin_x: f32, origin_y: f32) -> Mat4 {
    let forward = Mat4::from_translation(Vec3::new(origin_x, origin_y, 0.0));
    let back = Mat4::from_translation(Vec3::new(-origin_x, -origin_y, 0.0));
    forward * m * back
}

/// Constructs a 4x4 perspective projection matrix with viewing distance and origin pivot.
pub fn create_perspective_matrix(distance: f32, origin_x: f32, origin_y: f32) -> Mat4 {
    if distance <= 0.001 {
        return Mat4::IDENTITY;
    }
    let p_mat = Mat4::from_cols(
        Vec4::new(1.0, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 1.0, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0, -1.0 / distance),
        Vec4::new(0.0, 0.0, 0.0, 1.0),
    );
    apply_transform_origin(p_mat, origin_x, origin_y)
}

/// Checks whether an element's transformed normal faces away from the viewer (backface).
///
/// In CSS 3D transforms, an element is back-facing if the 2D projected determinant
/// of its local X and Y basis vectors is negative.
pub fn is_backface(m: &Mat4) -> bool {
    let cols = m.to_cols_array();
    let m00 = cols[0];
    let m10 = cols[1];
    let m01 = cols[4];
    let m11 = cols[5];
    let det = m00 * m11 - m01 * m10;
    det < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_angle_units() {
        assert!((parse_angle("180deg").unwrap() - std::f32::consts::PI).abs() < 1e-4);
        assert!((parse_angle("1.5rad").unwrap() - 1.5).abs() < 1e-4);
        assert!((parse_angle("0.5turn").unwrap() - std::f32::consts::PI).abs() < 1e-4);
        assert!((parse_angle("200grad").unwrap() - std::f32::consts::PI).abs() < 1e-4);
        assert!((parse_angle("90").unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }

    #[test]
    fn test_parse_3d_rotations() {
        let m_rx = parse_transform_mat4("rotateX(180deg)");
        assert!(is_backface(&m_rx));

        let m_ry = parse_transform_mat4("rotateY(180deg)");
        assert!(is_backface(&m_ry));

        let m_rz = parse_transform_mat4("rotateZ(180deg)");
        // 2D in-plane 180 spin is NOT a backface flip!
        assert!(!is_backface(&m_rz));

        let m_front = parse_transform_mat4("rotateY(45deg)");
        assert!(!is_backface(&m_front));

        let m_back = parse_transform_mat4("rotateY(120deg)");
        assert!(is_backface(&m_back));
    }

    #[test]
    fn test_parse_transform_origin() {
        let (ox, oy) = parse_transform_origin("top left", 200.0, 100.0);
        assert_eq!((ox, oy), (0.0, 0.0));

        let (ox, oy) = parse_transform_origin("center bottom", 200.0, 100.0);
        assert_eq!((ox, oy), (100.0, 100.0));

        let (ox, oy) = parse_transform_origin("50% 100%", 200.0, 100.0);
        assert_eq!((ox, oy), (100.0, 100.0));

        let (ox, oy) = parse_transform_origin("120px 40px", 200.0, 100.0);
        assert_eq!((ox, oy), (120.0, 40.0));

        let (ox, oy) = parse_transform_origin("top", 200.0, 100.0);
        assert_eq!((ox, oy), (100.0, 0.0));
    }

    #[test]
    fn test_apply_transform_origin() {
        // Rotating 90deg around (100, 100) should keep (100, 100) fixed
        let rot = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let m = apply_transform_origin(rot, 100.0, 100.0);
        let p = m.transform_point3(Vec3::new(100.0, 100.0, 0.0));
        assert!((p.x - 100.0).abs() < 1e-4);
        assert!((p.y - 100.0).abs() < 1e-4);
    }
}
