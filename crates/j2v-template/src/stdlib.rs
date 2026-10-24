//! J2V Rhai standard library.
//!
//! Deterministic, pure helper functions available to every template script,
//! `{{ ... }}` expression, and `onFrame` hook:
//! number/currency formatting, math + procedural motion, easing curves with
//! parity to `j2v-animation`, and small color utilities.
//!
//! All numeric parameters accept Rhai `Dynamic` and coerce (`INT` -> `FLOAT`,
//! numeric strings -> numbers): JSON-authored values arrive as integers, so
//! `format_currency(row.score, "$", 0)` works whether `score` is `1200` or
//! `1200.5`.

use rhai::{Dynamic, Engine, ImmutableString};

/// Registers every J2V stdlib function on `engine`.
pub fn register_stdlib(engine: &mut Engine) {
    // ---- formatting ----
    engine.register_fn("format_number", format_number);
    engine.register_fn("format_currency", format_currency);
    engine.register_fn("format_compact", format_compact);
    engine.register_fn("format_percent", format_percent);
    engine.register_fn("format_timer", format_timer);
    engine.register_fn("pad_start", pad_start);

    // ---- math ----
    // `round(x)` is built-in (1 arg); this 2-arg overload rounds to decimals.
    engine.register_fn("round", round_to);
    engine.register_fn("lerp", lerp);
    engine.register_fn("clamp", clamp_num);
    engine.register_fn("remap", remap);
    engine.register_fn("smoothstep", smoothstep);
    engine.register_fn("spring", spring);
    engine.register_fn("noise1d", noise1d);
    engine.register_fn("noise2d", noise2d);
    engine.register_fn("rand01", rand01);

    // ---- easing (parity with j2v-animation presets) ----
    engine.register_fn("ease_in", ease_in);
    engine.register_fn("ease_out", ease_out);
    engine.register_fn("ease_in_out", ease_in_out);
    engine.register_fn("ease_out_cubic", ease_out_cubic);
    engine.register_fn("ease_out_back", ease_out_back);
    engine.register_fn("ease_out_elastic", ease_out_elastic);
    engine.register_fn("ease_out_bounce", ease_out_bounce);
    engine.register_fn("cubic_bezier", cubic_bezier);

    // ---- color ----
    engine.register_fn("rgba", rgba);
    engine.register_fn("mix_color", mix_color);
    engine.register_fn("lighten", lighten);
    engine.register_fn("darken", darken);

    // ---- maps ----
    // `get(obj, key, default)`: missing keys (and `()`) yield `default`
    // instead of erroring in `if` conditions.
    engine.register_fn("get", map_get);
}

// ---------------------------------------------------------------------------
// Dynamic coercions (JSON ints arrive as Rhai INT)
// ---------------------------------------------------------------------------

fn num(v: Dynamic) -> f64 {
    if let Ok(f) = v.as_float() {
        return f;
    }
    if let Ok(i) = v.as_int() {
        return i as f64;
    }
    if let Some(s) = v.clone().try_cast::<ImmutableString>() {
        if let Ok(f) = s.trim().parse::<f64>() {
            return f;
        }
    }
    0.0
}

fn int(v: Dynamic) -> i64 {
    if let Ok(i) = v.as_int() {
        return i;
    }
    if let Ok(f) = v.as_float() {
        return f.round() as i64;
    }
    if let Some(s) = v.clone().try_cast::<ImmutableString>() {
        if let Ok(i) = s.trim().parse::<i64>() {
            return i;
        }
    }
    0
}

fn text(v: Dynamic) -> String {
    if let Some(s) = v.clone().try_cast::<ImmutableString>() {
        return s.to_string();
    }
    if let Ok(i) = v.as_int() {
        return i.to_string();
    }
    if let Ok(f) = v.as_float() {
        return format_trimmed(f);
    }
    if let Ok(b) = v.as_bool() {
        return b.to_string();
    }
    String::new()
}

