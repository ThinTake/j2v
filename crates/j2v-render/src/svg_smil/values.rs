use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthUnit {
    None,
    Px,
    Em,
    Ex,
    In,
    Cm,
    Mm,
    Pt,
    Pc,
    Percent,
}

impl From<svgtypes::LengthUnit> for LengthUnit {
    fn from(u: svgtypes::LengthUnit) -> Self {
        match u {
            svgtypes::LengthUnit::None => Self::None,
            svgtypes::LengthUnit::Px => Self::Px,
            svgtypes::LengthUnit::Em => Self::Em,
            svgtypes::LengthUnit::Ex => Self::Ex,
            svgtypes::LengthUnit::In => Self::In,
            svgtypes::LengthUnit::Cm => Self::Cm,
            svgtypes::LengthUnit::Mm => Self::Mm,
            svgtypes::LengthUnit::Pt => Self::Pt,
            svgtypes::LengthUnit::Pc => Self::Pc,
            svgtypes::LengthUnit::Percent => Self::Percent,
        }
    }
}

impl LengthUnit {
    pub fn as_suffix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Px => "px",
            Self::Em => "em",
            Self::Ex => "ex",
            Self::In => "in",
            Self::Cm => "cm",
            Self::Mm => "mm",
            Self::Pt => "pt",
            Self::Pc => "pc",
            Self::Percent => "%",
        }
    }

    /// Converts absolute CSS/SVG units to CSS px (96 DPI). Returns `None` for
    /// relative units (`em`, `ex`, `%`).
    pub fn to_px(self, val: f64) -> Option<f64> {
        match self {
            Self::None | Self::Px => Some(val),
            Self::In => Some(val * 96.0),
            Self::Cm => Some(val * 96.0 / 2.54),
            Self::Mm => Some(val * 96.0 / 25.4),
            Self::Pt => Some(val * 96.0 / 72.0),
            Self::Pc => Some(val * 16.0),
            Self::Em | Self::Ex | Self::Percent => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformKind {
    Translate,
    Scale,
    Rotate,
    SkewX,
    SkewY,
}

impl TransformKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "translate" => Some(Self::Translate),
            "scale" => Some(Self::Scale),
            "rotate" => Some(Self::Rotate),
            "skewX" => Some(Self::SkewX),
            "skewY" => Some(Self::SkewY),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmilValue {
    Number(f64),
    Length(f64, LengthUnit),
    /// sRGB channels in `0.0..=255.0` (unclamped during additive steps, clamped on emit).
    Color(f64, f64, f64),
    /// Degrees.
    Angle(f64),
    Transform(TransformKind, Vec<f64>),
    Keyword(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueExpectedKind {
    Color,
    Length,
    Number,
    Angle,
    Transform(TransformKind),
    Discrete,
}

pub fn classify_attribute(
    tag: &str,
    attr_name: &str,
    transform_type: Option<TransformKind>,
) -> ValueExpectedKind {
    if tag == "animateTransform" {
        return ValueExpectedKind::Transform(transform_type.unwrap_or(TransformKind::Translate));
    }
    if tag == "animateColor" {
        return ValueExpectedKind::Color;
    }
    if tag == "set" {
        return ValueExpectedKind::Discrete;
    }

    match attr_name {
        "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color" => {
            ValueExpectedKind::Color
        }
        "opacity"
        | "fill-opacity"
        | "stroke-opacity"
        | "stop-opacity"
        | "flood-opacity"
        | "stroke-miterlimit"
        | "pathLength"
        | "stdDeviation"
        | "scale"
        | "k1"
        | "k2"
        | "k3"
        | "k4"
        | "baseFrequency"
        | "numOctaves"
        | "dx"
        | "dy"
        | "azimuth"
        | "elevation"
        | "specularConstant"
        | "specularExponent"
        | "surfaceScale"
        | "diffuseConstant"
        | "intercept"
        | "slope"
        | "amplitude"
        | "exponent"
        | "offset" => ValueExpectedKind::Number,
        "x"
        | "y"
        | "width"
        | "height"
        | "cx"
        | "cy"
        | "r"
        | "rx"
        | "ry"
        | "x1"
        | "y1"
        | "x2"
        | "y2"
        | "fx"
        | "fy"
        | "stroke-width"
        | "stroke-dashoffset"
        | "font-size"
        | "letter-spacing"
        | "word-spacing"
        | "textLength"
        | "startOffset" => ValueExpectedKind::Length,
        "orient" => ValueExpectedKind::Angle,
        _ => ValueExpectedKind::Discrete,
    }
}

pub fn parse_value(raw: &str, kind: ValueExpectedKind) -> SmilValue {
    let trimmed = raw.trim();
    match kind {
        ValueExpectedKind::Color => {
            if let Ok(c) = svgtypes::Color::from_str(trimmed) {
                SmilValue::Color(c.red as f64, c.green as f64, c.blue as f64)
            } else {
                SmilValue::Keyword(trimmed.to_string())
            }
        }
        ValueExpectedKind::Length => {
            if let Ok(l) = svgtypes::Length::from_str(trimmed) {
                if l.number.is_finite() {
                    return SmilValue::Length(l.number, l.unit.into());
                }
            }
            SmilValue::Keyword(trimmed.to_string())
        }
        ValueExpectedKind::Number => {
            if let Ok(n) = trimmed.parse::<f64>() {
                if n.is_finite() {
                    return SmilValue::Number(n);
                }
            }
            SmilValue::Keyword(trimmed.to_string())
        }
        ValueExpectedKind::Angle => {
            if let Ok(a) = svgtypes::Angle::from_str(trimmed) {
                if a.number.is_finite() {
                    return SmilValue::Angle(a.to_degrees());
                }
            }
            SmilValue::Keyword(trimmed.to_string())
        }
        ValueExpectedKind::Transform(tk) => {
            if let Some(args) = parse_transform_args(trimmed, tk) {
                SmilValue::Transform(tk, args)
            } else {
                SmilValue::Keyword(trimmed.to_string())
            }
        }
        ValueExpectedKind::Discrete => SmilValue::Keyword(trimmed.to_string()),
    }
}

fn parse_transform_args(raw: &str, kind: TransformKind) -> Option<Vec<f64>> {
    let nums: Vec<f64> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<Vec<f64>>>()?;

    match kind {
        TransformKind::Translate => match nums.as_slice() {
            [tx] => Some(vec![*tx, 0.0]),
            [tx, ty] => Some(vec![*tx, *ty]),
            _ => None,
        },
        TransformKind::Scale => match nums.as_slice() {
            [sx] => Some(vec![*sx, *sx]),
            [sx, sy] => Some(vec![*sx, *sy]),
            _ => None,
        },
        TransformKind::Rotate => match nums.as_slice() {
            [a] => Some(vec![*a]),
            [a, cx, cy] => Some(vec![*a, *cx, *cy]),
            _ => None,
        },
        TransformKind::SkewX | TransformKind::SkewY => match nums.as_slice() {
            [a] => Some(vec![*a]),
            _ => None,
        },
    }
}

pub fn can_interpolate(a: &SmilValue, b: &SmilValue) -> bool {
    match (a, b) {
        (SmilValue::Number(_), SmilValue::Number(_)) => true,
        (SmilValue::Length(_, ua), SmilValue::Length(_, ub)) => {
            ua == ub || (ua.to_px(0.0).is_some() && ub.to_px(0.0).is_some())
        }
        (SmilValue::Color(..), SmilValue::Color(..)) => true,
        (SmilValue::Angle(_), SmilValue::Angle(_)) => true,
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) => {
            ka == kb && !va.is_empty() && !vb.is_empty()
        }
        _ => false,
    }
}

pub fn interpolate_value(a: &SmilValue, b: &SmilValue, t: f64) -> SmilValue {
    let t = t.clamp(0.0, 1.0);
    match (a, b) {
        (SmilValue::Number(x), SmilValue::Number(y)) => SmilValue::Number(x + (y - x) * t),
        (SmilValue::Length(x, ux), SmilValue::Length(y, uy)) => {
            if ux == uy {
                SmilValue::Length(x + (y - x) * t, *ux)
            } else if let (Some(px_x), Some(px_y)) = (ux.to_px(*x), uy.to_px(*y)) {
                SmilValue::Length(px_x + (px_y - px_x) * t, LengthUnit::Px)
            } else if t < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
        // SVG 1.0 §19.2.13 / §19.2.15 specifies sRGB channel interpolation.
        (SmilValue::Color(r1, g1, b1), SmilValue::Color(r2, g2, b2)) => SmilValue::Color(
            r1 + (r2 - r1) * t,
            g1 + (g2 - g1) * t,
            b1 + (b2 - b1) * t,
        ),
        (SmilValue::Angle(x), SmilValue::Angle(y)) => SmilValue::Angle(x + (y - x) * t),
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) if ka == kb => {
            let (na, nb) = normalize_transform_pair(*ka, va, vb);
            let args = na
                .iter()
                .zip(nb.iter())
                .map(|(x, y)| x + (y - x) * t)
                .collect();
            SmilValue::Transform(*ka, args)
        }
        _ => {
            if t < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
    }
}

fn normalize_transform_pair(
    kind: TransformKind,
    va: &[f64],
    vb: &[f64],
) -> (Vec<f64>, Vec<f64>) {
    if kind == TransformKind::Rotate && va.len() != vb.len() {
        let pad = |v: &[f64]| -> Vec<f64> {
            match v {
                [a] => vec![*a, 0.0, 0.0],
                [a, cx, cy] => vec![*a, *cx, *cy],
                _ => v.to_vec(),
            }
        };
        return (pad(va), pad(vb));
    }
    (va.to_vec(), vb.to_vec())
}

pub fn add_values(base: &SmilValue, delta: &SmilValue) -> Option<SmilValue> {
    match (base, delta) {
        (SmilValue::Number(x), SmilValue::Number(y)) => Some(SmilValue::Number(x + y)),
        (SmilValue::Length(x, ux), SmilValue::Length(y, uy)) => {
            if ux == uy {
                Some(SmilValue::Length(x + y, *ux))
            } else if let (Some(px_x), Some(px_y)) = (ux.to_px(*x), uy.to_px(*y)) {
                Some(SmilValue::Length(px_x + px_y, LengthUnit::Px))
            } else {
                None
            }
        }
        (SmilValue::Color(r1, g1, b1), SmilValue::Color(r2, g2, b2)) => {
            Some(SmilValue::Color(r1 + r2, g1 + g2, b1 + b2))
        }
        (SmilValue::Angle(x), SmilValue::Angle(y)) => Some(SmilValue::Angle(x + y)),
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) if ka == kb => {
            let (na, nb) = normalize_transform_pair(*ka, va, vb);
            let args = na.iter().zip(nb.iter()).map(|(x, y)| x + y).collect();
            Some(SmilValue::Transform(*ka, args))
        }
        _ => None,
    }
}

pub fn zero_like(v: &SmilValue) -> Option<SmilValue> {
    match v {
        SmilValue::Number(_) => Some(SmilValue::Number(0.0)),
        SmilValue::Length(_, u) => Some(SmilValue::Length(0.0, *u)),
        SmilValue::Color(..) => Some(SmilValue::Color(0.0, 0.0, 0.0)),
        SmilValue::Angle(_) => Some(SmilValue::Angle(0.0)),
        SmilValue::Transform(k, args) => Some(SmilValue::Transform(*k, vec![0.0; args.len()])),
        SmilValue::Keyword(_) => None,
    }
}

pub fn format_value(attr_name: &str, val: &SmilValue) -> String {
    match val {
        SmilValue::Number(n) => format_f64(clamp_attr_domain(attr_name, *n)),
        SmilValue::Length(n, u) => {
            let clamped = clamp_attr_domain(attr_name, *n);
            let num = format_f64(clamped);
            let suffix = u.as_suffix();
            if suffix.is_empty() {
                num
            } else {
                format!("{}{}", num, suffix)
            }
        }
        SmilValue::Color(r, g, b) => {
            let rc = clamp_u8(*r);
            let gc = clamp_u8(*g);
            let bc = clamp_u8(*b);
            format!("#{:02x}{:02x}{:02x}", rc, gc, bc)
        }
        SmilValue::Angle(deg) => format_f64(*deg),
        SmilValue::Transform(kind, args) => format_transform(*kind, args),
        SmilValue::Keyword(s) => s.clone(),
    }
}

fn format_transform(kind: TransformKind, args: &[f64]) -> String {
    match kind {
        TransformKind::Translate => {
            let tx = args.first().copied().unwrap_or(0.0);
            let ty = args.get(1).copied().unwrap_or(0.0);
            format!("translate({}, {})", format_f64(tx), format_f64(ty))
        }
        TransformKind::Scale => {
            let sx = args.first().copied().unwrap_or(1.0);
            let sy = args.get(1).copied().unwrap_or(sx);
            format!("scale({}, {})", format_f64(sx), format_f64(sy))
        }
        TransformKind::Rotate => {
            let a = args.first().copied().unwrap_or(0.0);
            if args.len() >= 3 {
                format!(
                    "rotate({}, {}, {})",
                    format_f64(a),
                    format_f64(args[1]),
                    format_f64(args[2])
                )
            } else {
                format!("rotate({})", format_f64(a))
            }
        }
        TransformKind::SkewX => {
            let a = args.first().copied().unwrap_or(0.0);
            format!("skewX({})", format_f64(a))
        }
        TransformKind::SkewY => {
            let a = args.first().copied().unwrap_or(0.0);
            format!("skewY({})", format_f64(a))
        }
    }
}

fn clamp_u8(v: f64) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    v.round().clamp(0.0, 255.0) as u8
}

fn clamp_attr_domain(attr_name: &str, v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    match attr_name {
        "opacity" | "fill-opacity" | "stroke-opacity" | "stop-opacity" | "flood-opacity" => {
            v.clamp(0.0, 1.0)
        }
        "width" | "height" | "r" | "rx" | "ry" | "stroke-width" | "font-size" | "pathLength"
        | "stdDeviation" => v.max(0.0),
        "stroke-miterlimit" => v.max(1.0),
        _ => v,
    }
}

pub fn format_f64(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 1_000_000.0).round() / 1_000_000.0;
    let clean = if rounded == 0.0 { 0.0 } else { rounded };
    if (clean - clean.round()).abs() < 1e-9 {
        return format!("{}", clean.round() as i64);
    }
    let s = format!("{:.6}", clean);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}
