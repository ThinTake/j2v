use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A CSS relative unit that must be resolved against a computed-style context
/// before layout or rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeUnit {
    Em,
    Rem,
    Vh,
    Vw,
    Vmin,
    Vmax,
}

impl RelativeUnit {
    pub fn suffix(self) -> &'static str {
        match self {
            RelativeUnit::Em => "em",
            RelativeUnit::Rem => "rem",
            RelativeUnit::Vh => "vh",
            RelativeUnit::Vw => "vw",
            RelativeUnit::Vmin => "vmin",
            RelativeUnit::Vmax => "vmax",
        }
    }
}

/// A numeric value paired with an unresolved relative unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeLength {
    pub value: f32,
    pub unit: RelativeUnit,
}

impl RelativeLength {
    pub fn new(value: f32, unit: RelativeUnit) -> Self {
        Self { value, unit }
    }
}

impl fmt::Display for RelativeLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit.suffix())
    }
}

/// Parses one CSS length token. Percentages are returned as a fraction
/// (0.5 for `"50%"`); relative units are retained until the computed-style
/// pass resolves them.
pub fn parse_length_token(token: &str) -> Result<LengthPercentage, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("empty length value".to_string());
    }
    if token.starts_with("${") || (token.starts_with('$') && token.len() > 1) {
        return Ok(LengthPercentage::Points(0.0));
    }
    if let Some(number) = token.strip_suffix('%') {
        let pct = number
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Invalid percentage: '{}'", token))?
            / 100.0;
        return Ok(LengthPercentage::Percent(pct));
    }

    let lower = token.to_ascii_lowercase();
    // Check longer/more specific suffixes first: `rem` ends with `em`.
    const RELATIVE_UNITS: [(RelativeUnit, &str); 6] = [
        (RelativeUnit::Rem, "rem"),
        (RelativeUnit::Vmin, "vmin"),
        (RelativeUnit::Vmax, "vmax"),
        (RelativeUnit::Em, "em"),
        (RelativeUnit::Vh, "vh"),
        (RelativeUnit::Vw, "vw"),
    ];
    for (unit, suffix) in RELATIVE_UNITS {
        if let Some(number) = lower.strip_suffix(suffix) {
            let value = token[..number.len()]
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("Invalid length: '{}'", token))?;
            return Ok(LengthPercentage::Relative(RelativeLength::new(value, unit)));
        }
    }

    if let Some(number) = lower.strip_suffix("px") {
        let pts = token[..number.len()]
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Invalid length: '{}'", token))?;
        return Ok(LengthPercentage::Points(pts));
    }
    if let Ok(pts) = token.parse::<f32>() {
        return Ok(LengthPercentage::Points(pts));
    }

    Err(format!(
        "Invalid length: '{}' — use px, %, em, rem, vh, vw, vmin, vmax, or a plain number (ch/ex/pt/pc/cm/mm/in are not supported)",
        token
    ))
}

/// CSS Length that can be points (px), percentage, an unresolved relative
/// unit, or auto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthPercentageAuto {
    Auto,
    Points(f32),
    Percent(f32), // 0.0 to 1.0 (e.g. 50% = 0.5)
    Relative(RelativeLength),
}

impl Serialize for LengthPercentageAuto {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LengthPercentageAuto::Auto => serializer.serialize_str("auto"),
            LengthPercentageAuto::Points(pts) => serializer.serialize_f32(*pts),
            LengthPercentageAuto::Percent(pct) => {
                serializer.serialize_str(&format!("{}%", pct * 100.0))
            }
            LengthPercentageAuto::Relative(rel) => {
                serializer.serialize_str(&rel.to_string())
            }
        }
    }
}

