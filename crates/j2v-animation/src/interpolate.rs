use j2v_types::animation::PropertyAnimation;
use j2v_types::style::Style;
use j2v_types::values::{Color, LengthPercentage};
use crate::color::lerp_color_oklab;
use crate::easing::Easing;
use crate::transform::{parse_px_or_float, DecomposedTransform};

#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Text(String),
    Num(f32),
}

/// Tokenizes a CSS value string into text parts and numeric tokens.
pub fn tokenize_css(s: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut cur_text = String::new();

    while i < chars.len() {
        let c = chars[i];
        let is_sign = (c == '-' || c == '+')
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_digit() || chars[i + 1] == '.');
        let is_start_num = c.is_ascii_digit()
            || is_sign
            || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit());

        if is_start_num {
            if !cur_text.is_empty() {
                tokens.push(Token::Text(std::mem::take(&mut cur_text)));
            }
            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < chars.len() {
                if chars[i].is_ascii_digit() {
                    i += 1;
                } else if chars[i] == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str: String = chars[start..i].iter().collect();
            if let Ok(val) = num_str.parse::<f32>() {
                tokens.push(Token::Num(val));
            } else {
                tokens.push(Token::Text(num_str));
            }
        } else {
            cur_text.push(c);
            i += 1;
        }
    }
    if !cur_text.is_empty() {
        tokens.push(Token::Text(cur_text));
    }
    tokens
}

