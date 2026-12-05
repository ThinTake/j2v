//! Procedural UI sound-effects catalog (`attrs.sfx` on `audio` nodes).
//!
//! Lives in `j2v-types` (not `j2v-audio`) so the validator can reference the
//! catalog without a dependency cycle. The actual PCM synthesis lives in
//! `j2v-audio::sfx` and is keyed by [`SfxSpec::cache_key`].

/// One entry in the procedural SFX catalog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SfxInfo {
    /// Canonical lowercase kebab-case name used in `attrs.sfx`.
    pub name: &'static str,
    /// Accepted aliases (also lowercase kebab-case).
    pub aliases: &'static [&'static str],
    /// One-line human/agent description.
    pub description: &'static str,
    /// Default clip length in seconds (one-shots).
    pub default_duration: f32,
    /// Search tags for CLI/MCP discovery.
    pub tags: &'static [&'static str],
}

/// Full catalog: the UI-video vocabulary (10 v1 sounds + 5 Phase-2 additions).
pub static SFX_CATALOG: &[SfxInfo] = &[
    SfxInfo {
        name: "click",
        aliases: &["button-click"],
        description: "Crisp UI button click",
        default_duration: 0.06,
        tags: &["ui", "button", "click"],
    },
    SfxInfo {
        name: "pop",
        aliases: &[],
        description: "Soft bubble pop (card entrances)",
        default_duration: 0.10,
        tags: &["ui", "pop", "entrance"],
    },
    SfxInfo {
        name: "tick",
        aliases: &[],
        description: "Tiny keyboard/UI tick",
        default_duration: 0.025,
        tags: &["ui", "keyboard", "tick"],
    },
    SfxInfo {
        name: "typing",
        aliases: &["keyboard"],
        description: "Humanized key-tick pattern (code/terminal reveal)",
        default_duration: 1.0,
        tags: &["ui", "keyboard", "typing", "code"],
    },
    SfxInfo {
        name: "whoosh",
        aliases: &[],
        description: "Airy left-to-right sweep (scene motion)",
        default_duration: 0.40,
        tags: &["motion", "sweep", "transition"],
    },
    SfxInfo {
        name: "chime",
        aliases: &[],
        description: "Soft bell/chime",
        default_duration: 1.0,
        tags: &["bell", "notification", "success"],
    },
    SfxInfo {
        name: "success",
        aliases: &["positive"],
        description: "Two-note positive motif",
        default_duration: 0.65,
        tags: &["feedback", "positive", "success"],
    },
    SfxInfo {
        name: "error",
        aliases: &["negative"],
        description: "Low buzz/error tone",
        default_duration: 0.22,
        tags: &["feedback", "negative", "error"],
    },
    SfxInfo {
        name: "thud",
        aliases: &[],
        description: "Low impact/land thump",
        default_duration: 0.16,
        tags: &["impact", "land", "bass"],
    },
    SfxInfo {
        name: "shutter",
        aliases: &["camera"],
        description: "Camera shutter click-clack",
        default_duration: 0.15,
        tags: &["camera", "shutter", "click"],
    },
    SfxInfo {
        name: "swoosh",
        aliases: &[],
        description: "Fast bright sweep (snappy transitions)",
        default_duration: 0.28,
        tags: &["motion", "sweep", "transition", "fast"],
    },
    SfxInfo {
        name: "ding",
        aliases: &[],
        description: "Short notification ding (fundamental + octave)",
        default_duration: 0.50,
        tags: &["bell", "notification", "ding"],
    },
    SfxInfo {
        name: "riser",
        aliases: &["rise"],
        description: "Rising tension sweep (build-ups)",
        default_duration: 1.20,
        tags: &["motion", "riser", "tension", "build"],
    },
    SfxInfo {
        name: "notification",
        aliases: &["notify"],
        description: "Bell + high sparkle (alerts)",
        default_duration: 0.80,
        tags: &["bell", "notification", "alert", "sparkle"],
    },
    SfxInfo {
        name: "keypress",
        aliases: &["key"],
        description: "Single mechanical keypress grain",
        default_duration: 0.03,
        tags: &["ui", "keyboard", "key", "mechanical"],
    },
    SfxInfo {
        name: "soft_pop",
        aliases: &["softpop"],
        description: "Soft bubble pop for auto-foley entrances (popIn/scaleIn/fadeInUp)",
        default_duration: 0.10,
        tags: &["auto", "foley", "soft", "pop", "entrance"],
    },
    SfxInfo {
        name: "soft_click",
        aliases: &["softclick"],
        description: "Soft UI click for auto-foley cursor/presenter taps",
        default_duration: 0.05,
        tags: &["auto", "foley", "soft", "click", "tap"],
    },
    SfxInfo {
        name: "pen_scratch",
        aliases: &["penscratch", "scratch"],
        description: "Pen scratch for auto-foley presenter ink and annotate strokes",
        default_duration: 0.30,
        tags: &["auto", "foley", "pen", "ink", "annotate"],
    },
    SfxInfo {
        name: "subtle_whoosh",
        aliases: &["subtlewhoosh", "soft_whoosh", "softwhoosh"],
        description: "Subtle airy whoosh for auto-foley camera moves and transitions",
        default_duration: 0.50,
        tags: &["auto", "foley", "motion", "whoosh", "transition", "camera"],
    },
];