/// Compact float formatting (no trailing zeros).
fn format_trimmed(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    if (v.fract()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.4}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

/// JS `Number.toFixed`-style rounding (round half up).
fn js_to_fixed(value: f64, decimals: i64) -> String {
    let decimals = decimals.clamp(0, 10) as usize;
    let factor = 10f64.powi(decimals as i32);
    let rounded = ((value * factor) + 0.5).floor() / factor;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{:.d$}", rounded, d = decimals)
}

fn insert_thousand_seps(int_part: &str, sep: &str) -> String {
    if sep.is_empty() || int_part.len() <= 3 {
        return int_part.to_string();
    }
    let mut out = String::with_capacity(int_part.len() + int_part.len() / 3);
    let mut count = 0;
    for c in int_part.chars().rev() {
        if count == 3 {
            out.push_str(sep);
            count = 0;
        }
        out.push(c);
        count += 1;
    }
    out.chars().rev().collect()
}

fn grouped(value: f64, decimals: i64) -> String {
    let fixed = js_to_fixed(value.abs(), decimals);
    match fixed.split_once('.') {
        Some((i, d)) => {
            if decimals > 0 {
                format!("{}.{}", insert_thousand_seps(i, ","), d)
            } else {
                insert_thousand_seps(i, ",")
            }
        }
        None => insert_thousand_seps(&fixed, ","),
    }
}

fn format_number(value: Dynamic, decimals: Dynamic) -> String {
    let value = num(value);
    let decimals = int(decimals);
    let sign = if value < 0.0 { "-" } else { "" };
    format!("{}{}", sign, grouped(value, decimals))
}

fn format_currency(value: Dynamic, symbol: Dynamic, decimals: Dynamic) -> String {
    let value = num(value);
    let decimals = int(decimals);
    let sign = if value < 0.0 { "-" } else { "" };
    format!("{}{}{}", text(symbol), sign, grouped(value, decimals))
}

fn format_compact(value: Dynamic, decimals: Dynamic) -> String {
    let value = num(value);
    let decimals = int(decimals).max(0);
    let abs = value.abs();
    let sign = if value < 0.0 { "-" } else { "" };
    let body = if abs >= 1_000_000_000.0 {
        format!("{}B", js_to_fixed(abs / 1_000_000_000.0, decimals))
    } else if abs >= 1_000_000.0 {
        format!("{}M", js_to_fixed(abs / 1_000_000.0, decimals))
    } else if abs >= 1_000.0 {
        format!("{}k", js_to_fixed(abs / 1_000.0, decimals))
    } else {
        js_to_fixed(abs, decimals)
    };
    format!("{}{}", sign, body)
}

fn format_percent(value: Dynamic, decimals: Dynamic) -> String {
    format!("{}%", js_to_fixed(num(value), int(decimals)))
}

fn format_timer(seconds: Dynamic) -> String {
    let total = num(seconds).floor().max(0.0) as i64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, minutes, secs)
    } else {
        format!("{:02}:{:02}", minutes, secs)
    }
}

fn pad_start(value: Dynamic, len: Dynamic, pad: Dynamic) -> String {
    let mut s = text(value);
    let pad = text(pad);
    let pad = if pad.is_empty() { " ".to_string() } else { pad };
    let target = int(len).max(0) as usize;
    while s.chars().count() < target {
        s = format!("{}{}", pad, s);
    }
    s
}

// ---------------------------------------------------------------------------
// Math
// ---------------------------------------------------------------------------

fn round_to(value: Dynamic, decimals: Dynamic) -> f64 {
    let factor = 10f64.powi(int(decimals).clamp(0, 10) as i32);
    ((num(value) * factor) + 0.5).floor() / factor
}

fn lerp(a: Dynamic, b: Dynamic, t: Dynamic) -> f64 {
    let (a, b) = (num(a), num(b));
    a + (b - a) * num(t).clamp(0.0, 1.0)
}

fn clamp_num(v: Dynamic, lo: Dynamic, hi: Dynamic) -> f64 {
    let (lo, hi) = (num(lo), num(hi));
    num(v).clamp(lo.min(hi), lo.max(hi))
}

fn remap(v: Dynamic, in_min: Dynamic, in_max: Dynamic, out_min: Dynamic, out_max: Dynamic) -> f64 {
    let (v, in_min, in_max, out_min, out_max) =
        (num(v), num(in_min), num(in_max), num(out_min), num(out_max));
    if (in_max - in_min).abs() < f64::EPSILON {
        return out_min;
    }
    out_min + (v - in_min) / (in_max - in_min) * (out_max - out_min)
}

