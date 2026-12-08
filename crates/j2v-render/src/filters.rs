use skia_safe::{color_filters, image_filters, BlendMode, Color4f, ImageFilter, Vector};
use std::cell::RefCell;
use std::collections::HashMap;

const MAX_FILTER_CACHE_ENTRIES: usize = 512;

thread_local! {
    static FILTER_CHAIN_CACHE: RefCell<HashMap<String, Option<ImageFilter>>> =
        RefCell::new(HashMap::new());
    static FILTER_OVERFLOW_CACHE: RefCell<HashMap<String, f32>> =
        RefCell::new(HashMap::new());
}

/// Convert CSS MixBlendMode to Skia BlendMode
pub fn to_skia_blend_mode(mode: j2v_types::style::MixBlendMode) -> BlendMode {
    match mode {
        j2v_types::style::MixBlendMode::Normal => BlendMode::SrcOver,
        j2v_types::style::MixBlendMode::Multiply => BlendMode::Multiply,
        j2v_types::style::MixBlendMode::Screen => BlendMode::Screen,
        j2v_types::style::MixBlendMode::Overlay => BlendMode::Overlay,
        j2v_types::style::MixBlendMode::Darken => BlendMode::Darken,
        j2v_types::style::MixBlendMode::Lighten => BlendMode::Lighten,
        j2v_types::style::MixBlendMode::ColorDodge => BlendMode::ColorDodge,
        j2v_types::style::MixBlendMode::ColorBurn => BlendMode::ColorBurn,
        j2v_types::style::MixBlendMode::HardLight => BlendMode::HardLight,
        j2v_types::style::MixBlendMode::SoftLight => BlendMode::SoftLight,
        j2v_types::style::MixBlendMode::Difference => BlendMode::Difference,
        j2v_types::style::MixBlendMode::Exclusion => BlendMode::Exclusion,
        j2v_types::style::MixBlendMode::Hue => BlendMode::Hue,
        j2v_types::style::MixBlendMode::Saturation => BlendMode::Saturation,
        j2v_types::style::MixBlendMode::Color => BlendMode::Color,
        j2v_types::style::MixBlendMode::Luminosity => BlendMode::Luminosity,
        j2v_types::style::MixBlendMode::PlusLighter => BlendMode::Plus,
    }
}

/// Parse a CSS filter or backdrop-filter string into a composed Skia ImageFilter.
/// Supports: blur, brightness, contrast, grayscale, invert, sepia, saturate, hue-rotate, drop-shadow
pub fn parse_filter_chain(filter_str: &str) -> Option<ImageFilter> {
    let trimmed = filter_str.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return None;
    }

    if let Some(cached) = FILTER_CHAIN_CACHE.with(|c| c.borrow().get(trimmed).cloned()) {
        return cached;
    }

    let parsed = parse_filter_chain_uncached(trimmed);
    FILTER_CHAIN_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= MAX_FILTER_CACHE_ENTRIES {
            map.clear();
        }
        map.insert(trimmed.to_string(), parsed.clone());
    });
    parsed
}

