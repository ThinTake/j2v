use j2v_types::values::Color as J2vColor;
use skia_safe::{
    gradient::{self, Colors, Gradient, Interpolation},
    Color4f, ColorSpace, Point, Rect, Shader, TileMode,
};

#[derive(Debug, Clone)]
pub enum GradientSpec {
    Linear {
        angle_deg: f32, // CSS degrees: 0 = to top, 90 = to right, 180 = to bottom
        stops: Vec<(Color4f, Option<f32>)>,
    },
    Radial {
        cx_pct: f32, // 0.0 .. 1.0
        cy_pct: f32, // 0.0 .. 1.0
        stops: Vec<(Color4f, Option<f32>)>,
    },
}

// Backwards compatibility alias
pub type LinearGradientSpec = GradientSpec;

pub fn parse_linear_gradient(input: &str) -> Option<GradientSpec> {
    parse_gradient(input)
}

pub fn parse_gradient(input: &str) -> Option<GradientSpec> {
    let s = input.trim();
    if s.starts_with("linear-gradient(") && s.ends_with(')') {
        parse_linear_spec(&s[16..s.len() - 1].trim())
    } else if s.starts_with("radial-gradient(") && s.ends_with(')') {
        parse_radial_spec(&s[16..s.len() - 1].trim())
    } else {
        None
    }
}

fn parse_linear_spec(inner: &str) -> Option<GradientSpec> {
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

    let stops = parse_color_stops(&parts[start_idx..])?;
    if stops.len() < 2 {
        return None;
    }

    Some(GradientSpec::Linear { angle_deg, stops })
}

fn parse_radial_spec(inner: &str) -> Option<GradientSpec> {
    let parts = split_css_args(inner);
    if parts.len() < 2 {
        return None;
    }

    let mut cx_pct = 0.5f32;
    let mut cy_pct = 0.4f32; // Default slightly above center for cinematic spotlight glow
    let mut start_idx = 0;

    let first = parts[0].trim().to_lowercase();
    if first.starts_with("circle") || first.starts_with("ellipse") || first.contains("at ") {
        start_idx = 1;
        if let Some(at_idx) = first.find("at ") {
            let pos_str = &first[at_idx + 3..].trim();
            let coords: Vec<&str> = pos_str.split_whitespace().collect();
            if coords.len() == 2 {
                if let Ok(px) = coords[0].trim_end_matches('%').parse::<f32>() {
                    cx_pct = (px / 100.0).clamp(0.0, 1.0);
                }
                if let Ok(py) = coords[1].trim_end_matches('%').parse::<f32>() {
                    cy_pct = (py / 100.0).clamp(0.0, 1.0);
                }
            } else if coords.len() == 1 {
                if coords[0] == "center" {
                    cx_pct = 0.5;
                    cy_pct = 0.5;
                } else if coords[0] == "top" {
                    cx_pct = 0.5;
                    cy_pct = 0.0;
                } else if coords[0] == "bottom" {
                    cx_pct = 0.5;
                    cy_pct = 1.0;
                }
            }
        }
    }

    let stops = parse_color_stops(&parts[start_idx..])?;
    if stops.len() < 2 {
        return None;
    }

    Some(GradientSpec::Radial {
        cx_pct,
        cy_pct,
        stops,
    })
}

fn parse_color_stops(parts: &[String]) -> Option<Vec<(Color4f, Option<f32>)>> {
    let mut stops = Vec::new();
    for part in parts {
        let part_trimmed = part.trim();
        if part_trimmed.is_empty() {
            continue;
        }

        // Split off possible percentage or float at the end (e.g. "#6366f1 50%")
        let (color_str, pos) = if let Some(last_space) = part_trimmed.rfind(' ') {
            let possible_pos = part_trimmed[last_space + 1..].trim();
            if possible_pos.ends_with('%') {
                if let Ok(pct) = possible_pos.trim_end_matches('%').parse::<f32>() {
                    (part_trimmed[..last_space].trim(), Some(pct / 100.0))
                } else {
                    (part_trimmed, None)
                }
            } else if let Ok(val) = possible_pos.parse::<f32>() {
                (part_trimmed[..last_space].trim(), Some(val))
            } else {
                (part_trimmed, None)
            }
        } else {
            (part_trimmed, None)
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
            stops.push((Color4f::new(c.r, c.g, c.b, c.a), pos));
        }
    }

    if stops.len() >= 2 {
        Some(stops)
    } else {
        None
    }
}