impl<'de> Deserialize<'de> for LengthPercentageAuto {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Number(num) => {
                Ok(LengthPercentageAuto::Points(num.as_f64().unwrap() as f32))
            }
            serde_json::Value::String(s) => {
                let trimmed = s.trim();
                let token = trimmed.split_whitespace().next().unwrap_or(trimmed);
                if token.eq_ignore_ascii_case("auto") {
                    return Ok(LengthPercentageAuto::Auto);
                }
                parse_length_token(token)
                    .map(|lp| match lp {
                        LengthPercentage::Points(pts) => LengthPercentageAuto::Points(pts),
                        LengthPercentage::Percent(pct) => LengthPercentageAuto::Percent(pct),
                        LengthPercentage::Relative(rel) => LengthPercentageAuto::Relative(rel),
                    })
                    .map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("Expected number or string for length")),
        }
    }
}

/// CSS Length that can be points (px), percentage, or an unresolved relative
/// unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthPercentage {
    Points(f32),
    Percent(f32), // 0.0 to 1.0
    Relative(RelativeLength),
}

impl Serialize for LengthPercentage {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LengthPercentage::Points(pts) => serializer.serialize_f32(*pts),
            LengthPercentage::Percent(pct) => {
                serializer.serialize_str(&format!("{}%", pct * 100.0))
            }
            LengthPercentage::Relative(rel) => {
                serializer.serialize_str(&rel.to_string())
            }
        }
    }
}

impl<'de> Deserialize<'de> for LengthPercentage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Number(num) => {
                Ok(LengthPercentage::Points(num.as_f64().unwrap() as f32))
            }
            serde_json::Value::String(s) => {
                let trimmed = s.trim();
                let token = trimmed.split_whitespace().next().unwrap_or(trimmed);
                parse_length_token(token).map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("Expected number or string for length")),
        }
    }
}

impl LengthPercentage {
    /// Returns the numeric value for already-computed lengths. Relative units
    /// must be resolved by the computed-style pass first; they fall back to
    /// zero (with a debug assertion) if they leak through.
    #[inline]
    pub fn to_px(&self) -> f32 {
        match self {
            LengthPercentage::Points(pts) => *pts,
            LengthPercentage::Percent(pct) => *pct,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
        }
    }

    #[inline]
    pub fn to_points(&self, percent_base: f32) -> f32 {
        match self {
            LengthPercentage::Points(pts) => *pts,
            LengthPercentage::Percent(pct) => *pct * percent_base,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
        }
    }
}

impl From<f32> for LengthPercentage {
    #[inline]
    fn from(pts: f32) -> Self {
        LengthPercentage::Points(pts)
    }
}

impl fmt::Display for LengthPercentage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LengthPercentage::Points(pts) => write!(f, "{}", pts),
            LengthPercentage::Percent(pct) => write!(f, "{}%", pct * 100.0),
            LengthPercentage::Relative(rel) => write!(f, "{}", rel),
        }
    }
}

/// CSS box shorthand for `padding` / `margin`-like 1-to-4 value lists
/// (`"8px"`, `"18px 24px"`, `"4px 8px 12px"`, `"1px 2px 3px 4px"`).
///
/// The single-value [`LengthPercentage`] type cannot carry the 2/3/4 value
/// forms, and CSS tables lean on them constantly (`padding: 20px 24px` on
/// `th`/`td`). Parsing the shorthand keeps the four resolved sides so the
/// layout converter and the table renderer read the same numbers the browser
/// would compute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxEdges {
    pub top: LengthPercentage,
    pub right: LengthPercentage,
    pub bottom: LengthPercentage,
    pub left: LengthPercentage,
}

impl Default for BoxEdges {
    fn default() -> Self {
        let zero = LengthPercentage::Points(0.0);
        Self { top: zero, right: zero, bottom: zero, left: zero }
    }
}

impl BoxEdges {
    /// Resolves all four sides against `percent_base` (CSS resolves
    /// percentage padding against the containing block's width).
    pub fn resolve(&self, percent_base: f32) -> [f32; 4] {
        let f = |lp: LengthPercentage| match lp {
            LengthPercentage::Points(p) => p,
            LengthPercentage::Percent(p) => p * percent_base,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
        };
        [f(self.top), f(self.right), f(self.bottom), f(self.left)]
    }

    pub fn horizontal(&self, percent_base: f32) -> f32 {
        let [_, r, _, l] = self.resolve(percent_base);
        r + l
    }

