use skia_safe::{gradient_shader, Color, Color4f, Point, Rect, Shader, TileMode};
use j2v_types::values::Color as J2vColor;

#[derive(Debug, Clone)]
pub struct LinearGradientSpec {
    pub angle_deg: f32, // CSS degrees: 0 = to top, 90 = to right, 180 = to bottom
    pub stops: Vec<(Color, Option<f32>)>, // (color, position 0.0..1.0)
}

pub fn parse_linear_gradient(input: &str) -> Option<LinearGradientSpec> {
    let s = input.trim();
    if !s.starts_with("linear-gradient(") || !s.ends_with(')') {
        return None;
    }

    let inner = &s[16..s.len() - 1].trim();
    // Split tokens while respecting parentheses (e.g. rgba(0,0,0,0.5))
    let parts = split_css_args(inner);
    if parts.len() < 2 {
        return None;
    }

    let mut angle_deg = 180.0f32; // Default is 'to bottom'
    let mut start_idx = 0;

    let first = parts[0].trim().to_lowercase();
    if first.ends_with("deg") {
        if let Ok(deg) = first.trim_end_matches("deg").trim().parse::<f32>() {
            angle_deg = deg;
            start_idx = 1;
        }
    } else if first.starts_with("to ") {
        let dir = first[3..].trim();
        angle_deg = match dir {
            "top" => 0.0,
            "right top" | "top right" => 45.0,
            "right" => 90.0,
            "right bottom" | "bottom right" => 135.0,
            "bottom" => 180.0,
            "left bottom" | "bottom left" => 225.0,
            "left" => 270.0,
            "left top" | "top left" => 315.0,
            _ => 180.0,
        };
        start_idx = 1;
    }

    let mut stops = Vec::new();
    for part in &parts[start_idx..] {
        let part_trimmed = part.trim();
        if part_trimmed.is_empty() {
            continue;
        }

        // Check if there is a percentage or stop offset at the end
        // e.g. "#6366f1 50%" or "rgba(255, 0, 0, 0.5) 100%"
        let (color_str, pos) = if let Some(last_space) = part_trimmed.rfind(' ') {
            let possible_pos = part_trimmed[last_space + 1..].trim();
            if possible_pos.ends_with('%') {
                if let Ok(pct) = possible_pos.trim_end_matches('%').parse::<f32>() {
                    (&part_trimmed[..last_space].trim(), Some(pct / 100.0))
                } else {
                    (&part_trimmed, None)
                }
            } else if let Ok(val) = possible_pos.parse::<f32>() {
                (&part_trimmed[..last_space].trim(), Some(val))
            } else {
                (&part_trimmed, None)
            }
        } else {
            (&part_trimmed, None)
        };

        let parsed_color = J2vColor::from_hex(color_str)
            .or_else(|| J2vColor::from_rgb_str(color_str))
            .or_else(|| match color_str.to_lowercase().as_str() {
                "white" => Some(J2vColor::WHITE),
                "black" => Some(J2vColor::BLACK),
                "transparent" => Some(J2vColor::TRANSPARENT),
                "red" => Some(J2vColor::new(1.0, 0.0, 0.0, 1.0)),
                "blue" => Some(J2vColor::new(0.0, 0.0, 1.0, 1.0)),
                "green" => Some(J2vColor::new(0.0, 0.5, 0.0, 1.0)),
                "yellow" => Some(J2vColor::new(1.0, 1.0, 0.0, 1.0)),
                "cyan" => Some(J2vColor::new(0.0, 1.0, 1.0, 1.0)),
                "purple" => Some(J2vColor::new(0.5, 0.0, 0.5, 1.0)),
                _ => None,
            });

        if let Some(c) = parsed_color {
            let sk_color = Color4f::new(c.r, c.g, c.b, c.a).to_color();
            stops.push((sk_color, pos));
        }
    }

    if stops.len() < 2 {
        return None;
    }

    Some(LinearGradientSpec { angle_deg, stops })
}

pub fn create_linear_gradient_shader(
    spec: &LinearGradientSpec,
    rect: Rect,
) -> Option<Shader> {
    if spec.stops.len() < 2 {
        return None;
    }

    let w = rect.width();
    let h = rect.height();
    let cx = rect.left() + w * 0.5;
    let cy = rect.top() + h * 0.5;

    // Convert CSS angle (0deg is top, 90deg is right, clockwise)
    // to cartesian angle from center
    let rad = (spec.angle_deg - 90.0).to_radians();
    let half_diag = ((w * 0.5).powi(2) + (h * 0.5).powi(2)).sqrt();
    let dx = rad.cos() * half_diag;
    let dy = rad.sin() * half_diag;

    let p0 = Point::new(cx - dx, cy - dy);
    let p1 = Point::new(cx + dx, cy + dy);

    let colors: Vec<Color> = spec.stops.iter().map(|(c, _)| *c).collect();
    let n = colors.len();
    let positions: Vec<f32> = spec
        .stops
        .iter()
        .enumerate()
        .map(|(i, (_, pos))| pos.unwrap_or(i as f32 / (n - 1) as f32))
        .collect();

    gradient_shader::linear(
        (p0, p1),
        colors.as_slice(),
        Some(positions.as_slice()),
        TileMode::Clamp,
        None,
        None,
    )
}

fn split_css_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut paren_depth = 0;

    for c in input.chars() {
        match c {
            '(' => {
                paren_depth += 1;
                cur.push(c);
            }
            ')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
                cur.push(c);
            }
            ',' if paren_depth == 0 => {
                args.push(cur.trim().to_string());
                cur.clear();
            }
            _ => {
                cur.push(c);
            }
        }
    }
    if !cur.trim().is_empty() {
        args.push(cur.trim().to_string());
    }
    args
}