fn smoothstep(edge0: Dynamic, edge1: Dynamic, x: Dynamic) -> f64 {
    let (edge0, edge1, x) = (num(edge0), num(edge1), num(x));
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Analytical damped harmonic oscillator step response (`0.0 -> 1.0` with
/// overshoot for under-damped configs). Stateless: `t` is normalized `0..1`.
fn spring(t: Dynamic, stiffness: Dynamic, damping: Dynamic, mass: Dynamic) -> f64 {
    let t = num(t).clamp(0.0, 1.0);
    let m = num(mass).max(0.001);
    let k = num(stiffness).max(0.001);
    let c = num(damping).max(0.0);
    let omega = (k / m).sqrt();
    let zeta = c / (2.0 * (k * m).sqrt());
    if zeta >= 1.0 {
        1.0 - (-omega * t).exp()
    } else {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let envelope = (-zeta * omega * t).exp();
        1.0 - envelope * (zeta * omega / wd * (wd * t).sin() + (wd * t).cos())
    }
}

/// Deterministic 1D value noise in `[-1, 1]` (hash-based, no tables).
fn noise1d(x: Dynamic, seed: Dynamic) -> f64 {
    let (x, seed) = (num(x), int(seed));
    let xi = x.floor() as i64;
    let xf = x - x.floor();
    let h = |n: i64| {
        let mut z = n.wrapping_add(seed.wrapping_mul(0x9E3779B97F4A7C15u64 as i64));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9u64 as i64);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EBu64 as i64);
        ((z ^ (z >> 31)) as u64 as f64) / (u64::MAX as f64) * 2.0 - 1.0
    };
    let u = xf * xf * (3.0 - 2.0 * xf);
    h(xi) * (1.0 - u) + h(xi + 1) * u
}

/// Deterministic 2D value noise in `[-1, 1]`.
fn noise2d(x: Dynamic, y: Dynamic, seed: Dynamic) -> f64 {
    let (x, y, seed) = (num(x), num(y), int(seed));
    let xi = x.floor() as i64;
    let yi = y.floor() as i64;
    let xf = x - x.floor();
    let yf = y - y.floor();
    let h = |nx: i64, ny: i64| {
        let mut z = nx
            .wrapping_mul(0x8DA6B343)
            .wrapping_add(yi.wrapping_add(ny).wrapping_mul(0xD8163841))
            .wrapping_add(seed.wrapping_mul(0x9E3779B9));
        z = (z ^ (z >> 15)).wrapping_mul(0x85EBCA6B as i64);
        z = (z ^ (z >> 13)).wrapping_mul(0xC2B2AE35 as i64);
        ((z ^ (z >> 16)) as u32 as f64) / (u32::MAX as f64) * 2.0 - 1.0
    };
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    h(xi, yi) * (1.0 - u) * (1.0 - v)
        + h(xi + 1, yi) * u * (1.0 - v)
        + h(xi, yi + 1) * (1.0 - u) * v
        + h(xi + 1, yi + 1) * u * v
}

/// Deterministic pseudo-random `0.0..1.0` from `(seed, index)`.
fn rand01(seed: Dynamic, idx: Dynamic) -> f64 {
    let (seed, idx) = (int(seed), int(idx));
    let mut z = seed
        .wrapping_mul(0x9E3779B97F4A7C15u64 as i64)
        .wrapping_add(idx.wrapping_mul(0xBF58476D1CE4E5B9u64 as i64));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9u64 as i64);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EBu64 as i64);
    ((z ^ (z >> 31)) as u64 as f64) / (u64::MAX as f64)
}

// ---------------------------------------------------------------------------
// Easing
// ---------------------------------------------------------------------------

fn ease_in(t: Dynamic) -> f64 {
    num(t).clamp(0.0, 1.0).powi(2)
}
fn ease_out(t: Dynamic) -> f64 {
    let t = num(t).clamp(0.0, 1.0);
    t * (2.0 - t)
}
fn ease_in_out(t: Dynamic) -> f64 {
    let t = num(t).clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        -1.0 + (4.0 - 2.0 * t) * t
    }
}
fn ease_out_cubic(t: Dynamic) -> f64 {
    let u = num(t).clamp(0.0, 1.0) - 1.0;
    u * u * u + 1.0
}
fn ease_out_back(t: Dynamic) -> f64 {
    let s = 1.70158;
    let u = num(t).clamp(0.0, 1.0) - 1.0;
    u * u * ((s + 1.0) * u + s) + 1.0
}
fn ease_out_elastic(t: Dynamic) -> f64 {
    let t = num(t).clamp(0.0, 1.0);
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        2.0f64.powf(-10.0 * t) * (((t - 0.075) * 2.0 * std::f64::consts::PI) / 0.3).sin() + 1.0
    }
}
fn bounce_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let u = t - 1.5 / d1;
        n1 * u * u + 0.75
    } else if t < 2.5 / d1 {
        let u = t - 2.25 / d1;
        n1 * u * u + 0.9375
    } else {
        let u = t - 2.625 / d1;
        n1 * u * u + 0.984375
    }
}
fn ease_out_bounce(t: Dynamic) -> f64 {
    bounce_out(num(t))
}
fn cubic_bezier(x1: Dynamic, y1: Dynamic, x2: Dynamic, y2: Dynamic, x: Dynamic) -> f64 {
    let (x1, y1, x2, y2, xv) = (num(x1), num(y1), num(x2), num(y2), num(x));
    let mut t = xv.clamp(0.0, 1.0);
    for _ in 0..6 {
        let cx = 3.0 * (1.0 - t).powi(2) * t * x1 + 3.0 * (1.0 - t) * t.powi(2) * x2 + t.powi(3);
        let dx = 3.0 * (1.0 - t).powi(2) * x1 + 6.0 * (1.0 - t) * t * (x2 - x1)
            + 3.0 * t.powi(2) * (1.0 - x2);
        if dx.abs() < 1e-6 {
            break;
        }
        t = (t - (cx - xv) / dx).clamp(0.0, 1.0);
    }
    3.0 * (1.0 - t).powi(2) * t * y1 + 3.0 * (1.0 - t) * t.powi(2) * y2 + t.powi(3)
}

