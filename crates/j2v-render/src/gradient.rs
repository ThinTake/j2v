use j2v_types::values::Color as J2vColor;
use skia_safe::{
    gradient::{self, Colors, Gradient, Interpolation},
    Color4f, ColorSpace, Point, Rect, Shader, TileMode,
};
use std::cell::RefCell;
use std::collections::HashMap;

const MAX_GRADIENT_CACHE_ENTRIES: usize = 512;

thread_local! {
    static GRADIENT_PARSE_CACHE: RefCell<HashMap<String, Option<LinearGradientSpec>>> =
        RefCell::new(HashMap::new());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopPos {
    Fraction(f32),
    Px(f32),
}

#[derive(Debug, Clone)]
pub enum GradientSpec {
    Linear {
        angle_deg: f32, // CSS degrees: 0 = to top, 90 = to right, 180 = to bottom
        stops: Vec<(Color4f, Option<StopPos>)>,
        repeating: bool,
    },
    Radial {
        cx_pct: f32, // 0.0 .. 1.0
        cy_pct: f32, // 0.0 .. 1.0
        stops: Vec<(Color4f, Option<StopPos>)>,
        repeating: bool,
    },
    Conic {
        cx_pct: f32, // 0.0 .. 1.0
        cy_pct: f32, // 0.0 .. 1.0
        start_angle_deg: f32, // in degrees, e.g. 0.0 = top (12 o'clock)
        stops: Vec<(Color4f, Option<StopPos>)>,
        repeating: bool,
    },
}

// Backwards compatibility alias
pub type LinearGradientSpec = GradientSpec;

pub fn parse_linear_gradient(input: &str) -> Option<GradientSpec> {
    parse_gradient(input)
}

pub fn parse_gradient(input: &str) -> Option<GradientSpec> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(cached) = GRADIENT_PARSE_CACHE.with(|c| c.borrow().get(s).cloned()) {
        return cached;
    }

    let inner_of = |prefix: &str| -> Option<&str> {
        s.strip_prefix(prefix)?.strip_suffix(')').map(str::trim)
    };
    let parsed = if let Some(inner) = inner_of("repeating-linear-gradient(") {
        parse_linear_spec(inner, true)
    } else if let Some(inner) = inner_of("repeating-radial-gradient(") {
        parse_radial_spec(inner, true)
    } else if let Some(inner) = inner_of("repeating-conic-gradient(") {
        parse_conic_spec(inner, true)
    } else if let Some(inner) = inner_of("linear-gradient(") {
        parse_linear_spec(inner, false)
    } else if let Some(inner) = inner_of("radial-gradient(") {
        parse_radial_spec(inner, false)
    } else if let Some(inner) = inner_of("conic-gradient(") {
        parse_conic_spec(inner, false)
    } else if let Some(inner) = inner_of("sweep-gradient(") {
        parse_conic_spec(inner, false)
    } else {
        None
    };

    GRADIENT_PARSE_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= MAX_GRADIENT_CACHE_ENTRIES {
            map.clear();
        }
        map.insert(s.to_string(), parsed.clone());
    });

    parsed
}

fn parse_linear_spec(inner: &str, repeating: bool) -> Option<GradientSpec> {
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

    Some(GradientSpec::Linear { angle_deg, stops, repeating })
}

fn parse_radial_spec(inner: &str, repeating: bool) -> Option<GradientSpec> {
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
        repeating,
    })
}

