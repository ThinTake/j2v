//! Shared easing authoring syntax (`j2v-types` so the validator can use it
//! without a dependency cycle — `j2v-animation` depends on `j2v-types`).
//!
//! Authorable forms:
//! - Named: `linear`, `easeInOut`, `spring`, `springSnappy`, …
//! - `cubic-bezier(x1, y1, x2, y2)`
//! - `steps(n[, start|end])`
//! - `spring(...)`: named (`stiffness: 120`, `=`, `,`/`;` separators, aliases
//!   `k`/`c`/`m`/`v`) or positional (`spring(120, 14)`, `spring(120, 14, 1)`,
//!   `spring(120, 14, 1, 2.5)`).
//!
//! Springs fill the animation window: `duration` controls wall-clock speed,
//! `stiffness`/`damping`/`mass` control shape. The solver evaluates the
//! physical spring at `τ = t * T_rest` and forces `evaluate(0)=0`,
//! `evaluate(1)=1` exactly.

/// Default spring parameters (also the `spring()` with no args result).
pub const DEFAULT_STIFFNESS: f32 = 180.0;
pub const DEFAULT_DAMPING: f32 = 12.0;
pub const DEFAULT_MASS: f32 = 1.0;
pub const DEFAULT_VELOCITY: f32 = 0.0;

/// Clamp ranges (render clamps; validate warns).
pub const STIFFNESS_RANGE: (f32, f32) = (1.0, 1000.0);
pub const DAMPING_RANGE: (f32, f32) = (0.1, 200.0);
pub const MASS_RANGE: (f32, f32) = (0.1, 10.0);
pub const VELOCITY_RANGE: (f32, f32) = (-20.0, 20.0);

/// Named spring presets for discoverability / agent ergonomics.
pub const SPRING_PRESETS: &[(&str, f32, f32, f32)] = &[
    ("springSoft", 120.0, 20.0, 1.0),
    ("springSnappy", 220.0, 14.0, 1.0),
    ("springBouncy", 220.0, 10.0, 1.0),
    ("springMolasses", 60.0, 18.0, 1.0),
];

/// Known easing curve names (canonical camelCase).
pub const KNOWN_EASINGS: &[&str] = &[
    "linear",
    "ease",
    "easeIn",
    "easeOut",
    "easeInOut",
    "easeInSine",
    "easeOutSine",
    "easeInOutSine",
    "easeInQuad",
    "easeOutQuad",
    "easeInOutQuad",
    "easeInCubic",
    "easeOutCubic",
    "easeInOutCubic",
    "easeInQuart",
    "easeOutQuart",
    "easeInOutQuart",
    "easeInQuint",
    "easeOutQuint",
    "easeInOutQuint",
    "easeInExpo",
    "easeOutExpo",
    "easeInOutExpo",
    "easeInCirc",
    "easeOutCirc",
    "easeInOutCirc",
    "easeInBack",
    "easeOutBack",
    "easeInOutBack",
    "easeInElastic",
    "easeOutElastic",
    "easeInOutElastic",
    "easeInBounce",
    "easeOutBounce",
    "easeInOutBounce",
    "spring",
    "springSoft",
    "springSnappy",
    "springBouncy",
    "springMolasses",
];

/// Parsed easing authoring value.
#[derive(Debug, Clone, PartialEq)]
pub enum EasingSpec {
    Named(String),
    CubicBezier([f32; 4]),
    Steps { count: usize, start: bool },
    Spring {
        stiffness: f32,
        damping: f32,
        mass: f32,
        velocity: f32,
    },
}

/// Structured parse failure (validator turns this into a warning/error).
#[derive(Debug, Clone, PartialEq)]
pub struct EasingParseError {
    pub input: String,
    pub reason: String,
    pub param: Option<String>,
}

impl std::fmt::Display for EasingParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(p) = &self.param {
            write!(f, "Invalid easing '{}': {} (param '{}')", self.input, self.reason, p)
        } else {
            write!(f, "Invalid easing '{}': {}", self.input, self.reason)
        }
    }
}

impl std::error::Error for EasingParseError {}

fn clean_name(s: &str) -> String {
    s.to_ascii_lowercase().replace(['-', '_'], "")
}

fn canonical_named(clean: &str) -> Option<&'static str> {
    KNOWN_EASINGS
        .iter()
        .find(|k| clean_name(k) == clean)
        .copied()
}

fn spring_preset(clean: &str) -> Option<(f32, f32, f32)> {
    SPRING_PRESETS
        .iter()
        .find(|(name, _, _, _)| clean_name(name) == clean)
        .map(|(_, k, c, m)| (*k, *c, *m))
}

fn clamp(v: f32, range: (f32, f32)) -> f32 {
    v.clamp(range.0, range.1)
}