    pub fn vertical(&self, percent_base: f32) -> f32 {
        let [t, _, b, _] = self.resolve(percent_base);
        t + b
    }

    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.right == self.bottom && self.bottom == self.left
    }
}

impl Serialize for BoxEdges {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::SerializeSeq;
        if self.is_uniform() {
            return self.top.serialize(serializer);
        }
        let mut seq = serializer.serialize_seq(Some(4))?;
        for side in [self.top, self.right, self.bottom, self.left] {
            seq.serialize_element(&side)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for BoxEdges {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;

        fn one(v: &serde_json::Value) -> Result<LengthPercentage, String> {
            serde_json::from_value(v.clone()).map_err(|e: serde_json::Error| e.to_string())
        }

        let v = serde_json::Value::deserialize(deserializer)?;
        // A CSS shorthand arrives as one string ("18px 24px"), a number, or a
        // list — normalize to the 1-to-4 token list first.
        let tokens: Vec<serde_json::Value> = match &v {
            serde_json::Value::String(s) if s.split_whitespace().count() > 1 => {
                s.split_whitespace().map(|t| serde_json::json!(t)).collect()
            }
            serde_json::Value::Array(items) => items.clone(),
            other => vec![other.clone()],
        };
        let parts: Vec<LengthPercentage> = tokens
            .iter()
            .map(one)
            .collect::<Result<Vec<_>, _>>()
            .map_err(D::Error::custom)?;
        if parts.is_empty() {
            return Ok(Self::default());
        }
        // CSS 1-to-4 value rules: 1 → all, 2 → v/h, 3 → t(h/v)b, 4 → trbl.
        let (top, right, bottom, left) = match parts.len() {
            1 => (parts[0], parts[0], parts[0], parts[0]),
            2 => (parts[0], parts[1], parts[0], parts[1]),
            3 => (parts[0], parts[1], parts[2], parts[1]),
            _ => (parts[0], parts[1], parts[2], parts[3]),
        };
        Ok(Self { top, right, bottom, left })
    }
}

/// RGBA color representation (0.0 to 1.0 components).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                let a = u8::from_str_radix(&hex[3..4].repeat(2), 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0))
            }
            _ => None,
        }
    }

    pub fn from_rgb_str(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.starts_with("rgb(") && s.ends_with(')') {
            let inner = &s[4..s.len() - 1];
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<f32>().ok()? / 255.0;
                let g = parts[1].parse::<f32>().ok()? / 255.0;
                let b = parts[2].parse::<f32>().ok()? / 255.0;
                return Some(Self::new(r, g, b, 1.0));
            }
        } else if s.starts_with("rgba(") && s.ends_with(')') {
            let inner = &s[5..s.len() - 1];
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<f32>().ok()? / 255.0;
                let g = parts[1].parse::<f32>().ok()? / 255.0;
                let b = parts[2].parse::<f32>().ok()? / 255.0;
                let a = parts[3].parse::<f32>().ok()?;
                return Some(Self::new(r, g, b, a));
            }
        }
        None
    }
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if let Some(c) = Self::from_hex(trimmed) {
            return Some(c);
        }
        if let Some(c) = Self::from_rgb_str(trimmed) {
            return Some(c);
        }
        match trimmed.to_lowercase().as_str() {
            "white" => Some(Self::WHITE),
            "black" => Some(Self::BLACK),
            "transparent" => Some(Self::TRANSPARENT),
            "red" => Some(Self::new(1.0, 0.0, 0.0, 1.0)),
            "green" => Some(Self::new(0.0, 0.5, 0.0, 1.0)),
            "blue" => Some(Self::new(0.0, 0.0, 1.0, 1.0)),
            "yellow" => Some(Self::new(1.0, 1.0, 0.0, 1.0)),
            "cyan" => Some(Self::new(0.0, 1.0, 1.0, 1.0)),
            "magenta" => Some(Self::new(1.0, 0.0, 1.0, 1.0)),
            "gray" | "grey" => Some(Self::new(0.5, 0.5, 0.5, 1.0)),
            "orange" => Some(Self::new(1.0, 0.647, 0.0, 1.0)),
            "purple" => Some(Self::new(0.5, 0.0, 0.5, 1.0)),
            "gold" => Some(Self::new(1.0, 0.843, 0.0, 1.0)),
            "pink" => Some(Self::new(1.0, 0.753, 0.796, 1.0)),
            _ => None,
        }
    }
}

