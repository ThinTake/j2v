use std::collections::HashMap;
use glam::{Mat4, Vec3};
use serde_json::Value;
use skia_safe::{
    BlendMode, Canvas, Color4f, Paint, PaintStyle, Point, Rect, TileMode,
};

/// Camera attributes parsed from the node's evaluated attributes.
#[derive(Debug, Clone)]
pub struct CameraAttrs {
    // 2D Viewport Kinematics
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub rotate: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub clip: bool,

    // 3D Spatial Rig & Depth
    pub pitch: f32,
    pub yaw: f32,
    pub dolly: f32,
    pub fov: f32,

    // Target Tracking
    pub track_id: Option<String>,
    pub track_offset_x: f32,
    pub track_offset_y: f32,

    // Procedural Camera Shake
    pub shake_amplitude: f32,
    pub shake_frequency: f32,
    pub shake_decay: f32,
    pub shake_octaves: u32,
    pub shake_seed: u64,

    // Lens Optical FX
    pub vignette: f32,               // 0.0 to 1.0 intensity
    pub blur: f32,                   // px defocus blur
    pub flash: f32,                  // 0.0 to 1.0 white flashover
    pub cinematic_bars: Option<f32>, // Aspect ratio (e.g. 2.39 for CinemaScope)
    pub viewfinder: bool,
}

impl Default for CameraAttrs {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            rotate: 0.0,
            origin_x: 0.5,
            origin_y: 0.5,
            clip: true,
            pitch: 0.0,
            yaw: 0.0,
            dolly: 0.0,
            fov: 60.0,
            track_id: None,
            track_offset_x: 0.0,
            track_offset_y: 0.0,
            shake_amplitude: 0.0,
            shake_frequency: 4.0,
            shake_decay: 0.0,
            shake_octaves: 3,
            shake_seed: 42,
            vignette: 0.0,
            blur: 0.0,
            flash: 0.0,
            cinematic_bars: None,
            viewfinder: false,
        }
    }
}

impl CameraAttrs {
    /// Parses camera attributes from the evaluated JSON attributes map.
    pub fn from_attrs(attrs: &HashMap<String, Value>) -> Self {
        Self::from_map(attrs)
    }