/// Look up a catalog entry by canonical name or alias (case-insensitive).
pub fn find_sfx(name: &str) -> Option<&'static SfxInfo> {
    let lower = name.trim().to_ascii_lowercase();
    SFX_CATALOG.iter().find(|info| {
        info.name == lower || info.aliases.iter().any(|a| *a == lower)
    })
}

/// All canonical v1 names (for CLI/MCP/tests).
pub fn sfx_names() -> Vec<&'static str> {
    SFX_CATALOG.iter().map(|i| i.name).collect()
}

/// Fuzzy suggestion for an unknown SFX name.
pub fn suggest_sfx(name: &str) -> Option<&'static str> {
    let lower = name.trim().to_ascii_lowercase();
    let mut best: Option<(&'static str, usize)> = None;
    for info in SFX_CATALOG {
        let d = edit_distance(&lower, info.name);
        if d <= 3 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((info.name, d));
        }
        for a in info.aliases {
            let d = edit_distance(&lower, a);
            if d <= 3 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((info.name, d));
            }
        }
    }
    best.map(|(s, _)| s)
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

/// Parse failure for `attrs.sfx`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SfxError {
    #[error("Unknown sound effect '{name}'{suggestion}")]
    UnknownName {
        name: String,
        suggestion: String,
    },
    #[error("Invalid value for '{param}': {reason}")]
    InvalidParam {
        param: String,
        reason: String,
    },
}

/// Resolved `attrs.sfx` authoring value.
#[derive(Debug, Clone, PartialEq)]
pub struct SfxSpec {
    /// Canonical catalog name.
    pub name: String,
    /// Frequency multiplier (0.25..4.0).
    pub pitch: f32,
    /// Explicit clip length override in seconds (None = catalog default, or
    /// the node `duration` when set on the timeline).
    pub duration: Option<f32>,
    /// Deterministic synthesis seed.
    pub seed: u32,
    /// Ticks per second for `typing` metronome mode (None = default).
    pub cps: Option<f32>,
    /// Node id whose typing reveal the `typing` pattern syncs to (M4).
    pub sync_to: Option<String>,
    /// Humanization amount 0..1 for `typing` jitter.
    pub humanize: f32,
    /// Pre-computed tick schedule (seconds, clip-relative) for scheduled
    /// `typing`. Set by the timeline collector (`syncTo` resolution), never
    /// by authors. Participates in the cache key.
    pub tick_times: Option<Vec<f32>>,
}