fn parse_conic_spec(inner: &str, repeating: bool) -> Option<GradientSpec> {
    let parts = split_css_args(inner);
    if parts.len() < 2 {
        return None;
    }

    let mut start_angle_deg = 0.0f32;
    let mut cx_pct = 0.5f32;
    let mut cy_pct = 0.5f32;
    let mut start_idx = 0;

    let first = parts[0].trim().to_lowercase();
    let has_from = first.contains("from ");
    let has_at = first.contains("at ");

    if has_from || has_at {
        start_idx = 1;
        if let Some(from_pos) = first.find("from ") {
            let after_from = &first[from_pos + 5..];
            let end_token = after_from.find(' ').unwrap_or(after_from.len());
            let angle_token = after_from[..end_token].trim();
            if angle_token.ends_with("deg") {
                if let Ok(deg) = angle_token.trim_end_matches("deg").trim().parse::<f32>() {
                    start_angle_deg = deg;
                }
            } else if angle_token.ends_with("turn") {
                if let Ok(turn) = angle_token.trim_end_matches("turn").trim().parse::<f32>() {
                    start_angle_deg = turn * 360.0;
                }
            } else if angle_token.ends_with("rad") {
                if let Ok(rad) = angle_token.trim_end_matches("rad").trim().parse::<f32>() {
                    start_angle_deg = rad.to_degrees();
                }
            } else if let Ok(deg) = angle_token.parse::<f32>() {
                start_angle_deg = deg;
            }
        }

        if let Some(at_pos) = first.find("at ") {
            let pos_str = &first[at_pos + 3..].trim();
            let (x, y) = parse_position_args(pos_str);
            cx_pct = x;
            cy_pct = y;
        }
    }

    let stops = parse_color_stops(&parts[start_idx..])?;
    if stops.len() < 2 {
        return None;
    }

    Some(GradientSpec::Conic {
        cx_pct,
        cy_pct,
        start_angle_deg,
        stops,
        repeating,
    })
}

fn parse_position_args(pos_str: &str) -> (f32, f32) {
    let mut cx_pct = 0.5f32;
    let mut cy_pct = 0.5f32;
    let coords: Vec<&str> = pos_str.split_whitespace().collect();
    if coords.len() >= 2 {
        if let Some(x) = parse_coord_pct(coords[0], true) {
            cx_pct = x;
        }
        if let Some(y) = parse_coord_pct(coords[1], false) {
            cy_pct = y;
        }
    } else if coords.len() == 1 {
        match coords[0] {
            "center" => { cx_pct = 0.5; cy_pct = 0.5; }
            "top" => { cx_pct = 0.5; cy_pct = 0.0; }
            "bottom" => { cx_pct = 0.5; cy_pct = 1.0; }
            "left" => { cx_pct = 0.0; cy_pct = 0.5; }
            "right" => { cx_pct = 1.0; cy_pct = 0.5; }
            other => {
                if let Some(v) = parse_coord_pct(other, true) {
                    cx_pct = v;
                    cy_pct = v;
                }
            }
        }
    }
    (cx_pct, cy_pct)
}

fn parse_coord_pct(s: &str, is_x: bool) -> Option<f32> {
    match s {
        "center" => Some(0.5),
        "left" => if is_x { Some(0.0) } else { None },
        "right" => if is_x { Some(1.0) } else { None },
        "top" => if !is_x { Some(0.0) } else { None },
        "bottom" => if !is_x { Some(1.0) } else { None },
        other => {
            if other.ends_with('%') {
                other.trim_end_matches('%').parse::<f32>().ok().map(|p| (p / 100.0).clamp(0.0, 1.0))
            } else if let Ok(v) = other.parse::<f32>() {
                Some(v.clamp(0.0, 1.0))
            } else {
                None
            }
        }
    }
}

