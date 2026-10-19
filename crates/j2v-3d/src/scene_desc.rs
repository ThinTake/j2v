//! 3D Scene Descriptor deserialization and animation evaluation.

use glamx::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SceneDescriptor {
    #[serde(default)]
    pub background: Option<ColorParam>,

    #[serde(default)]
    pub camera: Option<CameraDescriptor>,

    #[serde(alias = "light", default)]
    pub lights: LightsParam,

    // Single model or primitive convenience attributes on root
    #[serde(default, alias = "gltf", alias = "model")]
    pub src: Option<String>,

    #[serde(default)]
    pub animation: Option<serde_json::Value>,

    #[serde(default = "default_playback_rate")]
    pub playback_rate: f32,

    #[serde(default)]
    pub primitive: Option<String>,

    #[serde(default)]
    pub size: Option<Vec3Param>,

    #[serde(default)]
    pub radius: Option<f32>,

    #[serde(default)]
    pub height: Option<f32>,

    #[serde(default)]
    pub color: Option<ColorParam>,

    #[serde(default)]
    pub position: Option<Vec3Param>,

    #[serde(default)]
    pub rotation: Option<Vec3Param>,

    #[serde(default)]
    pub scale: Option<ScaleParam>,

    #[serde(default)]
    pub wireframe: Option<bool>,

    // Multi-object scene support
    #[serde(default)]
    pub objects: Vec<ObjectDescriptor>,
}

fn default_playback_rate() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LightsParam {
    Preset(String),
    Single(LightDescriptor),
    List(Vec<LightDescriptor>),
}