    /// Parses camera attributes from the evaluated JSON attributes map.
    pub fn from_map(attrs: &HashMap<String, Value>) -> Self {
        let mut c = Self::default();

        let get_f32 = |keys: &[&str]| -> Option<f32> {
            for key in keys {
                if let Some(v) = attrs.get(*key) {
                    if let Some(n) = v.as_f64() {
                        return Some(n as f32);
                    }
                    if let Some(s) = v.as_str() {
                        if let Ok(n) = s.trim().trim_end_matches("px").trim_end_matches("deg").parse::<f32>() {
                            return Some(n);
                        }
                    }
                }
            }
            None
        };

        let get_bool = |keys: &[&str]| -> Option<bool> {
            for key in keys {
                if let Some(v) = attrs.get(*key) {
                    if let Some(b) = v.as_bool() {
                        return Some(b);
                    }
                    if let Some(s) = v.as_str() {
                        if s.eq_ignore_ascii_case("true") {
                            return Some(true);
                        }
                        if s.eq_ignore_ascii_case("false") {
                            return Some(false);
                        }
                    }
                }
            }
            None
        };

        if let Some(z) = get_f32(&["zoom", "scale"]) {
            c.zoom = z.max(0.001);
        }
        if let Some(px) = get_f32(&["panX", "pan_x", "x"]) {
            c.pan_x = px;
        }
        if let Some(py) = get_f32(&["panY", "pan_y", "y"]) {
            c.pan_y = py;
        }
        if let Some(r) = get_f32(&["rotate", "rotation", "roll"]) {
            c.rotate = r;
        }
        if let Some(ox) = get_f32(&["originX", "origin_x"]) {
            c.origin_x = ox;
        }
        if let Some(oy) = get_f32(&["originY", "origin_y"]) {
            c.origin_y = oy;
        }
        if let Some(cl) = get_bool(&["clip", "overflow"]) {
            c.clip = cl;
        }

        // 3D parameters
        if let Some(p) = get_f32(&["pitch", "tilt", "tiltX", "rotateX"]) {
            c.pitch = p;
        }
        if let Some(y) = get_f32(&["yaw", "pan", "rotateY"]) {
            c.yaw = y;
        }
        if let Some(d) = get_f32(&["dolly", "panZ", "z", "distance"]) {
            c.dolly = d;
        }
        if let Some(fov) = get_f32(&["fov", "fieldOfView"]) {
            c.fov = fov.clamp(1.0, 175.0);
        }

        // Target tracking
        for k in &["trackId", "track_id", "target"] {
            if let Some(v) = attrs.get(*k) {
                if let Some(s) = v.as_str() {
                    let clean = s.trim();
                    if !clean.is_empty() {
                        c.track_id = Some(clean.to_string());
                        break;
                    }
                }
            }
        }
        if let Some(ox) = get_f32(&["trackOffsetX", "track_offset_x"]) {
            c.track_offset_x = ox;
        }
        if let Some(oy) = get_f32(&["trackOffsetY", "track_offset_y"]) {
            c.track_offset_y = oy;
        }

        // Procedural camera shake
        if let Some(shake_val) = attrs.get("shake") {
            if let Some(num) = shake_val.as_f64() {
                c.shake_amplitude = num as f32;
            } else if let Some(obj) = shake_val.as_object() {
                if let Some(a) = obj.get("amplitude").and_then(|v| v.as_f64()) {
                    c.shake_amplitude = a as f32;
                }
                if let Some(f) = obj.get("frequency").and_then(|v| v.as_f64()) {
                    c.shake_frequency = f as f32;
                }
                if let Some(d) = obj.get("decay").and_then(|v| v.as_f64()) {
                    c.shake_decay = d as f32;
                }
                if let Some(o) = obj.get("octaves").and_then(|v| v.as_u64()) {
                    c.shake_octaves = o as u32;
                }
                if let Some(s) = obj.get("seed").and_then(|v| v.as_u64()) {
                    c.shake_seed = s;
                }
            }
        }
        if let Some(sa) = get_f32(&["shakeAmplitude", "shake_amplitude", "shakeIntensity", "shake_intensity"]) {
            c.shake_amplitude = sa;
        }
        if let Some(sf) = get_f32(&["shakeFrequency", "shake_frequency", "shakeSpeed", "shake_speed"]) {
            c.shake_frequency = sf;
        }
        if let Some(sd) = get_f32(&["shakeDecay", "shake_decay"]) {
            c.shake_decay = sd;
        }

        // Lens optics
        if let Some(v_val) = attrs.get("vignette") {
            if let Some(num) = v_val.as_f64() {
                c.vignette = num as f32;
            } else if let Some(obj) = v_val.as_object() {
                if let Some(i) = obj.get("intensity").and_then(|v| v.as_f64()) {
                    c.vignette = i as f32;
                }
            }
        } else if let Some(v) = get_f32(&["vignetteIntensity", "vignette_intensity"]) {
            c.vignette = v;
        }

        if let Some(b) = get_f32(&["blur", "defocus"]) {
            c.blur = b.max(0.0);
        }
        if let Some(fl) = get_f32(&["flash", "exposure"]) {
            c.flash = fl.clamp(0.0, 1.0);
        }

        // Cinematic bars / letterbox
        if let Some(cb_val) = attrs.get("cinematicBars").or_else(|| attrs.get("letterbox")) {
            if let Some(num) = cb_val.as_f64() {
                c.cinematic_bars = Some(num as f32);
            } else if let Some(s) = cb_val.as_str() {
                let s = s.trim();
                if s == "2.39" || s == "2.39:1" || s == "cinemascope" || s == "anamorphic" {
                    c.cinematic_bars = Some(2.39);
                } else if s == "1.85" || s == "1.85:1" {
                    c.cinematic_bars = Some(1.85);
                } else if s == "16:9" {
                    c.cinematic_bars = Some(16.0 / 9.0);
                } else if s == "4:3" {
                    c.cinematic_bars = Some(4.0 / 3.0);
                } else if s == "1:1" || s == "square" {
                    c.cinematic_bars = Some(1.0);
                } else if s == "9:16" || s == "vertical" {
                    c.cinematic_bars = Some(9.0 / 16.0);
                } else if let Ok(n) = s.parse::<f32>() {
                    c.cinematic_bars = Some(n);
                }
            }
        }

        if let Some(vf) = get_bool(&["viewfinder", "grid", "safeZones"]) {
            c.viewfinder = vf;
        }

        c
    }
}