pub fn create_linear_gradient_shader(
    spec: &GradientSpec,
    rect: Rect,
) -> Option<Shader> {
    create_gradient_shader(spec, rect)
}

pub fn create_gradient_shader(
    spec: &GradientSpec,
    rect: Rect,
) -> Option<Shader> {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return None;
    }

    let cs = ColorSpace::new_srgb();

    match spec {
        GradientSpec::Linear { angle_deg, stops } => {
            if stops.len() < 2 {
                return None;
            }

            let cx = rect.left() + w * 0.5;
            let cy = rect.top() + h * 0.5;

            // W3C CSS Linear Gradient Direction & Length Formula:
            // 0deg = to top, 90deg = to right, 180deg = to bottom, 270deg = to left
            let rad = angle_deg.to_radians();
            let u_x = rad.sin();
            let u_y = -rad.cos();

            // Length of line segment intersecting perpendiculars passing through box corners
            let len = (w * u_x).abs() + (h * u_y).abs();
            let half_len = len * 0.5;

            let p0 = Point::new(cx - u_x * half_len, cy - u_y * half_len);
            let p1 = Point::new(cx + u_x * half_len, cy + u_y * half_len);

            let colors: Vec<Color4f> = stops.iter().map(|(c, _)| *c).collect();
            let positions = normalize_positions(stops);

            let colors_spec = Colors::new(
                &colors,
                Some(positions.as_slice()),
                TileMode::Clamp,
                Some(cs),
            );
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::linear_gradient((p0, p1), &grad, None)
        }
        GradientSpec::Radial {
            cx_pct,
            cy_pct,
            stops,
        } => {
            if stops.len() < 2 {
                return None;
            }

            let center_x = rect.left() + w * cx_pct;
            let center_y = rect.top() + h * cy_pct;
            let center = Point::new(center_x, center_y);

            // Compute radius to the farthest corner
            let dx = (center_x - rect.left()).abs().max((rect.right() - center_x).abs());
            let dy = (center_y - rect.top()).abs().max((rect.bottom() - center_y).abs());
            let radius = (dx * dx + dy * dy).sqrt().max(1.0);

            let colors: Vec<Color4f> = stops.iter().map(|(c, _)| *c).collect();
            let positions = normalize_positions(stops);

            let colors_spec = Colors::new(
                &colors,
                Some(positions.as_slice()),
                TileMode::Clamp,
                Some(cs),
            );
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::radial_gradient((center, radius), &grad, None)
        }
    }
}

fn normalize_positions(stops: &[(Color4f, Option<f32>)]) -> Vec<f32> {
    let n = stops.len();
    let mut positions: Vec<Option<f32>> = stops.iter().map(|(_, p)| *p).collect();

    // Fix endpoints if omitted
    if positions[0].is_none() {
        positions[0] = Some(0.0);
    }
    if positions[n - 1].is_none() {
        positions[n - 1] = Some(1.0);
    }

    // Interpolate missing intermediate stops evenly
    let mut i = 0;
    while i < n {
        if positions[i].is_some() {
            i += 1;
            continue;
        }
        // Find next defined stop
        let start = i - 1;
        let mut end = i;
        while end < n && positions[end].is_none() {
            end += 1;
        }
        let start_pos = positions[start].unwrap();
        let end_pos = positions[end].unwrap();
        let count = (end - start) as f32;
        for k in 1..(end - start) {
            positions[start + k] = Some(start_pos + (end_pos - start_pos) * (k as f32 / count));
        }
        i = end + 1;
    }

    positions.into_iter().map(|p| p.unwrap_or(0.0)).collect()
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
