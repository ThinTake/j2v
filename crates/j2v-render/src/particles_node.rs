use std::collections::HashMap;
use std::f32::consts::PI;

use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, Rect, RRect};

/// Deterministic 32-bit PRNG (Mulberry32) matching the JavaScript engine.
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        let s = if seed == 0 { 1 } else { seed };
        Self { state: s }
    }

    pub fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6d2b79f5);
        let mut t = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        t = (t ^ (t.wrapping_mul((t ^ (t >> 7)) | 61))) ^ t;
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleShape {
    Rect,
    Circle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleEmission {
    Burst,
    Continuous,
}

#[derive(Debug, Clone)]
pub struct ResolvedParticlesOpts {
    pub count: usize,
    pub colors: Vec<String>,
    pub shapes: Vec<ParticleShape>,
    pub emission: ParticleEmission,
    pub ox: f32,
    pub oy: f32,
    pub angle: f32,
    pub spread: f32,
    pub speed: f32,
    pub gravity: f32,
    pub wind: f32,
    pub sway: f32,
    pub size_min: f32,
    pub size_max: f32,
    pub life: f32,
    pub r#loop: bool,
    pub twinkle: bool,
    pub fade_in: f32,
    pub fade_out: f32,
    pub seed: u32,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub rotation: f32,
    pub color: String,
    pub shape: ParticleShape,
    pub alpha: f32,
}

fn get_preset_defaults(preset: &str) -> (
    Vec<String>,
    Vec<ParticleShape>,
    ParticleEmission,
    f32, // gravity
    f32, // speed
    f32, // sway
    f32, // size_min
    f32, // size_max
    f32, // life
    bool, // loop
    bool, // twinkle
) {
    match preset {
        "sparkles" => (
            vec![
                "#fef9c3".to_string(),
                "#fde68a".to_string(),
                "#ffffff".to_string(),
                "#facc15".to_string(),
            ],
            vec![ParticleShape::Circle],
            ParticleEmission::Continuous,
            0.0,
            26.0,
            12.0,
            1.5,
            4.0,
            2.2,
            true,
            true,
        ),
        "snow" => (
            vec![
                "#ffffff".to_string(),
                "#e0f2fe".to_string(),
                "#f8fafc".to_string(),
            ],
            vec![ParticleShape::Circle],
            ParticleEmission::Continuous,
            0.0,
            65.0,
            34.0,
            2.0,
            6.0,
            9.0,
            true,
            false,
        ),
        "embers" => (
            vec![
                "#fbbf24".to_string(),
                "#f97316".to_string(),
                "#ef4444".to_string(),
                "#fde68a".to_string(),
            ],
            vec![ParticleShape::Circle],
            ParticleEmission::Continuous,
            -60.0,
            70.0,
            26.0,
            1.5,
            4.5,
            4.0,
            true,
            true,
        ),
        "bubbles" => (
            vec![
                "#bae6fd".to_string(),
                "#e0f2fe".to_string(),
                "#ffffff".to_string(),
            ],
            vec![ParticleShape::Circle],
            ParticleEmission::Continuous,
            -45.0,
            55.0,
            20.0,
            3.0,
            10.0,
            6.0,
            true,
            false,
        ),
        _ /* confetti */ => (
            vec![
                "#38bdf8".to_string(),
                "#f472b6".to_string(),
                "#facc15".to_string(),
                "#34d399".to_string(),
                "#a855f7".to_string(),
                "#fb923c".to_string(),
            ],
            vec![ParticleShape::Rect],
            ParticleEmission::Burst,
            600.0,
            360.0,
            40.0,
            5.0,
            11.0,
            2.8,
            false,
            false,
        ),
    }
}

pub fn resolve_particles_opts(attrs: &HashMap<String, serde_json::Value>) -> ResolvedParticlesOpts {
    let preset_str = attrs
        .get("preset")
        .and_then(|v| v.as_str())
        .unwrap_or("confetti");

    let (
        def_colors,
        def_shapes,
        def_emission,
        def_gravity,
        def_speed,
        def_sway,
        def_size_min,
        def_size_max,
        def_life,
        def_loop,
        def_twinkle,
    ) = get_preset_defaults(preset_str);

    let count = attrs
        .get("count")
        .and_then(|v| v.as_u64())
        .unwrap_or(150) as usize;

    let colors = attrs
        .get("colors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or(def_colors);

    let shapes = attrs
        .get("shapes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| match s.as_str() {
                    Some("circle") => Some(ParticleShape::Circle),
                    Some("rect") => Some(ParticleShape::Rect),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or(def_shapes);

    let emission = attrs
        .get("emission")
        .and_then(|v| v.as_str())
        .map(|s| match s {
            "continuous" => ParticleEmission::Continuous,
            _ => ParticleEmission::Burst,
        })
        .unwrap_or(def_emission);

    let (ox, oy) = attrs
        .get("origin")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            if arr.len() >= 2 {
                let x = arr[0].as_f64()? as f32;
                let y = arr[1].as_f64()? as f32;
                Some((x, y))
            } else {
                None
            }
        })
        .unwrap_or((0.5, 0.35));

    let angle_deg = attrs
        .get("angle")
        .and_then(|v| v.as_f64())
        .map(|d| d as f32)
        .unwrap_or(-90.0);
    let angle = (angle_deg * PI) / 180.0;

    let spread_deg = attrs
        .get("spread")
        .and_then(|v| v.as_f64())
        .map(|d| d as f32)
        .unwrap_or(55.0);
    let spread = (spread_deg * PI) / 180.0;

    let speed = attrs
        .get("speed")
        .and_then(|v| v.as_f64())
        .map(|s| s as f32)
        .unwrap_or(def_speed);

    let gravity = attrs
        .get("gravity")
        .and_then(|v| v.as_f64())
        .map(|g| g as f32)
        .unwrap_or(def_gravity);

    let wind = attrs
        .get("wind")
        .and_then(|v| v.as_f64())
        .map(|w| w as f32)
        .unwrap_or(0.0);

    let sway = attrs
        .get("sway")
        .and_then(|v| v.as_f64())
        .map(|s| s as f32)
        .unwrap_or(def_sway);

    let (size_min, size_max) = if let Some(size_val) = attrs.get("size") {
        if let Some(num) = size_val.as_f64() {
            let n = num as f32;
            (n, n)
        } else if let Some(arr) = size_val.as_array() {
            if arr.len() >= 2 {
                let s1 = arr[0].as_f64().unwrap_or(def_size_min as f64) as f32;
                let s2 = arr[1].as_f64().unwrap_or(def_size_max as f64) as f32;
                (s1.min(s2), s1.max(s2))
            } else {
                (def_size_min, def_size_max)
            }
        } else {
            (def_size_min, def_size_max)
        }
    } else {
        (def_size_min, def_size_max)
    };

    let life = attrs
        .get("life")
        .and_then(|v| v.as_f64())
        .map(|l| l as f32)
        .unwrap_or(def_life);

    let r#loop = attrs
        .get("loop")
        .and_then(|v| v.as_bool())
        .unwrap_or(def_loop);

    let twinkle = attrs
        .get("twinkle")
        .and_then(|v| v.as_bool())
        .unwrap_or(def_twinkle);

    let fade_in = attrs
        .get("fadeIn")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(0.08);

    let fade_out = attrs
        .get("fadeOut")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(0.35);

    let seed = attrs
        .get("seed")
        .and_then(|v| v.as_u64())
        .unwrap_or(7) as u32;

    ResolvedParticlesOpts {
        count,
        colors,
        shapes,
        emission,
        ox,
        oy,
        angle,
        spread,
        speed,
        gravity,
        wind,
        sway,
        size_min,
        size_max,
        life,
        r#loop,
        twinkle,
        fade_in,
        fade_out,
        seed,
    }
}

pub fn compute_particles(
    opts: &ResolvedParticlesOpts,
    width: f32,
    height: f32,
    time: f32,
) -> Vec<Particle> {
    let mut rng = Mulberry32::new(
        opts.seed
            .wrapping_mul(100003)
            .wrapping_add((opts.count as u32).wrapping_mul(101)),
    );
    let mut out = Vec::with_capacity(opts.count);
    let m = 24.0f32; // offscreen margin for wrapping

    for _ in 0..opts.count {
        let r1 = rng.next_f32();
        let r2 = rng.next_f32();
        let r3 = rng.next_f32();
        let r4 = rng.next_f32();
        let r5 = rng.next_f32();
        let r6 = rng.next_f32();

        let color_idx = (r1 * opts.colors.len() as f32).floor() as usize % opts.colors.len();
        let color = opts.colors[color_idx].clone();

        let shape_idx = (r2 * opts.shapes.len() as f32).floor() as usize % opts.shapes.len();
        let shape = opts.shapes[shape_idx];

        let size = opts.size_min + r3 * (opts.size_max - opts.size_min);
        let spin = (r4 - 0.5) * 10.0;
        let phase = r5 * PI * 2.0;
        let sway_freq = 0.6 + r6 * 1.8;

        if opts.emission == ParticleEmission::Burst {
            let age = if opts.r#loop && opts.life > 0.0 {
                time % opts.life
            } else {
                time
            };

            if age < 0.0 || age > opts.life {
                continue;
            }

            let a = opts.angle + (r4 - 0.5) * opts.spread;
            let v = opts.speed * (0.35 + 0.65 * r5);
            let ox = opts.ox * width;
            let oy = opts.oy * height;

            let x = ox
                + a.cos() * v * age
                + 0.5 * opts.wind * age * age
                + (age * sway_freq + phase).sin() * opts.sway * age.min(1.0);
            let y = oy + a.sin() * v * age + 0.5 * opts.gravity * age * age;

            let life_t = if opts.life > 0.0 { age / opts.life } else { 1.0 };
            let mut alpha = 1.0f32;

            if life_t < opts.fade_in {
                alpha = life_t / opts.fade_in.max(0.001);
            } else if life_t > 1.0 - opts.fade_out {
                alpha = (1.0 - life_t) / opts.fade_out.max(0.001);
            }

            if opts.twinkle {
                alpha *= 0.45 + 0.55 * (age * 5.0 + phase).sin().abs();
            }

            out.push(Particle {
                x,
                y,
                size,
                rotation: phase + spin * age,
                color,
                shape,
                alpha: alpha.clamp(0.0, 1.0),
            });
        } else {
            // Ambient field: drift + wrap spatially (always alive)
            let vy = opts.speed * (0.5 + r4);
            let fall = opts.gravity >= 0.0;
            let span = height + m * 2.0;
            let y0 = r1 * span;
            let y_raw = if fall { y0 + vy * time } else { y0 - vy * time };
            let y = ((y_raw % span) + span) % span - m;

            let x_span = width + m * 2.0;
            let x_raw = r2 * x_span + 0.5 * opts.wind * time;
            let x = ((x_raw % x_span) + x_span) % x_span - m + (time * sway_freq + phase).sin() * opts.sway;

            let mut alpha = 0.95f32;
            if opts.twinkle {
                alpha *= 0.35 + 0.65 * (time * 3.0 + phase).sin().abs();
            }

            out.push(Particle {
                x,
                y,
                size,
                rotation: phase + spin * time * 0.3,
                color,
                shape,
                alpha: alpha.clamp(0.0, 1.0),
            });
        }
    }

    out
}