fn parse_color_stops(parts: &[String]) -> Option<Vec<(Color4f, Option<StopPos>)>> {
    let mut stops = Vec::new();
    for part in parts {
        let part_trimmed = part.trim();
        if part_trimmed.is_empty() {
            continue;
        }

        // Split off possible percentage, deg, px length, or float at the end
        // (e.g. "#6366f1 50%", "#f00 90deg", "#000 10px"). `px` values are
        // stored as `StopPos::Px` and converted against the gradient line in
        // `resolve_positions` (the box size is only known at shader time).
        let (color_str, pos) = if let Some(last_space) = part_trimmed.rfind(' ') {
            let possible_pos = part_trimmed[last_space + 1..].trim();
            let head = part_trimmed[..last_space].trim();
            if let Some(pct) = possible_pos.strip_suffix('%') {
                pct.trim().parse::<f32>().map_or((part_trimmed, None), |pct| (head, Some(StopPos::Fraction(pct / 100.0))))
            } else if let Some(px) = possible_pos.strip_suffix("px") {
                px.trim().parse::<f32>().map_or((part_trimmed, None), |px| (head, Some(StopPos::Px(px))))
            } else if let Some(deg) = possible_pos.strip_suffix("deg") {
                deg.trim().parse::<f32>().map_or((part_trimmed, None), |deg| (head, Some(StopPos::Fraction(deg / 360.0))))
            } else if let Some(turn) = possible_pos.strip_suffix("turn") {
                turn.trim().parse::<f32>().map_or((part_trimmed, None), |turn| (head, Some(StopPos::Fraction(turn))))
            } else if let Some(rad) = possible_pos.strip_suffix("rad") {
                rad.trim().parse::<f32>().map_or((part_trimmed, None), |rad| (head, Some(StopPos::Fraction(rad.to_degrees() / 360.0))))
            } else if let Ok(val) = possible_pos.parse::<f32>() {
                (head, Some(StopPos::Fraction(val)))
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

/// True when every stop of the gradient is fully opaque, which makes the
/// shaded result opaque as well.
pub fn gradient_is_opaque(spec: &GradientSpec) -> bool {
    match spec {
        GradientSpec::Linear { stops, .. }
        | GradientSpec::Radial { stops, .. }
        | GradientSpec::Conic { stops, .. } => stops.iter().all(|(c, _)| c.a >= 1.0),
    }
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
        GradientSpec::Linear { angle_deg, stops, repeating } => {
            if stops.len() < 2 {
                return None;
            }
            let cx = rect.left() + w * 0.5;
            let cy = rect.top() + h * 0.5;
            // W3C CSS Linear Gradient Direction & Length Formula:
            // 0deg = to top, 90deg = to right, 180deg = to bottom, 270deg = to left
            let rad = angle_deg.to_radians();
            let (u_x, u_y) = (rad.sin(), -rad.cos());
            // Length of line segment intersecting perpendiculars passing through box corners
            let len = (w * u_x).abs() + (h * u_y).abs();
            let half_len = len * 0.5;
            let p0 = Point::new(cx - u_x * half_len, cy - u_y * half_len);
            let p1 = Point::new(cx + u_x * half_len, cy + u_y * half_len);
            let colors: Vec<Color4f> = stops.iter().map(|(c, _)| *c).collect();

            if *repeating {
                return linear_shader(&colors, &p0, &p1, len, stops, cs, rect);
            }
            let positions = resolve_positions(stops, len);
            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), TileMode::Clamp, Some(cs));
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::linear_gradient((p0, p1), &grad, None)
        }
        GradientSpec::Radial { cx_pct, cy_pct, stops, repeating } => {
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

            if *repeating {
                return match repeating_span(stops, radius) {
                    Some((first, last, positions)) => {
                        // shortcut: radial phase for first > 0 is approximated by
                        // shrinking the radius; exact for the common first == 0 case.
                        let _ = first;
                        let tile_radius = ((last - first) * radius).max(1e-4);
                        let colors_spec = Colors::new(&colors, Some(positions.as_slice()), TileMode::Repeat, Some(cs));
                        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
                        gradient::shaders::radial_gradient((center, tile_radius), &grad, None)
                    }
                    None => solid_linear_shader(colors.last().copied().unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0)), rect, cs),
                };
            }
            let positions = resolve_positions(stops, radius);
            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), TileMode::Clamp, Some(cs));
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::radial_gradient((center, radius), &grad, None)
        }
        GradientSpec::Conic { cx_pct, cy_pct, start_angle_deg, stops, repeating } => {
            if stops.len() < 2 {
                return None;
            }
            let center_x = rect.left() + w * cx_pct;
            let center_y = rect.top() + h * cy_pct;
            let center = Point::new(center_x, center_y);
            let colors: Vec<Color4f> = stops.iter().map(|(c, _)| *c).collect();
            // CSS 0deg is at top (12 o'clock). Skia 0deg is at right (3 o'clock).
            let skia_start = start_angle_deg - 90.0;

            if *repeating {
                // Conic lengths are not valid CSS; convert any px fallback against 360.
                return match repeating_span(stops, 360.0) {
                    Some((first, last, positions)) => {
                        let s0 = skia_start + first * 360.0;
                        let s1 = skia_start + last * 360.0;
                        let colors_spec = Colors::new(&colors, Some(positions.as_slice()), TileMode::Repeat, Some(cs));
                        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
                        gradient::shaders::sweep_gradient(center, (s0, s1), &grad, None)
                    }
                    None => solid_linear_shader(colors.last().copied().unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0)), rect, cs),
                };
            }
            let positions: Vec<f32> = resolve_positions(stops, 360.0)
                .into_iter()
                .map(|p| p.clamp(0.0, 1.0))
                .collect();
            let skia_end = skia_start + 360.0;
            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), TileMode::Clamp, Some(cs));
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::sweep_gradient(center, (skia_start, skia_end), &grad, None)
        }
    }
}