impl SfxSpec {
    /// Default ticks-per-second for `typing`.
    pub const DEFAULT_CPS: f32 = 14.0;

    /// Parse `attrs.sfx` (+ friends). Returns `Ok(None)` when no `sfx` key.
    pub fn parse_attrs(
        attrs: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, SfxError> {
        let raw = match attrs.get("sfx").and_then(|v| v.as_str()) {
            None => return Ok(None),
            Some(s) if s.trim().is_empty() => return Ok(None),
            Some(s) => s,
        };
        let info = find_sfx(raw).ok_or_else(|| {
            let suggestion = suggest_sfx(raw)
                .map(|s| format!(". Did you mean '{}'?", s))
                .unwrap_or_else(|| format!(". Valid: {}.", sfx_names().join(", ")));
            SfxError::UnknownName {
                name: raw.to_string(),
                suggestion,
            }
        })?;

        let num = |key: &str| attrs.get(key).and_then(|v| v.as_f64()).map(|v| v as f32);
        let pitch = num("pitch").unwrap_or(1.0).clamp(0.25, 4.0);
        let duration = num("duration").map(|d| d.clamp(0.01, 5.0));
        let seed = attrs
            .get("seed")
            .and_then(|v| v.as_u64())
            .map(|s| s as u32)
            .or_else(|| attrs.get("seed").and_then(|v| v.as_i64()).map(|s| s as u32))
            .unwrap_or_else(|| fnv1a(&info.name));
        let cps = num("cps").map(|c| c.clamp(1.0, 60.0));
        let sync_to = attrs
            .get("syncTo")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let humanize = num("humanize").unwrap_or(0.7).clamp(0.0, 1.0);

        // Range notes are warnings, not errors: the values above are clamped.
        Ok(Some(SfxSpec {
            name: info.name.to_string(),
            pitch,
            duration,
            seed,
            cps,
            sync_to,
            humanize,
            tick_times: None,
        }))
    }

    /// Effective clip length: explicit `duration`, else scheduled tail
    /// (last tick + 0.1s), else catalog default.
    pub fn default_len(&self) -> f32 {
        if let Some(d) = self.duration {
            return d;
        }
        if let Some(times) = &self.tick_times {
            if let Some(last) = times.iter().fold(None::<f32>, |m, t| {
                Some(m.map(|m| m.max(*t)).unwrap_or(*t))
            }) {
                return (last + 0.1).clamp(0.05, 5.0);
            }
        }
        find_sfx(&self.name)
            .map(|i| i.default_duration)
            .unwrap_or(0.4)
    }

    /// Stable cache key: same spec → same key → same cached clip.
    pub fn cache_key(&self) -> String {
        let ticks = self.tick_times.as_ref().map(|ts| {
            ts.iter().map(|t| format!("{:.3}", t)).collect::<Vec<_>>().join(",")
        }).unwrap_or_else(|| "-".to_string());
        format!(
            "sfx:{}|p{:.4}|d{}|s{}|c{}|t{}|h{:.3}|tt{}",
            self.name,
            self.pitch,
            self.duration.map(|d| format!("{:.4}", d)).unwrap_or_else(|| "-".to_string()),
            self.seed,
            self.cps.map(|c| format!("{:.2}", c)).unwrap_or_else(|| "-".to_string()),
            self.sync_to.as_deref().unwrap_or("-"),
            self.humanize,
            ticks,
        )
    }
}

/// Deterministic FNV-1a hash for default seeds.
fn fnv1a(s: &str) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// True when `attrs` carries any out-of-range SFX scalar (validator warning).
pub fn sfx_out_of_range_note(
    attrs: &std::collections::HashMap<String, serde_json::Value>,
) -> Option<String> {
    let num = |key: &str| attrs.get(key).and_then(|v| v.as_f64());
    let check = |key: &str, v: f64, lo: f64, hi: f64| {
        if v.is_finite() && (v < lo || v > hi) {
            Some(format!(
                "'{}' value {} is outside {:.2}..{:.2} and was clamped",
                key, v, lo, hi
            ))
        } else {
            None
        }
    };
    for (key, lo, hi) in [
        ("pitch", 0.25, 4.0),
        ("duration", 0.01, 5.0),
        ("cps", 1.0, 60.0),
        ("humanize", 0.0, 1.0),
    ] {
        if let Some(v) = num(key) {
            if let Some(note) = check(key, v, lo, hi) {
                return Some(note);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    #[test]
    fn catalog_has_all_nineteen() {
        assert_eq!(SFX_CATALOG.len(), 19);
        for n in ["click", "pop", "tick", "typing", "whoosh", "chime", "success", "error", "thud", "shutter",
                  "swoosh", "ding", "riser", "notification", "keypress",
                  "soft_pop", "soft_click", "pen_scratch", "subtle_whoosh"] {
            assert!(find_sfx(n).is_some(), "{n}");
        }
    }

    #[test]
    fn aliases_canonicalize() {
        assert_eq!(find_sfx("button-click").unwrap().name, "click");
        assert_eq!(find_sfx("keyboard").unwrap().name, "typing");
        assert_eq!(find_sfx("camera").unwrap().name, "shutter");
        assert_eq!(find_sfx("positive").unwrap().name, "success");
        assert_eq!(find_sfx("Whoosh").unwrap().name, "whoosh");
    }

    #[test]
    fn parse_absent_is_none() {
        assert_eq!(SfxSpec::parse_attrs(&attrs(&[])).unwrap(), None);
    }

    #[test]
    fn parse_basic_with_params() {
        let a = attrs(&[
            ("sfx", serde_json::json!("whoosh")),
            ("volume", serde_json::json!(0.5)),
            ("pitch", serde_json::json!(1.2)),
            ("seed", serde_json::json!(3)),
        ]);
        let s = SfxSpec::parse_attrs(&a).unwrap().unwrap();
        assert_eq!(s.name, "whoosh");
        assert_eq!(s.pitch, 1.2);
        assert_eq!(s.seed, 3);
        assert_eq!(s.duration, None);
    }

    #[test]
    fn unknown_name_errors_with_suggestion() {
        let a = attrs(&[("sfx", serde_json::json!("whosh"))]);
        let e = SfxSpec::parse_attrs(&a).unwrap_err();
        match e {
            SfxError::UnknownName { name, suggestion } => {
                assert_eq!(name, "whosh");
                assert!(suggestion.contains("whoosh"), "{suggestion}");
            }
            _ => panic!("wrong error: {e}"),
        }
    }

    #[test]
    fn out_of_range_clamps() {
        let a = attrs(&[
            ("sfx", serde_json::json!("click")),
            ("pitch", serde_json::json!(99.0)),
            ("cps", serde_json::json!(0.01)),
        ]);
        let s = SfxSpec::parse_attrs(&a).unwrap().unwrap();
        assert_eq!(s.pitch, 4.0);
        assert_eq!(s.cps, Some(1.0));
        assert!(sfx_out_of_range_note(&a).is_some());
    }

    #[test]
    fn cache_key_stable_and_distinct() {
        let a = attrs(&[("sfx", serde_json::json!("click"))]);
        let b = attrs(&[("sfx", serde_json::json!("click"))]);
        let c = attrs(&[("sfx", serde_json::json!("click")), ("pitch", serde_json::json!(2.0))]);
        let ka = SfxSpec::parse_attrs(&a).unwrap().unwrap().cache_key();
        let kb = SfxSpec::parse_attrs(&b).unwrap().unwrap().cache_key();
        let kc = SfxSpec::parse_attrs(&c).unwrap().unwrap().cache_key();
        assert_eq!(ka, kb);
        assert_ne!(ka, kc);
    }
}