fn suggest_param(input: &str) -> Option<String> {
    const VALID: &[(&str, &[&str])] = &[
        ("stiffness", &["k"]),
        ("damping", &["c"]),
        ("mass", &["m"]),
        ("velocity", &["v"]),
    ];
    let lower = input.to_ascii_lowercase();
    // Exact alias match first.
    for (canonical, aliases) in VALID {
        if aliases.contains(&lower.as_str()) {
            return Some(canonical.to_string());
        }
    }
    // Small edit-distance match.
    let mut best: Option<(&str, usize)> = None;
    for (canonical, _) in VALID {
        let d = edit_distance(&lower, canonical);
        if d <= 3 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((canonical, d));
        }
    }
    best.map(|(s, _)| s.to_string())
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        dp[i][0] = i;
    }
    for j in 0..=b.len() {
        dp[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[a.len()][b.len()]
}

fn parse_spring_inner(inner: &str, full_input: &str) -> Result<EasingSpec, EasingParseError> {
    let err = |reason: &str, param: Option<&str>| EasingParseError {
        input: full_input.to_string(),
        reason: reason.to_string(),
        param: param.map(|s| s.to_string()),
    };
    let inner = inner.trim();
    if inner.is_empty() {
        return Ok(EasingSpec::Spring {
            stiffness: DEFAULT_STIFFNESS,
            damping: DEFAULT_DAMPING,
            mass: DEFAULT_MASS,
            velocity: DEFAULT_VELOCITY,
        });
    }
    let parts: Vec<&str> = inner
        .split([',', ';'])
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    let has_named = parts
        .iter()
        .any(|p| p.contains(':') || p.contains('='));
    if !has_named {
        // Positional: stiffness, damping, mass?, velocity?
        if parts.len() > 4 {
            return Err(err(
                &format!("too many positional args (expected at most 4, got {})", parts.len()),
                None,
            ));
        }
        let names = ["stiffness", "damping", "mass", "velocity"];
        let mut vals: Vec<f32> = Vec::with_capacity(parts.len());
        for (i, p) in parts.iter().enumerate() {
            match p.parse::<f32>() {
                Ok(v) if v.is_finite() => vals.push(v),
                _ => {
                    return Err(err(
                        &format!("expected a number for '{}', got '{}'", names[i], p),
                        Some(names[i]),
                    ));
                }
            }
        }
        let stiffness = vals.first().copied().unwrap_or(DEFAULT_STIFFNESS);
        let damping = vals.get(1).copied().unwrap_or(DEFAULT_DAMPING);
        let mass = vals.get(2).copied().unwrap_or(DEFAULT_MASS);
        let velocity = vals.get(3).copied().unwrap_or(DEFAULT_VELOCITY);
        return Ok(EasingSpec::Spring {
            stiffness: clamp(stiffness, STIFFNESS_RANGE),
            damping: clamp(damping, DAMPING_RANGE),
            mass: clamp(mass, MASS_RANGE),
            velocity: clamp(velocity, VELOCITY_RANGE),
        });
    }
    // Named args.
    let mut stiffness = DEFAULT_STIFFNESS;
    let mut damping = DEFAULT_DAMPING;
    let mut mass = DEFAULT_MASS;
    let mut velocity = DEFAULT_VELOCITY;
    for part in parts {
        let sep = part.find(':').or_else(|| part.find('='));
        let Some(idx) = sep else {
            return Err(err(
                &format!("expected 'name: value' or positional number, got '{}'", part),
                None,
            ));
        };
        let key = part[..idx].trim().to_ascii_lowercase();
        let val_str = part[idx + 1..].trim();
        let val: f32 = val_str.parse().map_err(|_| {
            err(
                &format!("expected a number for '{}', got '{}'", key, val_str),
                Some(&key),
            )
        })?;
        if !val.is_finite() {
            return Err(err(
                &format!("expected a finite number for '{}', got '{}'", key, val_str),
                Some(&key),
            ));
        }
        match key.as_str() {
            "stiffness" | "k" => stiffness = clamp(val, STIFFNESS_RANGE),
            "damping" | "c" => damping = clamp(val, DAMPING_RANGE),
            "mass" | "m" => mass = clamp(val, MASS_RANGE),
            "velocity" | "v" => velocity = clamp(val, VELOCITY_RANGE),
            _ => {
                let suggestion = suggest_param(&key)
                    .map(|s| format!(" Did you mean '{}'?", s))
                    .unwrap_or_default();
                return Err(EasingParseError {
                    input: full_input.to_string(),
                    reason: format!("unknown spring parameter '{}'.{} Valid: stiffness(k), damping(c), mass(m), velocity(v).", key, suggestion),
                    param: Some(key),
                });
            }
        }
    }
    Ok(EasingSpec::Spring {
        stiffness,
        damping,
        mass,
        velocity,
    })
}

/// Returns `Some(warning)` when the raw `spring(...)` string contains a
/// numeric argument outside the accepted clamp ranges. The parser itself
/// clamps, so this is the validator's way to tell authors their value was
/// adjusted.
pub fn spring_out_of_range_note(input: &str) -> Option<String> {
    // Only spring() takes stiffness/damping/mass/velocity. Cubic-bezier and
    // steps args must not be parsed as spring parameters.
    if !input.trim_start().to_ascii_lowercase().starts_with("spring") {
        return None;
    }
    let open = input.find('(')?;
    let close = input.rfind(')')?;
    if close <= open {
        return None;
    }
    let inner = &input[open + 1..close];
    // Collect numbers in order; attach names when `key: value` form is used.
    let mut positional: Vec<f32> = Vec::new();
    let mut named: Vec<(String, f32)> = Vec::new();
    for part in inner.split([',', ';']).map(|p| p.trim()).filter(|p| !p.is_empty()) {
        if let Some(idx) = part.find(':').or_else(|| part.find('=')) {
            let key = part[..idx].trim().to_ascii_lowercase();
            if let Ok(v) = part[idx + 1..].trim().parse::<f32>() {
                named.push((key, v));
            }
        } else if let Ok(v) = part.parse::<f32>() {
            positional.push(v);
        }
    }
    let check = |name: &str, v: f32, range: (f32, f32)| {
        if v.is_finite() && (v < range.0 || v > range.1) {
            Some(format!(
                "'{}' value {} is outside {:.1}..{:.1} and was clamped",
                name, v, range.0, range.1
            ))
        } else {
            None
        }
    };
    if !named.is_empty() {
        for (key, v) in named {
            let range = match key.as_str() {
                "stiffness" | "k" => STIFFNESS_RANGE,
                "damping" | "c" => DAMPING_RANGE,
                "mass" | "m" => MASS_RANGE,
                "velocity" | "v" => VELOCITY_RANGE,
                _ => continue,
            };
            let name = match key.as_str() {
                "k" => "stiffness",
                "c" => "damping",
                "m" => "mass",
                "v" => "velocity",
                _ => key.as_str(),
            };
            if let Some(note) = check(name, v, range) {
                return Some(note);
            }
        }
        return None;
    }
    let names_ranges = [
        ("stiffness", STIFFNESS_RANGE),
        ("damping", DAMPING_RANGE),
        ("mass", MASS_RANGE),
        ("velocity", VELOCITY_RANGE),
    ];
    for (i, v) in positional.iter().enumerate() {
        if i >= names_ranges.len() {
            break;
        }
        if let Some(note) = check(names_ranges[i].0, *v, names_ranges[i].1) {
            return Some(note);
        }
    }
    None
}

impl EasingSpec {
    pub fn parse(input: &str) -> Result<Self, EasingParseError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(EasingParseError {
                input: input.to_string(),
                reason: "easing must not be empty".to_string(),
                param: None,
            });
        }
        let err = |reason: String| EasingParseError {
            input: input.to_string(),
            reason,
            param: None,
        };
        // Functional form? Allow whitespace between name and '('.
        if let Some(open) = trimmed.find('(') {
            if trimmed.ends_with(')') {
                let prefix = clean_name(trimmed[..open].trim());
                let inner = &trimmed[open + 1..trimmed.len() - 1];
                match prefix.as_str() {
                    "spring" => return parse_spring_inner(inner, input),
                    "cubicbezier" => {
                        let parts: Vec<&str> =
                            inner.split(',').map(|p| p.trim()).collect();
                        if parts.len() != 4 {
                            return Err(err(format!(
                                "cubic-bezier expects 4 numbers, got {}",
                                parts.len()
                            )));
                        }
                        let mut nums = [0.0f32; 4];
                        for (i, p) in parts.iter().enumerate() {
                            nums[i] = p.parse().map_err(|_| {
                                err(format!("expected a number, got '{}'", p))
                            })?;
                            if !nums[i].is_finite() {
                                return Err(err(format!(
                                    "expected a finite number, got '{}'",
                                    p
                                )));
                            }
                        }
                        return Ok(EasingSpec::CubicBezier(nums));
                    }
                    "steps" => {
                        let parts: Vec<&str> =
                            inner.split(',').map(|p| p.trim()).collect();
                        if parts.is_empty() || parts[0].is_empty() {
                            return Err(err(
                                "steps expects a count, e.g. steps(4)".to_string(),
                            ));
                        }
                        let n: usize = parts[0].parse().map_err(|_| {
                            err(format!(
                                "expected a step count, got '{}'",
                                parts[0]
                            ))
                        })?;
                        if n < 1 {
                            return Err(err(format!(
                                "step count must be >= 1, got {}",
                                n
                            )));
                        }
                        let is_start = parts.get(1).map(|p| {
                            p.eq_ignore_ascii_case("start")
                                || p.eq_ignore_ascii_case("jump-start")
                        }).unwrap_or(false);
                        return Ok(EasingSpec::Steps { count: n, start: is_start });
                    }
                    _ => {}
                }
            }
        }
        // Bare names (case/kebab/underscore-insensitive).
        let clean = clean_name(trimmed);
        if let Some((k, c, m)) = spring_preset(&clean) {
            return Ok(EasingSpec::Spring {
                stiffness: k,
                damping: c,
                mass: m,
                velocity: DEFAULT_VELOCITY,
            });
        }
        if let Some(canonical) = canonical_named(&clean) {
            return Ok(EasingSpec::Named(canonical.to_string()));
        }
        Ok(EasingSpec::Named(trimmed.to_string()))
    }

    /// True when the spec is a known, renderable easing.
    pub fn is_known(&self) -> bool {
        match self {
            EasingSpec::Named(n) => canonical_named(&clean_name(n)).is_some(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_and_functional_forms() {
        assert_eq!(
            EasingSpec::parse("easeInOut").unwrap(),
            EasingSpec::Named("easeInOut".to_string())
        );
        assert_eq!(
            EasingSpec::parse("ease-in-out").unwrap(),
            EasingSpec::Named("easeInOut".to_string())
        );
        assert_eq!(
            EasingSpec::parse("spring").unwrap(),
            EasingSpec::Named("spring".to_string())
        );
        assert!(matches!(
            EasingSpec::parse("cubic-bezier(0.25, 0.1, 0.25, 1)").unwrap(),
            EasingSpec::CubicBezier(_)
        ));
        assert!(matches!(
            EasingSpec::parse("steps(4)").unwrap(),
            EasingSpec::Steps { count: 4, start: false }
        ));
    }

    #[test]
    fn parses_spring_forms() {
        // Named with colon.
        let s = EasingSpec::parse("spring(stiffness: 120, damping: 14)").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: 120.0,
                damping: 14.0,
                mass: 1.0,
                velocity: 0.0,
            }
        );
        // Named with equals + semicolons + aliases.
        let s = EasingSpec::parse("spring(k=220; c=10; m=1; v=2)").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: 220.0,
                damping: 10.0,
                mass: 1.0,
                velocity: 2.0,
            }
        );
        // Positional.
        let s = EasingSpec::parse("spring(120, 14)").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: 120.0,
                damping: 14.0,
                mass: 1.0,
                velocity: 0.0,
            }
        );
        let s = EasingSpec::parse("spring(120, 14, 1, 2.5)").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: 120.0,
                damping: 14.0,
                mass: 1.0,
                velocity: 2.5,
            }
        );
        // Empty = defaults.
        let s = EasingSpec::parse("spring()").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: DEFAULT_STIFFNESS,
                damping: DEFAULT_DAMPING,
                mass: DEFAULT_MASS,
                velocity: DEFAULT_VELOCITY,
            }
        );
    }

    #[test]
    fn spring_unknown_param_errors_with_suggestion() {
        let e = EasingSpec::parse("spring(stiffnes: 120)").unwrap_err();
        assert_eq!(e.param.as_deref(), Some("stiffnes"));
        assert!(e.reason.contains("Did you mean 'stiffness'"), "{}", e.reason);
    }

    #[test]
    fn spring_out_of_range_clamps_and_notes() {
        let s = EasingSpec::parse("spring(stiffness: 99999)").unwrap();
        assert!(matches!(s, EasingSpec::Spring { stiffness: 1000.0, .. }));
        let note = spring_out_of_range_note("spring(stiffness: 99999)").unwrap();
        assert!(note.contains("stiffness"), "{note}");
        assert!(spring_out_of_range_note("spring(120, 14)").is_none());
    }

    #[test]
    fn non_spring_easings_are_not_parsed_as_springs() {
        assert!(spring_out_of_range_note("cubic-bezier(0.16, 1, 0.3, 1)").is_none());
        assert!(spring_out_of_range_note("steps(4)").is_none());
        assert!(spring_out_of_range_note("easeOutCubic").is_none());
    }

    #[test]
    fn spring_presets_resolve() {
        let s = EasingSpec::parse("springSnappy").unwrap();
        assert_eq!(
            s,
            EasingSpec::Spring {
                stiffness: 220.0,
                damping: 14.0,
                mass: 1.0,
                velocity: 0.0,
            }
        );
    }
}