impl Default for LightsParam {
    fn default() -> Self {
        LightsParam::List(Vec::new())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraDescriptor {
    #[serde(alias = "eye", default = "default_camera_pos")]
    pub position: [f32; 3],

    #[serde(alias = "at", alias = "target", default)]
    pub look_at: Option<[f32; 3]>,

    #[serde(default = "default_camera_fov")]
    pub fov: f32,

    #[serde(default = "default_camera_up")]
    pub up: [f32; 3],

    #[serde(default = "default_camera_near")]
    pub near: f32,

    #[serde(default = "default_camera_far")]
    pub far: f32,
}

impl Default for CameraDescriptor {
    fn default() -> Self {
        Self {
            position: default_camera_pos(),
            look_at: Some([0.0, 0.0, 0.0]),
            fov: default_camera_fov(),
            up: default_camera_up(),
            near: default_camera_near(),
            far: default_camera_far(),
        }
    }
}

fn default_camera_pos() -> [f32; 3] {
    [0.0, 1.5, 4.0]
}

fn default_camera_fov() -> f32 {
    45.0
}

fn default_camera_up() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

fn default_camera_near() -> f32 {
    0.1
}

fn default_camera_far() -> f32 {
    1000.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LightDescriptor {
    #[serde(rename = "type", default = "default_light_type")]
    pub light_type: String, // "ambient", "directional", "point"

    #[serde(default)]
    pub color: Option<ColorParam>,

    #[serde(default = "default_intensity")]
    pub intensity: f32,

    #[serde(default)]
    pub position: Option<[f32; 3]>,

    #[serde(default)]
    pub direction: Option<[f32; 3]>,
}

fn default_light_type() -> String {
    "point".to_string()
}

fn default_intensity() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDescriptor {
    #[serde(alias = "name", default)]
    pub id: Option<String>,

    #[serde(rename = "type", default)]
    pub obj_type: Option<String>, // "cube", "sphere", "cylinder", "cone", "mesh"

    #[serde(default)]
    pub primitive: Option<String>,

    #[serde(default)]
    pub src: Option<String>,

    #[serde(default)]
    pub size: Option<Vec3Param>,

    #[serde(default)]
    pub radius: Option<f32>,

    #[serde(default)]
    pub height: Option<f32>,

    #[serde(default)]
    pub color: Option<ColorParam>,

    #[serde(default)]
    pub position: Option<Vec3Param>,

    #[serde(default)]
    pub rotation: Option<Vec3Param>,

    #[serde(default)]
    pub scale: Option<ScaleParam>,

    #[serde(default)]
    pub wireframe: Option<bool>,

    #[serde(default)]
    pub vertices: Option<Vec<[f32; 3]>>,

    #[serde(default)]
    pub indices: Option<Vec<[u32; 3]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ScaleParam {
    Uniform(f32),
    NonUniform(Vec3Param),
}

impl ScaleParam {
    pub fn evaluate(&self, t: f64) -> Vec3 {
        match self {
            ScaleParam::Uniform(s) => Vec3::splat(*s),
            ScaleParam::NonUniform(v) => v.evaluate(t),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorParam {
    Named(String),
    Rgb([f32; 3]),
    Rgba([f32; 4]),
    RgbVec(Vec<f32>),
}

impl ColorParam {
    pub fn to_color(&self) -> kiss3d::color::Color {
        match self {
            ColorParam::Named(s) => parse_color(s),
            ColorParam::Rgb([r, g, b]) => {
                let (r, g, b) = normalize_rgb(*r, *g, *b);
                kiss3d::color::Color::new(r, g, b, 1.0)
            }
            ColorParam::Rgba([r, g, b, a]) => {
                let (r, g, b) = normalize_rgb(*r, *g, *b);
                let a = if *a > 1.0 { *a / 255.0 } else { *a };
                kiss3d::color::Color::new(r, g, b, a)
            }
            ColorParam::RgbVec(v) => {
                if v.len() >= 4 {
                    let (r, g, b) = normalize_rgb(v[0], v[1], v[2]);
                    let a = if v[3] > 1.0 { v[3] / 255.0 } else { v[3] };
                    kiss3d::color::Color::new(r, g, b, a)
                } else if v.len() >= 3 {
                    let (r, g, b) = normalize_rgb(v[0], v[1], v[2]);
                    kiss3d::color::Color::new(r, g, b, 1.0)
                } else {
                    kiss3d::color::WHITE
                }
            }
        }
    }
}

fn normalize_rgb(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    if r > 1.0 || g > 1.0 || b > 1.0 {
        (r / 255.0, g / 255.0, b / 255.0)
    } else {
        (r, g, b)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Vec3Param {
    Numbers([f32; 3]),
    Strings([String; 3]),
    Mixed([serde_json::Value; 3]),
    Dynamic(Vec<serde_json::Value>),
}

impl Vec3Param {
    pub fn evaluate(&self, t: f64) -> Vec3 {
        match self {
            Vec3Param::Numbers(arr) => Vec3::new(arr[0], arr[1], arr[2]),
            Vec3Param::Strings(arr) => Vec3::new(
                eval_expr(&arr[0], t) as f32,
                eval_expr(&arr[1], t) as f32,
                eval_expr(&arr[2], t) as f32,
            ),
            Vec3Param::Mixed(arr) => Vec3::new(
                eval_val(&arr[0], t) as f32,
                eval_val(&arr[1], t) as f32,
                eval_val(&arr[2], t) as f32,
            ),
            Vec3Param::Dynamic(v) => {
                let x = v.get(0).map(|val| eval_val(val, t) as f32).unwrap_or(0.0);
                let y = v.get(1).map(|val| eval_val(val, t) as f32).unwrap_or(0.0);
                let z = v.get(2).map(|val| eval_val(val, t) as f32).unwrap_or(0.0);
                Vec3::new(x, y, z)
            }
        }
    }
}

fn eval_val(val: &serde_json::Value, t: f64) -> f64 {
    match val {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => eval_expr(s, t),
        _ => 0.0,
    }
}

/// Evaluates a simple mathematical expression containing `time`, `t`, `pi`, `sin`, `cos`, arithmetic operators.
pub fn eval_expr(expr: &str, t: f64) -> f64 {
    let clean = expr.trim().trim_end_matches("deg").trim();
    if clean.is_empty() {
        return 0.0;
    }
    if let Ok(val) = clean.parse::<f64>() {
        return val;
    }

    // Replace keywords
    let replaced = clean
        .replace("time", &format!("{}", t))
        .replace("pi", &format!("{}", std::f64::consts::PI));

    eval_simple_math(&replaced)
}

fn eval_simple_math(expr: &str) -> f64 {
    let s = expr.trim();
    if s.is_empty() {
        return 0.0;
    }

    // Handle parentheses
    if let Some(open_idx) = s.find('(') {
        if let Some(close_idx) = s.rfind(')') {
            let func_name = s[..open_idx].trim();
            let inner_val = eval_simple_math(&s[open_idx + 1..close_idx]);
            let res = match func_name {
                "sin" => inner_val.sin(),
                "cos" => inner_val.cos(),
                "tan" => inner_val.tan(),
                "abs" => inner_val.abs(),
                _ => inner_val,
            };

            // Check if there is trailing math outside parentheses
            let prefix = &s[..open_idx];
            let suffix = &s[close_idx + 1..];
            if !suffix.trim().is_empty() {
                let reconstructed = format!("{}{}{}", res, suffix, "");
                return eval_simple_math(&reconstructed);
            }
            if !prefix.trim().is_empty() && func_name.is_empty() {
                let reconstructed = format!("{}{}{}", prefix, res, "");
                return eval_simple_math(&reconstructed);
            }

            return res;
        }
    }

    // Multiplication / Division
    if let Some(pos) = s.rfind('*') {
        let left = eval_simple_math(&s[..pos]);
        let right = eval_simple_math(&s[pos + 1..]);
        return left * right;
    }
    if let Some(pos) = s.rfind('/') {
        let left = eval_simple_math(&s[..pos]);
        let right = eval_simple_math(&s[pos + 1..]);
        if right.abs() > 1e-9 {
            return left / right;
        }
        return 0.0;
    }

    // Addition / Subtraction (find + or - not at beginning)
    for (i, c) in s.char_indices().rev() {
        if i > 0 && c == '+' {
            return eval_simple_math(&s[..i]) + eval_simple_math(&s[i + 1..]);
        }
        if i > 0 && c == '-' && !s[..i].ends_with('*') && !s[..i].ends_with('/') {
            return eval_simple_math(&s[..i]) - eval_simple_math(&s[i + 1..]);
        }
    }

    s.parse::<f64>().unwrap_or(0.0)
}

/// Parses hex color into kiss3d Rgba<f32>.
pub fn parse_color(color_str: &str) -> kiss3d::color::Color {
    let s = color_str.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return kiss3d::color::TRANSPARENT;
    }

    if let Some(hex) = s.strip_prefix('#') {
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).unwrap_or(255) as f32 / 255.0;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).unwrap_or(255) as f32 / 255.0;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).unwrap_or(255) as f32 / 255.0;
                return kiss3d::color::Color::new(r, g, b, 1.0);
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(255) as f32 / 255.0;
                let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(255) as f32 / 255.0;
                let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(255) as f32 / 255.0;
                return kiss3d::color::Color::new(r, g, b, 1.0);
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(255) as f32 / 255.0;
                let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(255) as f32 / 255.0;
                let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(255) as f32 / 255.0;
                let a = u8::from_str_radix(&hex[6..8], 16).unwrap_or(255) as f32 / 255.0;
                return kiss3d::color::Color::new(r, g, b, a);
            }
            _ => {}
        }
    }

    // Default white
    kiss3d::color::WHITE
}
