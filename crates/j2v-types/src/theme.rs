use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::path::Path;

use crate::style::Style;

/// A single forbidden foreground/background color pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForbiddenPair {
    pub fg: String,
    #[serde(default)]
    pub bg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Optional contrast / flat-design guardrails declared by a theme.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guardrails {
    #[serde(default)]
    pub flat_first: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_pairs: Vec<ForbiddenPair>,
}

/// Reusable brand / design-system pack.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub colors: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub surfaces: HashMap<String, Style>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub roles: HashMap<String, Style>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guardrails: Option<Guardrails>,
}

/// `{"$ref": "brand.json"}` file reference for a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeReference {
    #[serde(rename = "$ref", alias = "src")]
    pub ref_path: String,
}

/// Where a project theme comes from.
///
/// - String: built-in genre preset (`"editorial-paper"`, `"chalkboard"`, `"broadcast"`).
/// - `{"$ref": "brand.json"}`: external JSON file relative to the project file.
/// - Object: inline theme definition.
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeSource {
    Preset(String),
    Reference(ThemeReference),
    Inline(Theme),
}

impl Serialize for ThemeSource {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            ThemeSource::Preset(s) => serializer.serialize_str(s),
            ThemeSource::Reference(r) => r.serialize(serializer),
            ThemeSource::Inline(t) => t.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for ThemeSource {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(deserializer)?;
        if let Some(s) = v.as_str() {
            return Ok(ThemeSource::Preset(s.to_string()));
        }
        if let Some(obj) = v.as_object() {
            if let Some(r) = obj
                .get("$ref")
                .or_else(|| obj.get("src"))
                .and_then(|x| x.as_str())
            {
                return Ok(ThemeSource::Reference(ThemeReference {
                    ref_path: r.to_string(),
                }));
            }
            let expanded = expand_theme_value(&v);
            let theme: Theme =
                serde_json::from_value(expanded).map_err(serde::de::Error::custom)?;
            return Ok(ThemeSource::Inline(theme));
        }
        Err(serde::de::Error::custom(
            "theme must be a preset name, {\"$ref\": \"brand.json\"}, or an inline theme object",
        ))
    }
}

/// Expands `${colors.<key>}` placeholders inside a raw theme value using the
/// theme's own `colors` map, so typed `Style` parsing sees concrete colors.
pub fn expand_theme_value(val: &serde_json::Value) -> serde_json::Value {
    let mut out = val.clone();
    let mut vars: HashMap<String, String> = HashMap::new();
    if let Some(colors) = val.get("colors").and_then(|v| v.as_object()) {
        for (k, v) in colors {
            if let Some(s) = v.as_str() {
                vars.insert(format!("colors.{k}"), s.to_string());
            } else if let Some(n) = v.as_f64() {
                vars.insert(format!("colors.{k}"), n.to_string());
            }
        }
    }
    if !vars.is_empty() {
        crate::variables::substitute_variables(&mut out, &vars);
    }
    out
}

impl Theme {
    /// Built-in genre presets.
    pub fn builtin(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "editorial-paper" => Some(editorial_paper_theme()),
            "chalkboard" => Some(chalkboard_theme()),
            "broadcast" => Some(broadcast_theme()),
            _ => None,
        }
    }

    /// Parses a raw theme value with `${colors.*}` expansion.
    pub fn from_value(val: &serde_json::Value) -> Result<Self, String> {
        let expanded = expand_theme_value(val);
        serde_json::from_value(expanded).map_err(|e| format!("invalid theme: {e}"))
    }

    /// Loads a theme file (already-contained path) with color expansion.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw =
            std::fs::read_to_string(path).map_err(|e| format!("failed to read theme file: {e}"))?;
        let val: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("invalid theme JSON: {e}"))?;
        Self::from_value(&val)
    }

    /// `theme.*` variable exposure for a project (`theme.primary` always;
    /// bare `primary` only as a convenience accessor via [`color_variables`]).
    pub fn color_variables(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for (k, v) in &self.colors {
            out.insert(format!("theme.{k}"), v.clone());
        }
        out
    }

    pub fn surface_style(&self, name: &str) -> Option<&Style> {
        self.surfaces.get(name)
    }

    pub fn role_style(&self, name: &str) -> Option<&Style> {
        self.roles.get(name)
    }
}