/// Evaluates deterministic procedural multi-harmonic camera shake noise.
/// Returns (dx, dy, drot).
pub fn compute_camera_shake(attrs: &CameraAttrs, time: f64) -> (f32, f32, f32) {
    if attrs.shake_amplitude <= 0.001 {
        return (0.0, 0.0, 0.0);
    }

    let t = time as f32;
    let decay_mult = if attrs.shake_decay > 0.0 {
        (-attrs.shake_decay * t).exp().max(0.0)
    } else {
        1.0
    };

    let base_amp = attrs.shake_amplitude * decay_mult;
    if base_amp <= 0.001 {
        return (0.0, 0.0, 0.0);
    }

    let freq = attrs.shake_frequency.max(0.1);
    let octaves = attrs.shake_octaves.clamp(1, 6);

    let seed = attrs.shake_seed;
    let phase_x = ((seed.wrapping_mul(1664525).wrapping_add(1013904223) % 1000) as f32) / 1000.0
        * std::f32::consts::TAU;
    let phase_y = ((seed.wrapping_mul(22695477).wrapping_add(1) % 1000) as f32) / 1000.0
        * std::f32::consts::TAU;
    let phase_rot = ((seed.wrapping_mul(1103515245).wrapping_add(12345) % 1000) as f32) / 1000.0
        * std::f32::consts::TAU;

    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    let mut drot = 0.0f32;

    let mut weight_sum = 0.0f32;
    for i in 1..=octaves {
        let harmonic = i as f32;
        let w = 1.0 / harmonic;
        weight_sum += w;
        let angle_x = (std::f32::consts::TAU * freq * harmonic * t) + (phase_x * harmonic);
        let angle_y = (std::f32::consts::TAU * freq * harmonic * 1.17 * t) + (phase_y * harmonic);
        let angle_r = (std::f32::consts::TAU * freq * harmonic * 0.73 * t) + (phase_rot * harmonic);

        dx += w * angle_x.sin();
        dy += w * angle_y.cos();
        drot += w * angle_r.sin();
    }

    if weight_sum > 0.0 {
        dx = (dx / weight_sum) * base_amp;
        dy = (dy / weight_sum) * base_amp;
        drot = (drot / weight_sum) * (base_amp * 0.1);
    }

    (dx, dy, drot)
}

/// Synthesizes the 2D kinematics and 3D spatial rig into a 4x4 Glam matrix.
pub fn compute_camera_matrix(
    attrs: &CameraAttrs,
    viewport_w: f32,
    viewport_h: f32,
    shake_dx: f32,
    shake_dy: f32,
    shake_drot: f32,
) -> Mat4 {
    let cx = viewport_w * attrs.origin_x;
    let cy = viewport_h * attrs.origin_y;

    let zoom = attrs.zoom.max(0.001);
    let total_pan_x = attrs.pan_x + shake_dx;
    let total_pan_y = attrs.pan_y + shake_dy;
    let total_rot_deg = attrs.rotate + shake_drot;

    // 2D Viewport Matrix:
    // Translate(cx, cy) * Scale(zoom, zoom, 1) * RotateZ(-total_rot) * Translate(-cx - panX/zoom, -cy - panY/zoom, 0)
    let m_2d = Mat4::from_translation(Vec3::new(cx, cy, 0.0))
        * Mat4::from_scale(Vec3::new(zoom, zoom, 1.0))
        * Mat4::from_rotation_z((-total_rot_deg).to_radians())
        * Mat4::from_translation(Vec3::new(
            -cx - (total_pan_x / zoom),
            -cy - (total_pan_y / zoom),
            0.0,
        ));

    // 3D Spatial Rig (if pitch, yaw, dolly, or fov non-default)
    let has_3d = attrs.pitch.abs() > 1e-3
        || attrs.yaw.abs() > 1e-3
        || attrs.dolly.abs() > 1e-3
        || (attrs.fov - 60.0).abs() > 1e-3;

    if !has_3d {
        m_2d
    } else {
        // Perspective distance d based on fov and viewport height
        let fov_rad = attrs.fov.to_radians().clamp(0.05, std::f32::consts::PI - 0.05);
        let dist = (viewport_h * 0.5) / (fov_rad * 0.5).tan();

        let persp = j2v_animation::create_perspective_matrix(dist, cx, cy);
        let rot_x = Mat4::from_rotation_x((-attrs.pitch).to_radians());
        let rot_y = Mat4::from_rotation_y((-attrs.yaw).to_radians());
        let dolly_trans = Mat4::from_translation(Vec3::new(0.0, 0.0, attrs.dolly));

        persp
            * Mat4::from_translation(Vec3::new(cx, cy, 0.0))
            * dolly_trans
            * rot_x
            * rot_y
            * Mat4::from_translation(Vec3::new(-cx, -cy, 0.0))
            * m_2d
    }
}