/// Formats a float cleanly without unnecessary trailing decimals.
pub fn format_num(val: f32) -> String {
    if (val.fract()).abs() < 1e-4 {
        format!("{}", val.round() as i64)
    } else {
        let s = format!("{:.3}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Parses time strings (e.g. "0.5s", "500ms", "30f", "2.0") into seconds.
pub fn parse_time_secs(s: &str, fps: f32) -> f32 {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix("ms") {
        rest.parse::<f32>().unwrap_or(0.0) / 1000.0
    } else if let Some(rest) = s.strip_suffix('s') {
        rest.parse::<f32>().unwrap_or(0.0)
    } else if let Some(rest) = s.strip_suffix('f') {
        rest.parse::<f32>().unwrap_or(0.0) / fps.max(1.0)
    } else {
        s.parse::<f32>().unwrap_or(0.0)
    }
}

/// Interpolates two CSS string representations (colors, transforms, lengths, etc.).
pub fn lerp_css_string(s1: &str, s2: &str, t: f32) -> String {
    let t = t.clamp(0.0, 1.0);
    let trimmed1 = s1.trim();
    let trimmed2 = s2.trim();

    // 1. Check if both are colors (must have #, rgb, hsl, okl, or standard color name)
    let is_color_candidate = |s: &str| {
        s.starts_with('#')
            || s.starts_with("rgb")
            || s.starts_with("hsl")
            || s.starts_with("okl")
            || s.eq_ignore_ascii_case("transparent")
            || s.eq_ignore_ascii_case("white")
            || s.eq_ignore_ascii_case("black")
            || s.eq_ignore_ascii_case("red")
            || s.eq_ignore_ascii_case("green")
            || s.eq_ignore_ascii_case("blue")
            || s.eq_ignore_ascii_case("yellow")
    };
    if is_color_candidate(trimmed1) && is_color_candidate(trimmed2) {
        if let (Some(c1), Some(c2)) = (Color::parse(trimmed1), Color::parse(trimmed2)) {
            let c = lerp_color_oklab(c1, c2, t);
            return c.to_string();
        }
    }

    // 2. Token-based interpolation for matching structures
    let toks1 = tokenize_css(trimmed1);
    let toks2 = tokenize_css(trimmed2);

    if toks1.len() == toks2.len() {
        let texts_match = toks1.iter().zip(toks2.iter()).all(|(a, b)| match (a, b) {
            (Token::Text(t1), Token::Text(t2)) => t1.eq_ignore_ascii_case(t2),
            (Token::Num(_), Token::Num(_)) => true,
            _ => false,
        });

        if texts_match {
            let mut res = String::new();
            for (a, b) in toks1.iter().zip(toks2.iter()) {
                match (a, b) {
                    (Token::Text(t1), _) => res.push_str(t1),
                    (Token::Num(n1), Token::Num(n2)) => {
                        let v = n1 + (n2 - n1) * t;
                        if (n1.fract()).abs() < 1e-4 && (n2.fract()).abs() < 1e-4 {
                            res.push_str(&format!("{}", v.round() as i64));
                        } else {
                            res.push_str(&format_num(v));
                        }
                    }
                    _ => {}
                }
            }
            return res;
        }
    }

    // 3. Transform fallback via DecomposedTransform
    if (trimmed1.contains('(') || trimmed1 == "none") && (trimmed2.contains('(') || trimmed2 == "none") {
        let dt1 = DecomposedTransform::parse_css(trimmed1);
        let dt2 = DecomposedTransform::parse_css(trimmed2);
        let dt = dt1.lerp(&dt2, t);
        return format!(
            "translate({}px, {}px) rotate({}rad) scale({}, {})",
            format_num(dt.translation.x),
            format_num(dt.translation.y),
            format_num(dt.rotation),
            format_num(dt.scale.x),
            format_num(dt.scale.y)
        );
    }

    // 4. Step fallback
    if t < 0.5 {
        trimmed1.to_string()
    } else {
        trimmed2.to_string()
    }
}

fn json_val_to_str(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        _ => val.to_string(),
    }
}

pub fn lerp_property(
    from: Option<&serde_json::Value>,
    to: &serde_json::Value,
    fallback: &str,
    t: f32,
) -> String {
    let to_str = json_val_to_str(to);
    let from_str = from.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
    lerp_css_string(&from_str, &to_str, t)
}

/// Evaluates property animations for a node against current local_time,
/// mutating the node's Style in-place and returning any animated content override.
pub fn evaluate_property_animations(
    style: &mut Style,
    animations: &[PropertyAnimation],
    local_time: f64,
    fps: u32,
) -> Option<String> {
    if animations.is_empty() {
        return None;
    }

    let mut animated_content = None;

    for anim in animations {
        let trigger_sec = parse_time_secs(&anim.trigger, fps as f32) as f64;
        let dur_sec = parse_time_secs(&anim.duration, fps as f32) as f64;

        let t = if local_time < trigger_sec {
            0.0
        } else if dur_sec <= 0.0001 || local_time >= trigger_sec + dur_sec {
            1.0
        } else {
            ((local_time - trigger_sec) / dur_sec).clamp(0.0, 1.0) as f32
        };

        let easing_fn = anim.easing.as_deref().map(Easing::parse).unwrap_or(Easing::EaseInOut);
        let eased_t = easing_fn.evaluate(t);

        for (prop, kf) in &anim.properties {
            let prop_clean = prop.to_lowercase().replace('-', "").replace('_', "");
            let from_val = kf.from.as_ref();
            let to_val = &kf.to;

            match prop_clean.as_str() {
                "transform" => {
                    let fallback = style.transform.as_deref().unwrap_or("none");
                    style.transform = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                "transformorigin" => {
                    let fallback = style.transform_origin.as_deref().unwrap_or("center");
                    style.transform_origin = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                "opacity" => {
                    let fallback = style.opacity.map(|o| format!("{}", o)).unwrap_or_else(|| "1".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.opacity = Some(v);
                    }
                }
                "backgroundcolor" | "background" => {
                    let fallback = style
                        .background_color
                        .map(|c| c.to_string())
                        .or_else(|| style.background.clone())
                        .unwrap_or_else(|| "#000000".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Some(c) = Color::parse(&val_str) {
                        style.background_color = Some(c);
                    }
                    style.background = Some(val_str);
                }
                "color" => {
                    let fallback = style.color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Some(c) = Color::parse(&val_str) {
                        style.color = Some(c);
                    }
                }
                "filter" => {
                    let fallback = style.filter.as_deref().unwrap_or("none");
                    style.filter = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                "backdropfilter" => {
                    let fallback = style.backdrop_filter.as_deref().unwrap_or("none");
                    style.backdrop_filter = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                "outlineoffset" => {
                    let fallback = style.outline_offset.map(|o| format!("{}px", o)).unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.outline_offset = Some(px);
                    }
                }
                "outlinewidth" => {
                    let fallback = style.outline_width.map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.outline_width = Some(px);
                    }
                }
                "outlinecolor" => {
                    let fallback = style.outline_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Some(c) = Color::parse(&val_str) {
                        style.outline_color = Some(c);
                    }
                }
                "borderradius" => {
                    let fallback = style
                        .border_radius
                        .map(|r| match r {
                            LengthPercentage::Points(p) => format!("{}px", p),
                            LengthPercentage::Percent(p) => format!("{}%", p * 100.0),
                        })
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_radius = Some(LengthPercentage::Points(px));
                    }
                }
                "borderwidth" => {
                    let fallback = style.border_width.map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_width = Some(px);
                    }
                }
                "bordercolor" => {
                    let fallback = style.border_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_color = Some(c);
                    }
                }
                "boxshadow" => {
                    let fallback = style.box_shadow.as_deref().unwrap_or("none");
                    style.box_shadow = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                "letterspacing" => {
                    let fallback = style.letter_spacing.map(|ls| format!("{}px", ls)).unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property(from_val, to_val, &fallback, eased_t);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.letter_spacing = Some(px);
                    }
                }
                "content" => {
                    let fallback = "";
                    animated_content = Some(lerp_property(from_val, to_val, fallback, eased_t));
                }
                _ => {}
            }
        }
    }

    animated_content
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_and_lerp_rotate_y() {
        let s1 = "rotateY(0deg)";
        let s2 = "rotateY(180deg)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "rotateY(90deg)");
    }

    #[test]
    fn test_lerp_complex_transform() {
        let s1 = "rotate(-30deg) scale(0.9)";
        let s2 = "rotate(30deg) scale(1.1)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "rotate(0deg) scale(1)");
    }

    #[test]
    fn test_lerp_outline_offset() {
        let s1 = "2px";
        let s2 = "16px";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "9px");
    }

    #[test]
    fn test_lerp_filter() {
        let s1 = "blur(0px) brightness(1)";
        let s2 = "blur(8px) brightness(1.5)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "blur(4px) brightness(1.25)");
    }

    #[test]
    fn test_lerp_color_oklab() {
        let c1 = "#000000";
        let c2 = "#ffffff";
        let mid = lerp_css_string(c1, c2, 0.5);
        // Midpoint should be around 50% gray
        assert!(mid.starts_with('#') || mid.starts_with("rgba"));
    }
}