fn linear_shader(
    colors: &[Color4f],
    p0: &Point,
    p1: &Point,
    len: f32,
    stops: &[(Color4f, Option<StopPos>)],
    cs: ColorSpace,
    rect: Rect,
) -> Option<Shader> {
    match repeating_span(stops, len) {
        Some((first, last, positions)) => {
            let ux = (p1.x - p0.x) / len.max(1e-5);
            let uy = (p1.y - p0.y) / len.max(1e-5);
            let q0 = Point::new(p0.x + ux * first * len, p0.y + uy * first * len);
            let q1 = Point::new(p0.x + ux * last * len, p0.y + uy * last * len);
            let colors_spec = Colors::new(colors, Some(positions.as_slice()), TileMode::Repeat, Some(cs));
            let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
            gradient::shaders::linear_gradient((q0, q1), &grad, None)
        }
        None => solid_linear_shader(colors.last().copied().unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0)), rect, cs),
    }
}

/// Solid fill of `color` (zero-span repeating-gradient fallback, CSS Images 3).
fn solid_linear_shader(color: Color4f, rect: Rect, cs: ColorSpace) -> Option<Shader> {
    let colors = [color, color];
    let positions = [0.0f32, 1.0f32];
    let colors_spec = Colors::new(&colors, Some(&positions), TileMode::Clamp, Some(cs));
    let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
    gradient::shaders::linear_gradient(
        (Point::new(rect.left(), rect.top()), Point::new(rect.right(), rect.bottom())),
        &grad,
        None,
    )
}

/// Resolved `[first, last]` span of repeating stops, normalized to `[0, 1]`.
/// Returns `None` for a zero (or negative) span — callers must not divide by it.
fn repeating_span(stops: &[(Color4f, Option<StopPos>)], denom: f32) -> Option<(f32, f32, Vec<f32>)> {
    let resolved = resolve_positions(stops, denom);
    let first = *resolved.first()?;
    let last = *resolved.last()?;
    if !(last > first + 1e-5) || !last.is_finite() || !first.is_finite() {
        return None;
    }
    let span = last - first;
    let positions = resolved.iter().map(|p| ((p - first) / span).clamp(0.0, 1.0)).collect();
    Some((first, last, positions))
}

/// Stop positions as fractions of the gradient line. `Px` lengths convert
/// against `denom` (line length / radius / 360deg for conic).
fn resolve_positions(stops: &[(Color4f, Option<StopPos>)], denom: f32) -> Vec<f32> {
    let denom = if denom.is_finite() && denom > 0.0 { denom } else { 1.0 };
    let mut positions: Vec<Option<f32>> = stops
        .iter()
        .map(|(_, p)| {
            p.map(|sp| match sp {
                StopPos::Fraction(f) => f,
                StopPos::Px(px) => px / denom,
            })
        })
        .collect();
    fill_missing_positions(&mut positions);
    positions.into_iter().map(|p| p.unwrap_or(0.0)).collect()
}