impl ThemeSource {
    /// Returns the theme when no file IO is needed (inline or preset).
    pub fn resolved_inline(&self) -> Option<Theme> {
        match self {
            ThemeSource::Inline(t) => Some(t.clone()),
            ThemeSource::Preset(s) => Theme::builtin(s),
            ThemeSource::Reference(_) => None,
        }
    }

    /// Resolves with file IO for `$ref` (contained under `base_dir`).
    pub fn resolve_with_base(&self, base_dir: &Path) -> Result<Theme, String> {
        match self {
            ThemeSource::Inline(t) => Ok(t.clone()),
            ThemeSource::Preset(s) => Theme::builtin(s)
                .ok_or_else(|| format!("unknown theme preset '{s}' (expected 'editorial-paper', 'chalkboard', or 'broadcast')")),
            ThemeSource::Reference(r) => {
                let full = crate::join_contained(base_dir, &r.ref_path).ok_or_else(|| {
                    format!(
                        "theme reference '{}' escapes the project directory",
                        r.ref_path
                    )
                })?;
                Theme::from_file(&full)
            }
        }
    }
}

fn parse_theme_roles(obj: serde_json::Value) -> HashMap<String, Style> {
    serde_json::from_value(obj).unwrap_or_default()
}

fn editorial_paper_theme() -> Theme {
    let colors = HashMap::from([
        ("primary".to_string(), "#2563EB".to_string()),
        ("secondary".to_string(), "#F97316".to_string()),
        ("surfaceLight".to_string(), "#FFFFFF".to_string()),
        ("surfaceDark".to_string(), "#090D16".to_string()),
        ("inkPrimary".to_string(), "#0F172A".to_string()),
        ("inkInverse".to_string(), "#FFFFFF".to_string()),
        ("borderLight".to_string(), "#E2E8F0".to_string()),
        ("borderDark".to_string(), "#1E293B".to_string()),
    ]);
    let surfaces: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "light": { "backgroundColor": "#FFFFFF", "color": "#0F172A", "borderColor": "#E2E8F0" },
        "dark": { "backgroundColor": "#090D16", "color": "#FFFFFF", "borderColor": "#1E293B" }
    }));
    let roles: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "display": { "fontFamily": "Plus Jakarta Sans", "fontSize": "72px", "fontWeight": 700, "letterSpacing": "-1.5px" },
        "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 700 },
        "body": { "fontFamily": "Inter", "fontSize": "26px", "lineHeight": 1.5 },
        "mono": { "fontFamily": "JetBrains Mono", "fontSize": "22px", "fontVariantNumeric": "tabular-nums" }
    }));
    Theme {
        name: Some("editorial-paper".to_string()),
        colors,
        surfaces,
        roles,
        guardrails: Some(Guardrails {
            flat_first: true,
            forbidden_pairs: vec![],
        }),
    }
}

fn chalkboard_theme() -> Theme {
    let colors = HashMap::from([
        ("primary".to_string(), "#FACC15".to_string()),
        ("secondary".to_string(), "#38BDF8".to_string()),
        ("surfaceLight".to_string(), "#1E293B".to_string()),
        ("surfaceDark".to_string(), "#020617".to_string()),
        ("inkPrimary".to_string(), "#F8FAFC".to_string()),
        ("inkInverse".to_string(), "#020617".to_string()),
        ("borderLight".to_string(), "#334155".to_string()),
        ("borderDark".to_string(), "#0F172A".to_string()),
    ]);
    let surfaces: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "light": { "backgroundColor": "#1E293B", "color": "#F8FAFC", "borderColor": "#334155" },
        "dark": { "backgroundColor": "#020617", "color": "#F8FAFC", "borderColor": "#0F172A" }
    }));
    let roles: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "display": { "fontFamily": "Plus Jakarta Sans", "fontSize": "72px", "fontWeight": 700, "letterSpacing": "-1.5px" },
        "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 700 },
        "body": { "fontFamily": "Inter", "fontSize": "26px", "lineHeight": 1.5 },
        "mono": { "fontFamily": "JetBrains Mono", "fontSize": "22px", "fontVariantNumeric": "tabular-nums" }
    }));
    Theme {
        name: Some("chalkboard".to_string()),
        colors,
        surfaces,
        roles,
        guardrails: None,
    }
}