/// Renders post-processing optical overlays (Vignette, Letterbox, Flash, Viewfinder HUD).
pub fn render_camera_overlays(
    canvas: &Canvas,
    viewport_w: f32,
    viewport_h: f32,
    attrs: &CameraAttrs,
) {
    let local_rect = Rect::from_wh(viewport_w, viewport_h);

    // 1. Lens Vignette
    if attrs.vignette > 0.001 {
        let cx = viewport_w * 0.5;
        let cy = viewport_h * 0.5;
        let radius = ((viewport_w * viewport_w + viewport_h * viewport_h).sqrt() * 0.5) * 1.1;
        let colors = [
            Color4f::new(0.0, 0.0, 0.0, 0.0),
            Color4f::new(0.0, 0.0, 0.0, attrs.vignette.clamp(0.0, 1.0)),
        ];
        let pos = [0.4f32, 1.0f32];
        let colors_spec =
            skia_safe::gradient::Colors::new(&colors, Some(&pos[..]), TileMode::Clamp, None);
        let grad = skia_safe::gradient::Gradient::new(
            colors_spec,
            skia_safe::gradient::Interpolation::default(),
        );
        if let Some(shader) = skia_safe::gradient::shaders::radial_gradient(
            (Point::new(cx, cy), radius),
            &grad,
            None,
        ) {
            let mut p = Paint::default();
            p.set_shader(shader);
            p.set_dither(true);
            p.set_anti_alias(true);
            canvas.draw_rect(local_rect, &p);
        }
    }

    // 2. Exposure Flash
    if attrs.flash > 0.001 {
        let mut p = Paint::default();
        let alpha = attrs.flash.clamp(0.0, 1.0);
        p.set_color4f(Color4f::new(1.0, 1.0, 1.0, alpha), None);
        p.set_blend_mode(BlendMode::Screen);
        canvas.draw_rect(local_rect, &p);
    }

    // 3. Cinematic Letterbox Bars
    if let Some(target_ar) = attrs.cinematic_bars {
        if target_ar > 0.01 {
            let current_ar = viewport_w / viewport_h;
            let mut matte_paint = Paint::default();
            matte_paint.set_style(PaintStyle::Fill);
            matte_paint.set_color4f(Color4f::new(0.0, 0.0, 0.0, 1.0), None);

            if current_ar < target_ar {
                // Top and bottom bars
                let content_h = viewport_w / target_ar;
                let bar_h = ((viewport_h - content_h) * 0.5).max(0.0);
                if bar_h > 0.5 {
                    canvas.draw_rect(Rect::from_xywh(0.0, 0.0, viewport_w, bar_h), &matte_paint);
                    canvas.draw_rect(
                        Rect::from_xywh(0.0, viewport_h - bar_h, viewport_w, bar_h),
                        &matte_paint,
                    );
                }
            } else if current_ar > target_ar {
                // Left and right bars
                let content_w = viewport_h * target_ar;
                let bar_w = ((viewport_w - content_w) * 0.5).max(0.0);
                if bar_w > 0.5 {
                    canvas.draw_rect(Rect::from_xywh(0.0, 0.0, bar_w, viewport_h), &matte_paint);
                    canvas.draw_rect(
                        Rect::from_xywh(viewport_w - bar_w, 0.0, bar_w, viewport_h),
                        &matte_paint,
                    );
                }
            }
        }
    }

    // 4. Viewfinder / HUD Guides
    if attrs.viewfinder {
        let mut hud_paint = Paint::default();
        hud_paint.set_style(PaintStyle::Stroke);
        hud_paint.set_stroke_width(2.0);
        hud_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.4), None);
        hud_paint.set_anti_alias(true);

        let pad = 60.0;
        let len = 40.0;
        let r = Rect::from_xywh(pad, pad, viewport_w - pad * 2.0, viewport_h - pad * 2.0);

        // Corner brackets
        // Top-left
        canvas.draw_line((r.left(), r.top() + len), (r.left(), r.top()), &hud_paint);
        canvas.draw_line((r.left(), r.top()), (r.left() + len, r.top()), &hud_paint);
        // Top-right
        canvas.draw_line((r.right() - len, r.top()), (r.right(), r.top()), &hud_paint);
        canvas.draw_line((r.right(), r.top()), (r.right(), r.top() + len), &hud_paint);
        // Bottom-left
        canvas.draw_line((r.left(), r.bottom() - len), (r.left(), r.bottom()), &hud_paint);
        canvas.draw_line((r.left(), r.bottom()), (r.left() + len, r.bottom()), &hud_paint);
        // Bottom-right
        canvas.draw_line((r.right() - len, r.bottom()), (r.right(), r.bottom()), &hud_paint);
        canvas.draw_line((r.right(), r.bottom()), (r.right(), r.bottom() - len), &hud_paint);

        // Center crosshair
        let cx = viewport_w * 0.5;
        let cy = viewport_h * 0.5;
        let c_size = 12.0;
        canvas.draw_line((cx - c_size, cy), (cx + c_size, cy), &hud_paint);
        canvas.draw_line((cx, cy - c_size), (cx, cy + c_size), &hud_paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_attrs_defaults() {
        let attrs = HashMap::new();
        let cam = CameraAttrs::from_map(&attrs);
        assert_eq!(cam.zoom, 1.0);
        assert_eq!(cam.pan_x, 0.0);
        assert_eq!(cam.pan_y, 0.0);
        assert_eq!(cam.rotate, 0.0);
        assert!(cam.clip);
        assert_eq!(cam.origin_x, 0.5);
        assert_eq!(cam.origin_y, 0.5);
    }

    #[test]
    fn test_camera_attrs_parse_custom() {
        let mut attrs = HashMap::new();
        attrs.insert("zoom".to_string(), serde_json::json!(2.5));
        attrs.insert("panX".to_string(), serde_json::json!(150.0));
        attrs.insert("panY".to_string(), serde_json::json!(-80.0));
        attrs.insert("rotate".to_string(), serde_json::json!(12.0));
        attrs.insert("pitch".to_string(), serde_json::json!(20.0));
        attrs.insert("trackId".to_string(), serde_json::json!("hero_title"));
        attrs.insert("cinematicBars".to_string(), serde_json::json!("2.39:1"));
        attrs.insert("vignette".to_string(), serde_json::json!(0.6));
        attrs.insert("viewfinder".to_string(), serde_json::json!(true));

        let cam = CameraAttrs::from_map(&attrs);
        assert_eq!(cam.zoom, 2.5);
        assert_eq!(cam.pan_x, 150.0);
        assert_eq!(cam.pan_y, -80.0);
        assert_eq!(cam.rotate, 12.0);
        assert_eq!(cam.pitch, 20.0);
        assert_eq!(cam.track_id, Some("hero_title".to_string()));
        assert_eq!(cam.cinematic_bars, Some(2.39));
        assert_eq!(cam.vignette, 0.6);
        assert!(cam.viewfinder);
    }

    #[test]
    fn test_camera_pan_invariance_matrix() {
        let mut attrs = CameraAttrs::default();
        attrs.zoom = 2.0;
        attrs.pan_x = 100.0; // 100 screen pixels pan
        attrs.pan_y = 0.0;

        let mat = compute_camera_matrix(&attrs, 1920.0, 1080.0, 0.0, 0.0, 0.0);

        // Transform viewport center (960, 540)
        let center = glam::Vec4::new(960.0, 540.0, 0.0, 1.0);
        let transformed = mat * center;

        // At zoom 2.0, an element at the center (960, 540) should be shifted left by exactly 100 screen px: (860, 540)
        assert!((transformed.x - 860.0).abs() < 1e-3, "Expected x=860.0, got {}", transformed.x);
        assert!((transformed.y - 540.0).abs() < 1e-3, "Expected y=540.0, got {}", transformed.y);
    }

    #[test]
    fn test_camera_shake_determinism() {
        let mut attrs = CameraAttrs::default();
        attrs.shake_amplitude = 15.0;
        attrs.shake_frequency = 5.0;
        attrs.shake_seed = 12345;

        let (dx1, dy1, dr1) = compute_camera_shake(&attrs, 0.5);
        let (dx2, dy2, dr2) = compute_camera_shake(&attrs, 0.5);

        assert_eq!(dx1, dx2);
        assert_eq!(dy1, dy2);
        assert_eq!(dr1, dr2);
        assert!(dx1.abs() > 0.0 || dy1.abs() > 0.0);
    }

    #[test]
    fn test_camera_end_to_end_project_render() {
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;
        use crate::context::RenderContext;
        use crate::fonts::FontRegistry;
        use crate::renderer::render_project_frame;
        use crate::{ImageCache, SvgCache, VideoCache, LottieCache};
        use crate::qrcode_node::QrMatrixCache;

        let project_json = r##"{
            "fps": 30,
            "width": 800,
            "height": 600,
            "scenes": [
                {
                    "id": "camera_scene",
                    "duration": "2s",
                    "nodes": [
                        {
                            "tag": "camera",
                            "id": "main_cam",
                            "attrs": {
                                "zoom": 1.5,
                                "panX": 50,
                                "rotate": 5,
                                "vignette": 0.5,
                                "cinematicBars": "2.39:1",
                                "viewfinder": true
                            },
                            "children": [
                                {
                                    "tag": "div",
                                    "id": "backdrop",
                                    "style": {
                                        "backgroundColor": "#1e293b",
                                        "width": "800px",
                                        "height": "600px"
                                    },
                                    "children": [
                                        {
                                            "tag": "h1",
                                            "id": "tracked_target",
                                            "content": "Cinematic Target",
                                            "style": {
                                                "color": "#38bdf8",
                                                "fontSize": "48px"
                                            }
                                        }
                                    ]
                                }
                            ]
                        }
                    ]
                }
            ]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("resolve project");
        let mut ctx = RenderContext::new(800, 600).unwrap();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        render_project_frame(
            &resolved,
            0.5,
            &mut ctx,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        let mut buf = vec![0u8; 800 * 600 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        // Verify non-empty rendering
        assert!(buf.iter().any(|&b| b > 0));

        // Top bar of 2.39:1 letterbox should be black (all zeros / alpha 255)
        // At 800x600, 2.39:1 height is ~334px, so bar is ~133px high.
        // Row 10 center pixel (x=400, y=10) should be pure black (0, 0, 0, 255)
        let idx = (10 * 800 + 400) * 4;
        assert_eq!(buf[idx], 0, "Expected black R in letterbox bar");
        assert_eq!(buf[idx + 1], 0, "Expected black G in letterbox bar");
        assert_eq!(buf[idx + 2], 0, "Expected black B in letterbox bar");
    }

    #[test]
    fn test_camera_animated_attributes_render() {
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;
        use crate::context::RenderContext;
        use crate::fonts::FontRegistry;
        use crate::renderer::render_project_frame;
        use crate::{ImageCache, SvgCache, VideoCache, LottieCache};
        use crate::qrcode_node::QrMatrixCache;

        let project_json = r##"{
            "fps": 30,
            "width": 400,
            "height": 400,
            "scenes": [
                {
                    "id": "cam_anim_scene",
                    "duration": "2s",
                    "nodes": [
                        {
                            "tag": "camera",
                            "id": "anim_cam",
                            "attrs": {
                                "zoom": 1.0,
                                "panX": 0.0
                            },
                            "animations": [
                                {
                                    "trigger": "0s",
                                    "duration": "1s",
                                    "properties": {
                                        "zoom": { "from": 1.0, "to": 3.0 },
                                        "panX": { "from": 0.0, "to": 100.0 }
                                    }
                                }
                            ],
                            "children": [
                                {
                                    "tag": "div",
                                    "id": "box",
                                    "style": {
                                        "backgroundColor": "#ef4444",
                                        "width": "200px",
                                        "height": "200px"
                                    }
                                }
                            ]
                        }
                    ]
                }
            ]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("resolve project");
        let mut ctx1 = RenderContext::new(400, 400).unwrap();
        let mut ctx2 = RenderContext::new(400, 400).unwrap();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        // Render at t=0s
        render_project_frame(&resolved, 0.0, &mut ctx1, &font_reg, &image_cache, &video_cache, &lottie_cache, &svg_cache, &qr_cache, &j2v_audio::AudioCache::new(), &crate::math_node::MathCache::new());
        let mut buf1 = vec![0u8; 400 * 400 * 4];
        ctx1.extract_pixels(&mut buf1).unwrap();

        // Render at t=1s (zoomed & panned)
        render_project_frame(&resolved, 1.0, &mut ctx2, &font_reg, &image_cache, &video_cache, &lottie_cache, &svg_cache, &qr_cache, &j2v_audio::AudioCache::new(), &crate::math_node::MathCache::new());
        let mut buf2 = vec![0u8; 400 * 400 * 4];
        ctx2.extract_pixels(&mut buf2).unwrap();

        // Buffers must differ due to camera zoom & pan animation
        assert_ne!(buf1, buf2, "Camera animation should modify rendered frames between t=0 and t=1");
    }
}