fn parse_filter_chain_uncached(trimmed: &str) -> Option<ImageFilter> {

    let mut current_filter: Option<ImageFilter> = None;
    let functions = extract_css_functions(trimmed);

    for (name, args) in functions {
        let name_lower = name.to_lowercase();
        match name_lower.as_str() {
            "blur" => {
                let px = parse_length_px(&args).unwrap_or(0.0);
                if px > 0.0 {
                    let sigma = px * 0.5;
                    current_filter = image_filters::blur(
                        (sigma, sigma),
                        None,
                        current_filter.take(),
                        None,
                    );
                }
            }
            "brightness" => {
                let amount = parse_percent_or_factor(&args).unwrap_or(1.0);
                let matrix = [
                    amount, 0.0, 0.0, 0.0, 0.0,
                    0.0, amount, 0.0, 0.0, 0.0,
                    0.0, 0.0, amount, 0.0, 0.0,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "contrast" => {
                let c = parse_percent_or_factor(&args).unwrap_or(1.0);
                let intercept = 0.5 * (1.0 - c);
                let matrix = [
                    c, 0.0, 0.0, 0.0, intercept,
                    0.0, c, 0.0, 0.0, intercept,
                    0.0, 0.0, c, 0.0, intercept,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "grayscale" => {
                let g = parse_percent_or_factor(&args).unwrap_or(1.0).clamp(0.0, 1.0);
                let rw = 0.2126f32;
                let gw = 0.7152f32;
                let bw = 0.0722f32;
                let inv = 1.0 - g;
                let matrix = [
                    inv + g * rw, g * gw, g * bw, 0.0, 0.0,
                    g * rw, inv + g * gw, g * bw, 0.0, 0.0,
                    g * rw, g * gw, inv + g * bw, 0.0, 0.0,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "invert" => {
                let inv = parse_percent_or_factor(&args).unwrap_or(1.0).clamp(0.0, 1.0);
                let s = 1.0 - 2.0 * inv;
                let matrix = [
                    s, 0.0, 0.0, 0.0, inv,
                    0.0, s, 0.0, 0.0, inv,
                    0.0, 0.0, s, 0.0, inv,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "saturate" => {
                let s = parse_percent_or_factor(&args).unwrap_or(1.0).max(0.0);
                let rw = 0.2126f32;
                let gw = 0.7152f32;
                let bw = 0.0722f32;
                let inv = 1.0 - s;
                let matrix = [
                    rw * inv + s, gw * inv, bw * inv, 0.0, 0.0,
                    rw * inv, gw * inv + s, bw * inv, 0.0, 0.0,
                    rw * inv, gw * inv, bw * inv + s, 0.0, 0.0,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "sepia" => {
                let s = parse_percent_or_factor(&args).unwrap_or(1.0).clamp(0.0, 1.0);
                let inv = 1.0 - s;
                let matrix = [
                    inv + s * 0.393, s * 0.769, s * 0.189, 0.0, 0.0,
                    s * 0.349, inv + s * 0.686, s * 0.168, 0.0, 0.0,
                    s * 0.272, s * 0.534, inv + s * 0.131, 0.0, 0.0,
                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "hue-rotate" | "huerotate" => {
                let rad = parse_angle_radians(&args).unwrap_or(0.0);
                let cos = rad.cos();
                let sin = rad.sin();
                let rw = 0.2126f32;
                let gw = 0.7152f32;
                let bw = 0.0722f32;
                let matrix = [
                    rw + cos * (1.0 - rw) + sin * (-rw),
                    gw + cos * (-gw) + sin * (-gw),
                    bw + cos * (-bw) + sin * (1.0 - bw),
                    0.0, 0.0,

                    rw + cos * (-rw) + sin * 0.143,
                    gw + cos * (1.0 - gw) + sin * 0.140,
                    bw + cos * (-bw) + sin * (-0.283),
                    0.0, 0.0,

                    rw + cos * (-rw) + sin * (-(1.0 - rw)),
                    gw + cos * (-gw) + sin * gw,
                    bw + cos * (1.0 - bw) + sin * bw,
                    0.0, 0.0,

                    0.0, 0.0, 0.0, 1.0, 0.0,
                ];
                let cf = color_filters::matrix_row_major(&matrix, None);
                current_filter = image_filters::color_filter(cf, current_filter.take(), None);
            }
            "drop-shadow" => {
                if let Some((ox, oy, blur, color)) = parse_drop_shadow_args(&args) {
                    let sigma = blur * 0.5;
                    current_filter = image_filters::drop_shadow(
                        Vector::new(ox, oy),
                        (sigma, sigma),
                        color,
                        None,
                        current_filter.take(),
                        None,
                    );
                }
            }
            _ => {}
        }
    }

    current_filter
}

/// Largest distance a filter chain can spread pixels beyond its source, in
/// CSS pixels. Used to size compositing layers so a blurred node does not get
/// clipped at its layout box.
pub fn filter_overflow_px(filter_str: &str) -> f32 {
    let trimmed = filter_str.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return 0.0;
    }

    if let Some(cached) = FILTER_OVERFLOW_CACHE.with(|c| c.borrow().get(trimmed).copied()) {
        return cached;
    }

    let mut overflow = 0.0f32;
    for (name, args) in extract_css_functions(trimmed) {
        match name.to_lowercase().as_str() {
            "blur" => {
                // Gaussian: zero beyond three sigma (sigma = radius / 2).
                overflow = overflow.max(parse_length_px(&args).unwrap_or(0.0) * 1.5);
            }
            "drop-shadow" => {
                if let Some((ox, oy, blur, _)) = parse_drop_shadow_args(&args) {
                    overflow = overflow
                        .max(ox.abs() + blur * 1.5)
                        .max(oy.abs() + blur * 1.5);
                }
            }
            _ => {}
        }
    }

    FILTER_OVERFLOW_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= MAX_FILTER_CACHE_ENTRIES {
            map.clear();
        }
        map.insert(trimmed.to_string(), overflow);
    });
    overflow
}

/// Helper to break a string like "blur(10px) brightness(1.2)" into [("blur", "10px"), ("brightness", "1.2")]
fn extract_css_functions(input: &str) -> Vec<(String, String)> {
    let mut results = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }

        let mut name = String::new();
        name.push(c);
        while let Some(&next) = chars.peek() {
            if next == '(' || next.is_whitespace() {
                break;
            }
            name.push(chars.next().unwrap());
        }

        while let Some(&next) = chars.peek() {
            if next == '(' {
                chars.next();
                break;
            }
            chars.next();
        }

        let mut args = String::new();
        let mut depth = 1;
        while let Some(ch) = chars.next() {
            if ch == '(' {
                depth += 1;
                args.push(ch);
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                args.push(ch);
            } else {
                args.push(ch);
            }
        }

        let trimmed_name = name.trim().to_string();
        let trimmed_args = args.trim().to_string();
        if !trimmed_name.is_empty() {
            results.push((trimmed_name, trimmed_args));
        }
    }

    results
}

fn parse_length_px(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    if let Some(val) = trimmed.strip_suffix("px") {
        val.trim().parse::<f32>().ok()
    } else {
        trimmed.parse::<f32>().ok()
    }
}

fn parse_percent_or_factor(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    if let Some(val) = trimmed.strip_suffix('%') {
        val.trim().parse::<f32>().map(|pct| pct / 100.0).ok()
    } else {
        trimmed.parse::<f32>().ok()
    }
}

fn parse_angle_radians(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    if let Some(deg) = trimmed.strip_suffix("deg") {
        deg.trim().parse::<f32>().map(|d| d.to_radians()).ok()
    } else if let Some(rad) = trimmed.strip_suffix("rad") {
        rad.trim().parse::<f32>().ok()
    } else if let Some(turn) = trimmed.strip_suffix("turn") {
        turn.trim().parse::<f32>().map(|t| t * std::f32::consts::TAU).ok()
    } else {
        trimmed.parse::<f32>().map(|d| d.to_radians()).ok()
    }
}

fn parse_drop_shadow_args(s: &str) -> Option<(f32, f32, f32, Color4f)> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 3 {
        return None;
    }

    let ox = parse_length_px(parts[0])?;
    let oy = parse_length_px(parts[1])?;
    let blur = parse_length_px(parts[2]).unwrap_or(0.0);

    let color_str = if parts.len() >= 4 {
        parts[3..].join(" ")
    } else {
        "rgba(0,0,0,0.5)".to_string()
    };

    let col = j2v_types::values::Color::from_hex(&color_str)
        .or_else(|| j2v_types::values::Color::from_rgb_str(&color_str))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(Color4f::new(0.0, 0.0, 0.0, 0.5));

    Some((ox, oy, blur, col))
}