fn broadcast_theme() -> Theme {
    let colors = HashMap::from([
        ("primary".to_string(), "#E11D48".to_string()),
        ("secondary".to_string(), "#F59E0B".to_string()),
        ("surfaceLight".to_string(), "#FFFFFF".to_string()),
        ("surfaceDark".to_string(), "#0B0F19".to_string()),
        ("inkPrimary".to_string(), "#111827".to_string()),
        ("inkInverse".to_string(), "#FFFFFF".to_string()),
        ("borderLight".to_string(), "#E5E7EB".to_string()),
        ("borderDark".to_string(), "#1F2937".to_string()),
    ]);
    let surfaces: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "light": { "backgroundColor": "#FFFFFF", "color": "#111827", "borderColor": "#E5E7EB" },
        "dark": { "backgroundColor": "#0B0F19", "color": "#FFFFFF", "borderColor": "#1F2937" }
    }));
    let roles: HashMap<String, Style> = parse_theme_roles(serde_json::json!({
        "display": { "fontFamily": "Plus Jakarta Sans", "fontSize": "72px", "fontWeight": 800, "letterSpacing": "-1.5px" },
        "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 800 },
        "body": { "fontFamily": "Inter", "fontSize": "26px", "lineHeight": 1.5 },
        "mono": { "fontFamily": "JetBrains Mono", "fontSize": "22px", "fontVariantNumeric": "tabular-nums" }
    }));
    Theme {
        name: Some("broadcast".to_string()),
        colors,
        surfaces,
        roles,
        guardrails: None,
    }
}