// ---------------------------------------------------------------------------
// Color
// ---------------------------------------------------------------------------

fn parse_hex(hex: &str) -> Option<(f64, f64, f64)> {
    let h = hex.trim().trim_start_matches('#');
    let (r, g, b) = match h.len() {
        3 => {
            let c: Vec<char> = h.chars().collect();
            (
                u8::from_str_radix(&format!("{}{}", c[0], c[0]), 16).ok()?,
                u8::from_str_radix(&format!("{}{}", c[1], c[1]), 16).ok()?,
                u8::from_str_radix(&format!("{}{}", c[2], c[2]), 16).ok()?,
            )
        }
        6 => (
            u8::from_str_radix(&h[0..2], 16).ok()?,
            u8::from_str_radix(&h[2..4], 16).ok()?,
            u8::from_str_radix(&h[4..6], 16).ok()?,
        ),
        _ => return None,
    };
    Some((r as f64, g as f64, b as f64))
}

fn rgba(hex: Dynamic, alpha: Dynamic) -> String {
    match parse_hex(&text(hex)) {
        Some((r, g, b)) => format!(
            "rgba({}, {}, {}, {})",
            r as i64,
            g as i64,
            b as i64,
            num(alpha).clamp(0.0, 1.0)
        ),
        None => format!("rgba(0, 0, 0, {})", num(alpha).clamp(0.0, 1.0)),
    }
}

fn mix_color(a: Dynamic, b: Dynamic, t: Dynamic) -> String {
    let (a, b) = (text(a), text(b));
    let t = num(t).clamp(0.0, 1.0);
    match (parse_hex(&a), parse_hex(&b)) {
        (Some((r1, g1, b1)), Some((r2, g2, b2))) => {
            let r = (r1 + (r2 - r1) * t).round() as i64;
            let g = (g1 + (g2 - g1) * t).round() as i64;
            let bl = (b1 + (b2 - b1) * t).round() as i64;
            format!("#{:02x}{:02x}{:02x}", r, g, bl)
        }
        _ => b,
    }
}

fn lighten(hex: Dynamic, amount: Dynamic) -> String {
    let hex = text(hex);
    match parse_hex(&hex) {
        Some((r, g, b)) => {
            let t = num(amount).clamp(0.0, 1.0);
            let r = (r + (255.0 - r) * t).round() as i64;
            let g = (g + (255.0 - g) * t).round() as i64;
            let bl = (b + (255.0 - b) * t).round() as i64;
            format!("#{:02x}{:02x}{:02x}", r, g, bl)
        }
        None => hex,
    }
}

fn darken(hex: Dynamic, amount: Dynamic) -> String {
    let hex = text(hex);
    match parse_hex(&hex) {
        Some((r, g, b)) => {
            let t = (1.0 - num(amount).clamp(0.0, 1.0)).max(0.0);
            let r = (r * t).round() as i64;
            let g = (g * t).round() as i64;
            let bl = (b * t).round() as i64;
            format!("#{:02x}{:02x}{:02x}", r, g, bl)
        }
        None => hex,
    }
}

// ---------------------------------------------------------------------------
// Maps
// ---------------------------------------------------------------------------

/// `get(obj, key, default)`: missing keys (or explicit `()`) yield
/// `default` instead of tripping `if` conditions with a type error.
/// `obj` may be a map or `()` (missing altogether).
fn map_get(obj: Dynamic, key: Dynamic, default: Dynamic) -> Dynamic {
    let k = text(key);
    if obj.is_unit() {
        return default;
    }
    if let Some(map) = obj.clone().try_cast::<rhai::Map>() {
        if let Some(v) = map.get(k.as_str()) {
            if !v.is_unit() {
                return v.clone();
            }
        }
        return default;
    }
    default
}