pub fn render_particles_node(
    canvas: &Canvas,
    local_rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    element_time: f32,
) {
    let w = local_rect.width();
    let h = local_rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let opts = resolve_particles_opts(attrs);
    let particles = compute_particles(&opts, w, h, element_time.max(0.0));

    let mut paint = Paint::default();
    paint.set_style(PaintStyle::Fill);
    paint.set_anti_alias(true);

    for p in particles {
        if p.alpha <= 0.01 {
            continue;
        }

        // Offscreen cull
        if p.x < -30.0 || p.x > w + 30.0 || p.y < -30.0 || p.y > h + 30.0 {
            continue;
        }

        let parsed_color = j2v_types::values::Color::from_hex(&p.color)
            .or_else(|| j2v_types::values::Color::from_rgb_str(&p.color))
            .unwrap_or(j2v_types::values::Color::WHITE);

        let final_alpha = (parsed_color.a * p.alpha).clamp(0.0, 1.0);
        paint.set_color4f(
            Color4f::new(parsed_color.r, parsed_color.g, parsed_color.b, final_alpha),
            None,
        );

        match p.shape {
            ParticleShape::Circle => {
                canvas.draw_circle(Point::new(p.x, p.y), p.size / 2.0, &paint);
            }
            ParticleShape::Rect => {
                canvas.save();
                canvas.translate(Point::new(p.x, p.y));
                canvas.rotate(p.rotation.to_degrees(), None);

                let pw = p.size;
                let ph = p.size * 0.62;
                let rx = pw.min(ph) * 0.18;
                let rect = Rect::from_xywh(-pw / 2.0, -ph / 2.0, pw, ph);
                let rrect = RRect::new_rect_xy(rect, rx, rx);
                canvas.draw_rrect(rrect, &paint);

                canvas.restore();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mulberry32_deterministic() {
        let mut rng1 = Mulberry32::new(42);
        let mut rng2 = Mulberry32::new(42);
        for _ in 0..10 {
            let v1 = rng1.next_f32();
            let v2 = rng2.next_f32();
            assert_eq!(v1, v2);
            assert!(v1 >= 0.0 && v1 < 1.0);
        }
    }

    #[test]
    fn test_confetti_burst() {
        let mut attrs = HashMap::new();
        attrs.insert("preset".to_string(), serde_json::json!("confetti"));
        attrs.insert("count".to_string(), serde_json::json!(50));

        let opts = resolve_particles_opts(&attrs);
        assert_eq!(opts.count, 50);
        assert_eq!(opts.emission, ParticleEmission::Burst);

        let p_at_0 = compute_particles(&opts, 800.0, 450.0, 0.5);
        assert!(!p_at_0.is_empty());
        for p in &p_at_0 {
            assert!(p.x.is_finite() && p.y.is_finite());
            assert!(p.alpha >= 0.0 && p.alpha <= 1.0);
        }
    }

    #[test]
    fn test_sparkles_continuous() {
        let mut attrs = HashMap::new();
        attrs.insert("preset".to_string(), serde_json::json!("sparkles"));
        attrs.insert("count".to_string(), serde_json::json!(30));

        let opts = resolve_particles_opts(&attrs);
        assert_eq!(opts.emission, ParticleEmission::Continuous);

        let p = compute_particles(&opts, 1920.0, 1080.0, 2.0);
        assert_eq!(p.len(), 30);
    }
}
