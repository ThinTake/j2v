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

/// Normalized absolute SVG path command for SMIL `<path-data>` (`d`) morphing (§19.2.15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizedPathCmd {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    CurveTo(f64, f64, f64, f64, f64, f64),
    QuadTo(f64, f64, f64, f64),
    ArcTo {
        rx: f64,
        ry: f64,
        x_axis_rotation: f64,
        large_arc: bool,
        sweep: bool,
        x: f64,
        y: f64,
    },
    ClosePath,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmilValue {
    Number(f64),
    Length(f64, LengthUnit),
    /// sRGB channels in `0.0..=255.0` (unclamped during additive steps, clamped on emit).
    Color(f64, f64, f64),
    /// Degrees.
    Angle(f64),
    NumberList(Vec<f64>),
    Transform(TransformKind, Vec<f64>),
    PathData(Vec<NormalizedPathCmd>),
    Keyword(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueExpectedKind {
    Color,
    Length,
    Number,
    StopOffset,
    Angle,
    NumberList,
    Transform(TransformKind),
    PathData,
    Discrete,
}

pub fn classify_attribute(
    tag: &str,
    target_tag: &str,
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

    if attr_name == "offset" && target_tag == "stop" {
        return ValueExpectedKind::StopOffset;
    }

    match attr_name {
        "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color" => {
            ValueExpectedKind::Color
        }
        "d" => ValueExpectedKind::PathData,
        "stroke-dasharray" | "points" | "viewBox" | "kernelMatrix" | "tableValues" => {
            ValueExpectedKind::NumberList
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
        ValueExpectedKind::StopOffset => {
            if let Some(pct_str) = trimmed.strip_suffix('%') {
                if let Ok(p) = pct_str.trim().parse::<f64>() {
                    if p.is_finite() {
                        return SmilValue::Number((p / 100.0).clamp(0.0, 1.0));
                    }
                }
            } else if let Ok(n) = trimmed.parse::<f64>() {
                if n.is_finite() {
                    return SmilValue::Number(n.clamp(0.0, 1.0));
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
        ValueExpectedKind::NumberList => {
            if let Some(nums) = parse_number_list(trimmed) {
                SmilValue::NumberList(nums)
            } else {
                SmilValue::Keyword(trimmed.to_string())
            }
        }
        ValueExpectedKind::Transform(tk) => {
            if let Some(args) = parse_transform_args(trimmed, tk) {
                SmilValue::Transform(tk, args)
            } else {
                SmilValue::Keyword(trimmed.to_string())
            }
        }
        ValueExpectedKind::PathData => {
            if let Some(cmds) = parse_normalized_path(trimmed) {
                SmilValue::PathData(cmds)
            } else {
                SmilValue::Keyword(trimmed.to_string())
            }
        }
        ValueExpectedKind::Discrete => SmilValue::Keyword(trimmed.to_string()),
    }
}

pub fn parse_number_list(raw: &str) -> Option<Vec<f64>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let nums: Vec<f64> = trimmed
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| {
            let s = s.strip_suffix("px").unwrap_or(s);
            s.parse::<f64>().ok().filter(|v| v.is_finite())
        })
        .collect::<Option<Vec<f64>>>()?;
    (!nums.is_empty()).then_some(nums)
}

fn parse_transform_args(raw: &str, kind: TransformKind) -> Option<Vec<f64>> {
    let nums = parse_number_list(raw)?;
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

/// Parses an SVG `d` string into normalized absolute path commands (`M`, `L`, `C`, `Q`, `A`, `Z`).
pub fn parse_normalized_path(raw: &str) -> Option<Vec<NormalizedPathCmd>> {
    use svgtypes::{PathParser, PathSegment};

    let mut out = Vec::new();
    let mut cx = 0.0_f64;
    let mut cy = 0.0_f64;
    let mut sx = 0.0_f64;
    let mut sy = 0.0_f64;
    let mut last_cubic_ctrl: Option<(f64, f64)> = None;
    let mut last_quad_ctrl: Option<(f64, f64)> = None;

    for seg in PathParser::from(raw) {
        let seg = seg.ok()?;
        match seg {
            PathSegment::MoveTo { abs, x, y } => {
                let (nx, ny) = if abs { (x, y) } else { (cx + x, cy + y) };
                out.push(NormalizedPathCmd::MoveTo(nx, ny));
                cx = nx;
                cy = ny;
                sx = nx;
                sy = ny;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            PathSegment::LineTo { abs, x, y } => {
                let (nx, ny) = if abs { (x, y) } else { (cx + x, cy + y) };
                out.push(NormalizedPathCmd::LineTo(nx, ny));
                cx = nx;
                cy = ny;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            PathSegment::HorizontalLineTo { abs, x } => {
                let nx = if abs { x } else { cx + x };
                out.push(NormalizedPathCmd::LineTo(nx, cy));
                cx = nx;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            PathSegment::VerticalLineTo { abs, y } => {
                let ny = if abs { y } else { cy + y };
                out.push(NormalizedPathCmd::LineTo(cx, ny));
                cy = ny;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            PathSegment::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let (ax1, ay1, ax2, ay2, ax, ay) = if abs {
                    (x1, y1, x2, y2, x, y)
                } else {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                };
                out.push(NormalizedPathCmd::CurveTo(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_ctrl = Some((ax2, ay2));
                last_quad_ctrl = None;
                cx = ax;
                cy = ay;
            }
            PathSegment::SmoothCurveTo { abs, x2, y2, x, y } => {
                let (ax1, ay1) = match last_cubic_ctrl {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (ax2, ay2, ax, ay) = if abs {
                    (x2, y2, x, y)
                } else {
                    (cx + x2, cy + y2, cx + x, cy + y)
                };
                out.push(NormalizedPathCmd::CurveTo(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_ctrl = Some((ax2, ay2));
                last_quad_ctrl = None;
                cx = ax;
                cy = ay;
            }
            PathSegment::Quadratic { abs, x1, y1, x, y } => {
                let (ax1, ay1, ax, ay) = if abs {
                    (x1, y1, x, y)
                } else {
                    (cx + x1, cy + y1, cx + x, cy + y)
                };
                out.push(NormalizedPathCmd::QuadTo(ax1, ay1, ax, ay));
                last_quad_ctrl = Some((ax1, ay1));
                last_cubic_ctrl = None;
                cx = ax;
                cy = ay;
            }
            PathSegment::SmoothQuadratic { abs, x, y } => {
                let (ax1, ay1) = match last_quad_ctrl {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                let (ax, ay) = if abs { (x, y) } else { (cx + x, cy + y) };
                out.push(NormalizedPathCmd::QuadTo(ax1, ay1, ax, ay));
                last_quad_ctrl = Some((ax1, ay1));
                last_cubic_ctrl = None;
                cx = ax;
                cy = ay;
            }
            PathSegment::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let (ax, ay) = if abs { (x, y) } else { (cx + x, cy + y) };
                out.push(NormalizedPathCmd::ArcTo {
                    rx,
                    ry,
                    x_axis_rotation,
                    large_arc,
                    sweep,
                    x: ax,
                    y: ay,
                });
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                cx = ax;
                cy = ay;
            }
            PathSegment::ClosePath { .. } => {
                out.push(NormalizedPathCmd::ClosePath);
                cx = sx;
                cy = sy;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
        }
    }

    (!out.is_empty()).then_some(out)
}

fn path_cmds_match(a: &[NormalizedPathCmd], b: &[NormalizedPathCmd]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).all(|(ca, cb)| {
        std::mem::discriminant(ca) == std::mem::discriminant(cb)
    })
}

pub fn can_interpolate(a: &SmilValue, b: &SmilValue) -> bool {
    match (a, b) {
        (SmilValue::Number(_), SmilValue::Number(_)) => true,
        (SmilValue::Length(_, ua), SmilValue::Length(_, ub)) => {
            ua == ub || (ua.to_px(0.0).is_some() && ub.to_px(0.0).is_some())
        }
        (SmilValue::Color(..), SmilValue::Color(..)) => true,
        (SmilValue::Angle(_), SmilValue::Angle(_)) => true,
        (SmilValue::NumberList(la), SmilValue::NumberList(lb)) => {
            !la.is_empty() && la.len() == lb.len()
        }
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) => {
            ka == kb && !va.is_empty() && !vb.is_empty()
        }
        (SmilValue::PathData(pa), SmilValue::PathData(pb)) => path_cmds_match(pa, pb),
        _ => false,
    }
}

/// Scalar distance between two animatable values for `calcMode="paced"` (§19.2.7).
pub fn value_distance(a: &SmilValue, b: &SmilValue, linear_rgb: bool) -> f64 {
    match (a, b) {
        (SmilValue::Number(x), SmilValue::Number(y))
        | (SmilValue::Angle(x), SmilValue::Angle(y)) => (y - x).abs(),
        (SmilValue::Length(x, ux), SmilValue::Length(y, uy)) => {
            if ux == uy {
                (y - x).abs()
            } else if let (Some(px), Some(py)) = (ux.to_px(*x), uy.to_px(*y)) {
                (py - px).abs()
            } else {
                0.0
            }
        }
        (SmilValue::Color(r1, g1, b1), SmilValue::Color(r2, g2, b2)) => {
            if linear_rgb {
                let dr = srgb_to_linear(r2 / 255.0) - srgb_to_linear(r1 / 255.0);
                let dg = srgb_to_linear(g2 / 255.0) - srgb_to_linear(g1 / 255.0);
                let db = srgb_to_linear(b2 / 255.0) - srgb_to_linear(b1 / 255.0);
                (dr * dr + dg * dg + db * db).sqrt() * 255.0
            } else {
                let dr = r2 - r1;
                let dg = g2 - g1;
                let db = b2 - b1;
                (dr * dr + dg * dg + db * db).sqrt()
            }
        }
        (SmilValue::NumberList(la), SmilValue::NumberList(lb)) if la.len() == lb.len() => la
            .iter()
            .zip(lb.iter())
            .map(|(x, y)| {
                let d = y - x;
                d * d
            })
            .sum::<f64>()
            .sqrt(),
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) if ka == kb => {
            let (na, nb) = normalize_transform_pair(*ka, va, vb);
            na.iter()
                .zip(nb.iter())
                .map(|(x, y)| {
                    let d = y - x;
                    d * d
                })
                .sum::<f64>()
                .sqrt()
        }
        (SmilValue::PathData(pa), SmilValue::PathData(pb)) if path_cmds_match(pa, pb) => pa
            .iter()
            .zip(pb.iter())
            .map(|(ca, cb)| path_cmd_distance_sq(ca, cb))
            .sum::<f64>()
            .sqrt(),
        _ => 1.0,
    }
}

fn path_cmd_distance_sq(a: &NormalizedPathCmd, b: &NormalizedPathCmd) -> f64 {
    match (*a, *b) {
        (NormalizedPathCmd::MoveTo(x1, y1), NormalizedPathCmd::MoveTo(x2, y2))
        | (NormalizedPathCmd::LineTo(x1, y1), NormalizedPathCmd::LineTo(x2, y2)) => {
            (x2 - x1).powi(2) + (y2 - y1).powi(2)
        }
        (
            NormalizedPathCmd::QuadTo(ax1, ay1, ax, ay),
            NormalizedPathCmd::QuadTo(bx1, by1, bx, by),
        ) => {
            (bx1 - ax1).powi(2)
                + (by1 - ay1).powi(2)
                + (bx - ax).powi(2)
                + (by - ay).powi(2)
        }
        (
            NormalizedPathCmd::CurveTo(ax1, ay1, ax2, ay2, ax, ay),
            NormalizedPathCmd::CurveTo(bx1, by1, bx2, by2, bx, by),
        ) => {
            (bx1 - ax1).powi(2)
                + (by1 - ay1).powi(2)
                + (bx2 - ax2).powi(2)
                + (by2 - ay2).powi(2)
                + (bx - ax).powi(2)
                + (by - ay).powi(2)
        }
        (
            NormalizedPathCmd::ArcTo {
                rx: rx1,
                ry: ry1,
                x_axis_rotation: rot1,
                x: x1,
                y: y1,
                ..
            },
            NormalizedPathCmd::ArcTo {
                rx: rx2,
                ry: ry2,
                x_axis_rotation: rot2,
                x: x2,
                y: y2,
                ..
            },
        ) => {
            (rx2 - rx1).powi(2)
                + (ry2 - ry1).powi(2)
                + (rot2 - rot1).powi(2)
                + (x2 - x1).powi(2)
                + (y2 - y1).powi(2)
        }
        _ => 0.0,
    }
}

pub fn srgb_to_linear(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.0031308 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

pub fn interpolate_value(a: &SmilValue, b: &SmilValue, t: f64) -> SmilValue {
    interpolate_value_with_color_space(a, b, t, false)
}

pub fn interpolate_value_with_color_space(
    a: &SmilValue,
    b: &SmilValue,
    t: f64,
    linear_rgb: bool,
) -> SmilValue {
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
        // SVG 1.0 §19.2.13 / §19.2.15 specifies sRGB by default, or linearRGB when set.
        (SmilValue::Color(r1, g1, b1), SmilValue::Color(r2, g2, b2)) => {
            if linear_rgb {
                let lr = srgb_to_linear(r1 / 255.0)
                    + (srgb_to_linear(r2 / 255.0) - srgb_to_linear(r1 / 255.0)) * t;
                let lg = srgb_to_linear(g1 / 255.0)
                    + (srgb_to_linear(g2 / 255.0) - srgb_to_linear(g1 / 255.0)) * t;
                let lb = srgb_to_linear(b1 / 255.0)
                    + (srgb_to_linear(b2 / 255.0) - srgb_to_linear(b1 / 255.0)) * t;
                SmilValue::Color(
                    linear_to_srgb(lr) * 255.0,
                    linear_to_srgb(lg) * 255.0,
                    linear_to_srgb(lb) * 255.0,
                )
            } else {
                SmilValue::Color(r1 + (r2 - r1) * t, g1 + (g2 - g1) * t, b1 + (b2 - b1) * t)
            }
        }
        (SmilValue::Angle(x), SmilValue::Angle(y)) => SmilValue::Angle(x + (y - x) * t),
        (SmilValue::NumberList(la), SmilValue::NumberList(lb)) if la.len() == lb.len() => {
            let vals = la
                .iter()
                .zip(lb.iter())
                .map(|(x, y)| x + (y - x) * t)
                .collect();
            SmilValue::NumberList(vals)
        }
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) if ka == kb => {
            let (na, nb) = normalize_transform_pair(*ka, va, vb);
            let args = na
                .iter()
                .zip(nb.iter())
                .map(|(x, y)| x + (y - x) * t)
                .collect();
            SmilValue::Transform(*ka, args)
        }
        (SmilValue::PathData(pa), SmilValue::PathData(pb)) if path_cmds_match(pa, pb) => {
            let cmds = pa
                .iter()
                .zip(pb.iter())
                .map(|(ca, cb)| lerp_path_cmd(ca, cb, t))
                .collect();
            SmilValue::PathData(cmds)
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

fn lerp_path_cmd(a: &NormalizedPathCmd, b: &NormalizedPathCmd, t: f64) -> NormalizedPathCmd {
    match (*a, *b) {
        (NormalizedPathCmd::MoveTo(x1, y1), NormalizedPathCmd::MoveTo(x2, y2)) => {
            NormalizedPathCmd::MoveTo(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
        }
        (NormalizedPathCmd::LineTo(x1, y1), NormalizedPathCmd::LineTo(x2, y2)) => {
            NormalizedPathCmd::LineTo(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t)
        }
        (
            NormalizedPathCmd::CurveTo(ax1, ay1, ax2, ay2, ax, ay),
            NormalizedPathCmd::CurveTo(bx1, by1, bx2, by2, bx, by),
        ) => NormalizedPathCmd::CurveTo(
            ax1 + (bx1 - ax1) * t,
            ay1 + (by1 - ay1) * t,
            ax2 + (bx2 - ax2) * t,
            ay2 + (by2 - ay2) * t,
            ax + (bx - ax) * t,
            ay + (by - ay) * t,
        ),
        (
            NormalizedPathCmd::QuadTo(ax1, ay1, ax, ay),
            NormalizedPathCmd::QuadTo(bx1, by1, bx, by),
        ) => NormalizedPathCmd::QuadTo(
            ax1 + (bx1 - ax1) * t,
            ay1 + (by1 - ay1) * t,
            ax + (bx - ax) * t,
            ay + (by - ay) * t,
        ),
        (
            NormalizedPathCmd::ArcTo {
                rx: rx1,
                ry: ry1,
                x_axis_rotation: rot1,
                large_arc: la1,
                sweep: sw1,
                x: x1,
                y: y1,
            },
            NormalizedPathCmd::ArcTo {
                rx: rx2,
                ry: ry2,
                x_axis_rotation: rot2,
                large_arc: la2,
                sweep: sw2,
                x: x2,
                y: y2,
            },
        ) => NormalizedPathCmd::ArcTo {
            rx: (rx1 + (rx2 - rx1) * t).max(0.0),
            ry: (ry1 + (ry2 - ry1) * t).max(0.0),
            x_axis_rotation: rot1 + (rot2 - rot1) * t,
            large_arc: if t < 0.5 { la1 } else { la2 },
            sweep: if t < 0.5 { sw1 } else { sw2 },
            x: x1 + (x2 - x1) * t,
            y: y1 + (y2 - y1) * t,
        },
        (NormalizedPathCmd::ClosePath, NormalizedPathCmd::ClosePath) => {
            NormalizedPathCmd::ClosePath
        }
        _ => *a,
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
        (SmilValue::NumberList(la), SmilValue::NumberList(lb)) if la.len() == lb.len() => {
            Some(SmilValue::NumberList(
                la.iter().zip(lb.iter()).map(|(x, y)| x + y).collect(),
            ))
        }
        (SmilValue::Transform(ka, va), SmilValue::Transform(kb, vb)) if ka == kb => {
            let (na, nb) = normalize_transform_pair(*ka, va, vb);
            let args = na.iter().zip(nb.iter()).map(|(x, y)| x + y).collect();
            Some(SmilValue::Transform(*ka, args))
        }
        (SmilValue::PathData(pa), SmilValue::PathData(pb)) if path_cmds_match(pa, pb) => {
            let cmds = pa
                .iter()
                .zip(pb.iter())
                .map(|(ca, cb)| add_path_cmd(ca, cb))
                .collect();
            Some(SmilValue::PathData(cmds))
        }
        _ => None,
    }
}

fn add_path_cmd(a: &NormalizedPathCmd, b: &NormalizedPathCmd) -> NormalizedPathCmd {
    match (*a, *b) {
        (NormalizedPathCmd::MoveTo(x1, y1), NormalizedPathCmd::MoveTo(x2, y2)) => {
            NormalizedPathCmd::MoveTo(x1 + x2, y1 + y2)
        }
        (NormalizedPathCmd::LineTo(x1, y1), NormalizedPathCmd::LineTo(x2, y2)) => {
            NormalizedPathCmd::LineTo(x1 + x2, y1 + y2)
        }
        (
            NormalizedPathCmd::CurveTo(ax1, ay1, ax2, ay2, ax, ay),
            NormalizedPathCmd::CurveTo(bx1, by1, bx2, by2, bx, by),
        ) => NormalizedPathCmd::CurveTo(
            ax1 + bx1,
            ay1 + by1,
            ax2 + bx2,
            ay2 + by2,
            ax + bx,
            ay + by,
        ),
        (
            NormalizedPathCmd::QuadTo(ax1, ay1, ax, ay),
            NormalizedPathCmd::QuadTo(bx1, by1, bx, by),
        ) => NormalizedPathCmd::QuadTo(ax1 + bx1, ay1 + by1, ax + bx, ay + by),
        (
            NormalizedPathCmd::ArcTo {
                rx: rx1,
                ry: ry1,
                x_axis_rotation: rot1,
                large_arc,
                sweep,
                x: x1,
                y: y1,
            },
            NormalizedPathCmd::ArcTo {
                rx: rx2,
                ry: ry2,
                x_axis_rotation: rot2,
                x: x2,
                y: y2,
                ..
            },
        ) => NormalizedPathCmd::ArcTo {
            rx: rx1 + rx2,
            ry: ry1 + ry2,
            x_axis_rotation: rot1 + rot2,
            large_arc,
            sweep,
            x: x1 + x2,
            y: y1 + y2,
        },
        (NormalizedPathCmd::ClosePath, NormalizedPathCmd::ClosePath) => {
            NormalizedPathCmd::ClosePath
        }
        _ => *a,
    }
}

pub fn scale_value(v: &SmilValue, factor: f64) -> Option<SmilValue> {
    match v {
        SmilValue::Number(x) => Some(SmilValue::Number(x * factor)),
        SmilValue::Length(x, u) => Some(SmilValue::Length(x * factor, *u)),
        SmilValue::Color(r, g, b) => Some(SmilValue::Color(r * factor, g * factor, b * factor)),
        SmilValue::Angle(a) => Some(SmilValue::Angle(a * factor)),
        SmilValue::NumberList(xs) => {
            Some(SmilValue::NumberList(xs.iter().map(|x| x * factor).collect()))
        }
        SmilValue::Transform(k, args) => Some(SmilValue::Transform(
            *k,
            args.iter().map(|x| x * factor).collect(),
        )),
        SmilValue::PathData(cmds) => Some(SmilValue::PathData(
            cmds.iter().map(|c| scale_path_cmd(c, factor)).collect(),
        )),
        SmilValue::Keyword(_) => None,
    }
}

fn scale_path_cmd(c: &NormalizedPathCmd, f: f64) -> NormalizedPathCmd {
    match *c {
        NormalizedPathCmd::MoveTo(x, y) => NormalizedPathCmd::MoveTo(x * f, y * f),
        NormalizedPathCmd::LineTo(x, y) => NormalizedPathCmd::LineTo(x * f, y * f),
        NormalizedPathCmd::CurveTo(x1, y1, x2, y2, x, y) => {
            NormalizedPathCmd::CurveTo(x1 * f, y1 * f, x2 * f, y2 * f, x * f, y * f)
        }
        NormalizedPathCmd::QuadTo(x1, y1, x, y) => {
            NormalizedPathCmd::QuadTo(x1 * f, y1 * f, x * f, y * f)
        }
        NormalizedPathCmd::ArcTo {
            rx,
            ry,
            x_axis_rotation,
            large_arc,
            sweep,
            x,
            y,
        } => NormalizedPathCmd::ArcTo {
            rx: rx * f,
            ry: ry * f,
            x_axis_rotation: x_axis_rotation * f,
            large_arc,
            sweep,
            x: x * f,
            y: y * f,
        },
        NormalizedPathCmd::ClosePath => NormalizedPathCmd::ClosePath,
    }
}

pub fn zero_like(v: &SmilValue) -> Option<SmilValue> {
    match v {
        SmilValue::Number(_) => Some(SmilValue::Number(0.0)),
        SmilValue::Length(_, u) => Some(SmilValue::Length(0.0, *u)),
        SmilValue::Color(..) => Some(SmilValue::Color(0.0, 0.0, 0.0)),
        SmilValue::Angle(_) => Some(SmilValue::Angle(0.0)),
        SmilValue::NumberList(xs) => Some(SmilValue::NumberList(vec![0.0; xs.len()])),
        SmilValue::Transform(k, args) => Some(SmilValue::Transform(*k, vec![0.0; args.len()])),
        SmilValue::PathData(cmds) => Some(SmilValue::PathData(
            cmds.iter().map(|c| scale_path_cmd(c, 0.0)).collect(),
        )),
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
        SmilValue::NumberList(xs) => format_number_list(attr_name, xs),
        SmilValue::Transform(kind, args) => format_transform(*kind, args),
        SmilValue::PathData(cmds) => format_path_data(cmds),
        SmilValue::Keyword(s) => s.clone(),
    }
}

fn format_number_list(attr_name: &str, xs: &[f64]) -> String {
    let mut out = String::with_capacity(xs.len() * 6);
    for (i, &val) in xs.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let v = if attr_name == "stroke-dasharray" || (attr_name == "viewBox" && i >= 2) {
            val.max(0.0)
        } else {
            val
        };
        out.push_str(&format_f64(v));
    }
    out
}

fn format_path_data(cmds: &[NormalizedPathCmd]) -> String {
    let mut out = String::with_capacity(cmds.len() * 16);
    for (i, cmd) in cmds.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        match *cmd {
            NormalizedPathCmd::MoveTo(x, y) => {
                out.push_str(&format!("M {} {}", format_f64(x), format_f64(y)));
            }
            NormalizedPathCmd::LineTo(x, y) => {
                out.push_str(&format!("L {} {}", format_f64(x), format_f64(y)));
            }
            NormalizedPathCmd::CurveTo(x1, y1, x2, y2, x, y) => {
                out.push_str(&format!(
                    "C {} {} {} {} {} {}",
                    format_f64(x1),
                    format_f64(y1),
                    format_f64(x2),
                    format_f64(y2),
                    format_f64(x),
                    format_f64(y)
                ));
            }
            NormalizedPathCmd::QuadTo(x1, y1, x, y) => {
                out.push_str(&format!(
                    "Q {} {} {} {}",
                    format_f64(x1),
                    format_f64(y1),
                    format_f64(x),
                    format_f64(y)
                ));
            }
            NormalizedPathCmd::ArcTo {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                out.push_str(&format!(
                    "A {} {} {} {} {} {} {}",
                    format_f64(rx.max(0.0)),
                    format_f64(ry.max(0.0)),
                    format_f64(x_axis_rotation),
                    u8::from(large_arc),
                    u8::from(sweep),
                    format_f64(x),
                    format_f64(y)
                ));
            }
            NormalizedPathCmd::ClosePath => out.push('Z'),
        }
    }
    out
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

pub(crate) fn clamp_u8(v: f64) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    v.round().clamp(0.0, 255.0) as u8
}

pub(crate) fn clamp_attr_domain(attr_name: &str, v: f64) -> f64 {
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