fn fill_missing_positions(positions: &mut [Option<f32>]) {
    let n = positions.len();
    if n < 2 {
        return;
    }
    if positions[0].is_none() {
        positions[0] = Some(0.0);
    }
    if positions[n - 1].is_none() {
        positions[n - 1] = Some(1.0);
    }
    // Interpolate missing intermediate stops evenly between defined neighbours.
    let mut i = 0;
    while i < n {
        if positions[i].is_some() {
            i += 1;
            continue;
        }
        let start = i - 1;
        let mut end = i;
        while end < n && positions[end].is_none() {
            end += 1;
        }
        if end >= n {
            break;
        }
        let start_pos = positions[start].unwrap_or(0.0);
        let end_pos = positions[end].unwrap_or(1.0);
        let count = (end - start) as f32;
        for k in 1..(end - start) {
            positions[start + k] = Some(start_pos + (end_pos - start_pos) * (k as f32 / count));
        }
        i = end + 1;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_conic_gradient_syntax() {
        let grad = parse_gradient("conic-gradient(from 45deg at 50% 50%, #ff0000 0deg, #00ff00 180deg, #0000ff 360deg)").unwrap();
        match grad {
            GradientSpec::Conic { cx_pct, cy_pct, start_angle_deg, stops, repeating } => {
                assert!((cx_pct - 0.5).abs() < 1e-4);
                assert!((cy_pct - 0.5).abs() < 1e-4);
                assert!((start_angle_deg - 45.0).abs() < 1e-4);
                assert!(!repeating, "plain conic-gradient must stay non-repeating");
                assert_eq!(stops.len(), 3);
                assert_eq!(stops[0].1, Some(StopPos::Fraction(0.0)));
                assert_eq!(stops[1].1, Some(StopPos::Fraction(0.5)));
                assert_eq!(stops[2].1, Some(StopPos::Fraction(1.0)));
            }
            _ => panic!("Expected Conic gradient"),
        }
    }

    #[test]
    fn test_parse_conic_gradient_defaults_and_sweep_alias() {
        let grad = parse_gradient("sweep-gradient(#ff007f, #00ffff)").unwrap();
        match grad {
            GradientSpec::Conic { cx_pct, cy_pct, start_angle_deg, stops, repeating } => {
                assert!(!repeating);
                assert_eq!(cx_pct, 0.5);
                assert_eq!(cy_pct, 0.5);
                assert_eq!(start_angle_deg, 0.0);
                assert_eq!(stops.len(), 2);
            }
            _ => panic!("Expected Conic gradient from sweep-gradient"),
        }
    }

    #[test]
    fn test_create_conic_gradient_shader() {
        let grad = parse_gradient("conic-gradient(from 90deg at center, red, blue)").unwrap();
        let rect = Rect::from_wh(200.0, 200.0);
        let shader = create_gradient_shader(&grad, rect);
        assert!(shader.is_some(), "Conic shader must be created successfully");
    }

    fn render_shader_pixel(spec: &GradientSpec, w: i32, h: i32, x: i32, y: i32) -> [u8; 4] {
        use skia_safe::{surfaces, ImageInfo, Paint};
        let rect = Rect::from_wh(w as f32, h as f32);
        let shader = create_gradient_shader(spec, rect).expect("shader");
        let mut surface = surfaces::raster_n32_premul((w, h)).expect("surface");
        {
            let canvas = surface.canvas();
            let mut paint = Paint::default();
            paint.set_shader(shader);
            canvas.draw_rect(rect, &paint);
        }
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let info = ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None);
        surface.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0));
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn test_parse_repeating_linear_gradient_px_stops() {
        let grad = parse_gradient(
            "repeating-linear-gradient(45deg, #000 0px, #000 10px, #fff 10px, #fff 20px)",
        )
        .expect("repeating linear gradient parses");
        match &grad {
            GradientSpec::Linear { angle_deg, stops, repeating } => {
                assert!(*repeating);
                assert_eq!(*angle_deg, 45.0);
                assert_eq!(stops.len(), 4);
            }
            other => panic!("expected Linear, got {other:?}"),
        }
        // Pixel proof (90deg form): 10px black / 10px white stripes tile.
        let grad = parse_gradient(
            "repeating-linear-gradient(90deg, #000 0px, #000 10px, #fff 10px, #fff 20px)",
        )
        .expect("repeating linear gradient parses");
        let dark = render_shader_pixel(&grad, 100, 20, 5, 10);
        let light = render_shader_pixel(&grad, 100, 20, 15, 10);
        let dark_again = render_shader_pixel(&grad, 100, 20, 25, 10);
        let light_again = render_shader_pixel(&grad, 100, 20, 95, 10);
        assert!(dark[0] < 40, "x=5 should be black, got {dark:?}");
        assert!(light[0] > 200, "x=15 should be white, got {light:?}");
        assert!(dark_again[0] < 40, "x=25 should tile back to black, got {dark_again:?}");
        assert!(light_again[0] > 200, "x=95 should tile to white, got {light_again:?}");

        // Radial / conic repeating forms parse compactly (spec intact).
        let radial = parse_gradient("repeating-radial-gradient(circle at center, #000 0px, #fff 20px)").expect("radial");
        assert!(matches!(radial, GradientSpec::Radial { repeating: true, .. }));
        assert!(create_gradient_shader(&radial, Rect::from_wh(100.0, 100.0)).is_some());
        let conic = parse_gradient("repeating-conic-gradient(#f00 0%, #00f 25%)").expect("conic");
        assert!(matches!(conic, GradientSpec::Conic { repeating: true, .. }));
        assert!(create_gradient_shader(&conic, Rect::from_wh(100.0, 100.0)).is_some());
    }

    #[test]
    fn test_repeating_gradient_zero_span_is_safe_solid() {
        // Same-position stops: last colour wins, never a divide-by-zero / panic.
        for src in [
            "repeating-linear-gradient(90deg, #ff0000 50%, #0000ff 50%)",
            "repeating-linear-gradient(90deg, #ff0000 10px, #0000ff 10px)",
            "repeating-radial-gradient(circle at center, #ff0000 20px, #0000ff 20px)",
            "repeating-conic-gradient(#ff0000 50%, #0000ff 50%)",
        ] {
            let grad = parse_gradient(src).unwrap_or_else(|| panic!("parses: {src}"));
            let rect = Rect::from_wh(100.0, 100.0);
            assert!(create_gradient_shader(&grad, rect).is_some(), "solid fallback shader for {src}");
            let px = render_shader_pixel(&grad, 100, 100, 50, 50);
            assert!(px[2] > 200 && px[0] < 60, "zero-span falls back to last (blue) stop for {src}, got {px:?}");
        }
    }

    #[test]
    fn test_one_pixel_repeating_stop_is_treated_as_px_not_100_percent() {
        let grad = parse_gradient(
            "repeating-linear-gradient(90deg, #000 0px, #000 1px, #fff 1px, #fff 4px)",
        )
        .expect("1px repeating gradient parses");
        // x=0 -> black (0..1px), x=2 -> white (1..4px), x=4 -> black (4..5px).
        let p0 = render_shader_pixel(&grad, 20, 4, 0, 2);
        let p2 = render_shader_pixel(&grad, 20, 4, 2, 2);
        let p4 = render_shader_pixel(&grad, 20, 4, 4, 2);
        assert!(p0[0] < 40, "x=0 should be black, got {p0:?}");
        assert!(p2[0] > 200, "x=2 should be white, got {p2:?}");
        assert!(p4[0] < 40, "x=4 should tile back to black, got {p4:?}");
    }

    #[test]
    fn test_conic_angle_stops_preserve_out_of_range_values() {
        let grad = parse_gradient("repeating-conic-gradient(#ff0000 -45deg, #0000ff 45deg)")
            .expect("out-of-range conic stops parse");
        match grad {
            GradientSpec::Conic { stops, repeating, .. } => {
                assert!(repeating);
                assert_eq!(stops[0].1, Some(StopPos::Fraction(-45.0 / 360.0)));
                assert_eq!(stops[1].1, Some(StopPos::Fraction(45.0 / 360.0)));
            }
            _ => panic!("Expected Conic gradient"),
        }
    }
}