impl Serialize for Color {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if (self.a - 1.0).abs() < f32::EPSILON {
            let r = (self.r * 255.0).round() as u8;
            let g = (self.g * 255.0).round() as u8;
            let b = (self.b * 255.0).round() as u8;
            serializer.serialize_str(&format!("#{:02x}{:02x}{:02x}", r, g, b))
        } else {
            serializer.serialize_str(&format!(
                "rgba({}, {}, {}, {:.2})",
                (self.r * 255.0).round() as u8,
                (self.g * 255.0).round() as u8,
                (self.b * 255.0).round() as u8,
                self.a
            ))
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let s = String::deserialize(deserializer)?;
        let trimmed = s.trim();
        if trimmed.starts_with("${") || (trimmed.starts_with('$') && trimmed.len() > 1) {
            return Ok(Color::TRANSPARENT);
        }
        Color::parse(trimmed).ok_or_else(|| D::Error::custom(format!("Unrecognized color format: '{}'", s)))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "rgba({}, {}, {}, {:.2})",
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
            self.a
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_supported_length_form() {
        let cases = [
            ("12", LengthPercentage::Points(12.0)),
            ("12px", LengthPercentage::Points(12.0)),
            ("-2.5px", LengthPercentage::Points(-2.5)),
            ("50%", LengthPercentage::Percent(0.5)),
            (
                "1.5em",
                LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em)),
            ),
            (
                "2rem",
                LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem)),
            ),
            (
                "10vh",
                LengthPercentage::Relative(RelativeLength::new(10.0, RelativeUnit::Vh)),
            ),
            (
                "20vw",
                LengthPercentage::Relative(RelativeLength::new(20.0, RelativeUnit::Vw)),
            ),
            (
                "30vmin",
                LengthPercentage::Relative(RelativeLength::new(30.0, RelativeUnit::Vmin)),
            ),
            (
                "40vmax",
                LengthPercentage::Relative(RelativeLength::new(40.0, RelativeUnit::Vmax)),
            ),
            (
                "1REM",
                LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Rem)),
            ),
        ];
        for (token, expected) in cases {
            assert_eq!(parse_length_token(token).unwrap(), expected, "{token}");
        }
    }

    #[test]
    fn serializes_relative_units_and_percentages() {
        let relative = LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em));
        let json = serde_json::to_string(&relative).unwrap();
        assert_eq!(json, "\"1.5em\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentage>(&json).unwrap(),
            relative
        );

        let percent = LengthPercentage::Percent(0.5);
        let json = serde_json::to_string(&percent).unwrap();
        assert_eq!(json, "\"50%\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentage>(&json).unwrap(),
            percent
        );

        let auto = LengthPercentageAuto::Auto;
        let json = serde_json::to_string(&auto).unwrap();
        assert_eq!(json, "\"auto\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentageAuto>(&json).unwrap(),
            auto
        );
    }

    #[test]
    fn rejects_unsupported_units() {
        for unit in ["ch", "ex", "pt", "pc", "cm", "mm", "in"] {
            let token = format!("1{unit}");
            assert!(
                parse_length_token(&token).is_err(),
                "{token} should be rejected"
            );
        }
    }

    #[test]
    fn box_edges_accept_relative_units() {
        let edges: BoxEdges = serde_json::from_str("\"1em 2rem 3vh 4vw\"").unwrap();
        assert_eq!(
            edges,
            BoxEdges {
                top: LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em)),
                right: LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem)),
                bottom: LengthPercentage::Relative(RelativeLength::new(3.0, RelativeUnit::Vh)),
                left: LengthPercentage::Relative(RelativeLength::new(4.0, RelativeUnit::Vw)),
            }
        );
    }
}
