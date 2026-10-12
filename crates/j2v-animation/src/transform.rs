use glam::{Mat4, Vec2, Vec3};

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

    /// Parses basic CSS transform strings (e.g. "translateX(20px) scale(1.2) rotate(45deg)")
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
                        }
                    }
                    "translatey" => {
                        if let Ok(v) = parse_px_or_float(arg) {
                            transform.translation.y = v;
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
                    "rotate" => {
                        if arg.ends_with("deg") {
                            if let Ok(deg) = arg[..arg.len() - 3].trim().parse::<f32>() {
                                transform.rotation = deg.to_radians();
                            }
                        } else if arg.ends_with("rad") {
                            if let Ok(rad) = arg[..arg.len() - 3].trim().parse::<f32>() {
                                transform.rotation = rad;
                            }
                        } else if let Ok(val) = arg.parse::<f32>() {
                            transform.rotation = val.to_radians();
                        }
                    }
                    _ => {}
                }
            }
        }

        transform
    }
}

fn parse_px_or_float(s: &str) -> Result<f32, std::num::ParseFloatError> {
    let s = s.trim();
    if s.ends_with("px") {
        s[..s.len() - 2].trim().parse::<f32>()
    } else {
        s.parse::<f32>()
    }
}