/// Resolves `value["theme"]` in place (preset / `$ref` / inline), merges
/// `theme.*` color variables into `value["variables"]` (bare names only when
/// unset), and substitutes them across the project value.
///
/// Returns the resolved theme when present. Idempotent: an already-inlined
/// theme simply refreshes variable exposure.
pub fn resolve_theme_value(
    value: &mut serde_json::Value,
    base_dir: &Path,
) -> Result<Option<Theme>, String> {
    let theme_val = match value.get("theme") {
        None => return Ok(None),
        Some(v) if v.is_null() => return Ok(None),
        Some(v) => v.clone(),
    };
    // Decode the source without color expansion first to find its kind.
    let source: ThemeSource = serde_json::from_value(theme_val.clone())
        .map_err(|e| format!("invalid theme: {e}"))?;
    let theme = source.resolve_with_base(base_dir)?;
    // Publish variables: `theme.<name>` always; bare `<name>` only when unset.
    let mut theme_vars = theme.color_variables();
    let vars_obj = value
        .as_object_mut()
        .ok_or_else(|| "project root must be an object".to_string())?;
    let vars_map = vars_obj
        .entry("variables".to_string())
        .or_insert_with(|| serde_json::Value::Object(Default::default()));
    let vars_entries = vars_map
        .as_object_mut()
        .ok_or_else(|| "project.variables must be an object".to_string())?;
    for (k, v) in theme.color_variables() {
        vars_entries
            .entry(k.clone())
            .or_insert_with(|| serde_json::Value::String(v.clone()));
        let _ = (&mut theme_vars, k, v);
    }
    for (k, v) in &theme.colors {
        if !vars_entries.contains_key(k) {
            vars_entries.insert(k.clone(), serde_json::Value::String(v.clone()));
        }
    }
    // Substitute theme variables across the whole project (scenes, overlays,
    // templates) so `${theme.primary}` works in styles, svg, and attrs.
    let sub_vars: HashMap<String, String> = vars_entries
        .iter()
        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
        .collect();
    // Don't recurse into the theme definition itself (already concrete).
    if let Some(obj) = value.as_object_mut() {
        for (k, v) in obj.iter_mut() {
            if k == "theme" {
                continue;
            }
            crate::variables::substitute_variables(v, &sub_vars);
        }
    }
    // Normalize the stored theme to inline so typed parsing and validation
    // see guardrails without further file IO.
    let inline = serde_json::to_value(&theme).map_err(|e| format!("theme serialize: {e}"))?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("theme".to_string(), inline);
    }
    Ok(Some(theme))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme_json() -> serde_json::Value {
        serde_json::json!({
            "name": "studio-flat",
            "colors": {
                "primary": "#2563EB",
                "surfaceDark": "#090D16",
                "inkInverse": "#FFFFFF"
            },
            "surfaces": {
                "dark": { "backgroundColor": "${colors.surfaceDark}", "color": "${colors.inkInverse}" }
            },
            "roles": {
                "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 700 }
            },
            "guardrails": {
                "flatFirst": true,
                "forbiddenPairs": [
                    { "fg": "#2563EB", "bg": "#090D16", "reason": "Use #FFFFFF on dark" }
                ]
            }
        })
    }

    #[test]
    fn inline_theme_expands_color_refs() {
        let theme = Theme::from_value(&theme_json()).expect("theme parses");
        let dark = theme.surface_style("dark").expect("dark surface");
        assert_eq!(
            dark.background_color,
            crate::values::Color::parse("#090D16"),
            "surface bg expands ${{colors.surfaceDark}}"
        );
        assert_eq!(
            dark.color,
            crate::values::Color::parse("#FFFFFF"),
            "surface color expands"
        );
        let headline = theme.role_style("headline").expect("headline role");
        assert_eq!(
            headline.font_size,
            Some(crate::values::LengthPercentage::Points(48.0))
        );
    }

    #[test]
    fn theme_source_accepts_preset_ref_and_inline() {
        let preset: ThemeSource = serde_json::from_value(serde_json::json!("editorial-paper")).unwrap();
        assert!(matches!(preset, ThemeSource::Preset(_)));
        assert!(preset.resolved_inline().is_some());

        let reff: ThemeSource =
            serde_json::from_value(serde_json::json!({ "$ref": "brand.json" })).unwrap();
        assert!(matches!(reff, ThemeSource::Reference(_)));

        let inline: ThemeSource = serde_json::from_value(theme_json()).unwrap();
        match inline {
            ThemeSource::Inline(t) => assert_eq!(t.colors["primary"], "#2563EB"),
            _ => panic!("expected inline"),
        }
    }

    #[test]
    fn role_headline_applies_font_size_while_inline_style_overrides() {
        let theme = Theme::from_value(&theme_json()).expect("theme");
        let role_style = theme.role_style("headline").expect("headline");
        assert_eq!(
            role_style.font_size,
            Some(crate::values::LengthPercentage::Points(48.0))
        );
        // Inline wins: fill-missing keeps an explicit 20px over the role 48px.
        let mut node_style = crate::style::Style {
            font_size: Some(crate::values::LengthPercentage::Points(20.0)),
            ..Default::default()
        };
        crate::computed::fill_theme_missing(&mut node_style, role_style);
        assert_eq!(
            node_style.font_size,
            Some(crate::values::LengthPercentage::Points(20.0)),
            "inline style.fontSize overrides role"
        );
        let mut empty = crate::style::Style::default();
        crate::computed::fill_theme_missing(&mut empty, role_style);
        assert_eq!(
            empty.font_size,
            Some(crate::values::LengthPercentage::Points(48.0)),
            "role applies when inline absent"
        );
    }

    #[test]
    fn unknown_preset_errors() {
        let src = ThemeSource::Preset("nope".to_string());
        assert!(src.resolve_with_base(Path::new(".")).is_err());
    }
}
