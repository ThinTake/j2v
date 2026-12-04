//! Template-aware project loading.
//!
//! Drop-in replacement for
//! [`j2v_types::load_project_file`](j2v_types::load_project_file) that
//! additionally expands reusable node templates before typed parsing:
//!
//! 1. Read + bundle external scene `$ref`s (unchanged semantics).
//! 2. Extract `${variables}` and substitute into the raw tree.
//! 3. Load the template registry (explicit `"templates"` + auto-discovery).
//! 4. Substitute project variables into each template definition.
//! 5. Expand all custom tags into primitive nodes (slots, `{{ }}`).
//! 6. Substitute variables once more (post-expansion) + parse typed.
//!
//! Expansion always runs (even when the template registry is empty) so that
//! `={{ }}` reactive frame expressions are hoisted out of typed style fields.

use std::collections::HashMap;
use std::path::Path;

use crate::engine::create_engine;
use crate::error::{TemplateError, TemplateResult};
use crate::expander::expand_project_value;
use crate::registry::TemplateRegistry;

/// Statistics for a template-aware load.
#[derive(Debug, Default)]
pub struct TemplateLoadStats {
    pub templates_loaded: usize,
    pub templates_expanded: usize,
    pub nodes_generated: usize,
    pub warnings: Vec<String>,
}

/// Loads + template-expands a project file into a typed [`j2v_types::Project`].
pub fn load_project_with_templates(
    path: impl AsRef<Path>,
) -> TemplateResult<(j2v_types::Project, TemplateLoadStats)> {
    let p = path.as_ref();
    let raw = std::fs::read_to_string(p).map_err(|e| TemplateError::Io {
        path: p.display().to_string(),
        reason: e.to_string(),
    })?;
    let base_dir = p.parent().unwrap_or_else(|| Path::new("."));
    parse_project_with_templates(&raw, base_dir)
}

/// Parses + template-expands a raw project JSON string.
pub fn parse_project_with_templates(
    raw_json: &str,
    base_dir: &Path,
) -> TemplateResult<(j2v_types::Project, TemplateLoadStats)> {
    let mut val: serde_json::Value =
        serde_json::from_str(raw_json).map_err(|e| TemplateError::InvalidJson {
            path: "<project>".to_string(),
            reason: e.to_string(),
        })?;

    // 1. Bundle external scene refs (same semantics as j2v-types).
    val = j2v_types::bundle_project_value(&val, base_dir).map_err(|e| {
        TemplateError::InvalidDefinition {
            path: "<project>".to_string(),
            reason: e.to_string(),
        }
    })?;

    let (val, stats) = expand_project_value_full(val, base_dir)?;

    // 7. Typed parse (reuses the standard pipeline incl. computed styles).
    let expanded = serde_json::to_string(&val).map_err(|e| TemplateError::InvalidJson {
        path: "<project>".to_string(),
        reason: e.to_string(),
    })?;
    let project =
        j2v_types::parse_project_json_with_base_dir(&expanded, base_dir).map_err(|e| {
            TemplateError::InvalidDefinition {
                path: "<project>".to_string(),
                reason: format!("expanded project failed schema parse: {}", e),
            }
        })?;
    Ok((project, stats))
}

fn extract_variables(val: &serde_json::Value) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    if let Some(vars_obj) = val.get("variables").and_then(|v| v.as_object()) {
        for (k, v) in vars_obj {
            if let Some(s) = v.as_str() {
                vars.insert(k.clone(), s.to_string());
            } else if let Some(inner) = v.as_object() {
                if let Some(s) = inner.get("value").and_then(|val| val.as_str()) {
                    vars.insert(k.clone(), s.to_string());
                } else if let Some(n) = inner.get("value").and_then(|val| val.as_f64()) {
                    vars.insert(k.clone(), n.to_string());
                }
            } else if let Some(n) = v.as_f64() {
                vars.insert(k.clone(), n.to_string());
            }
        }
    }
    vars
}

fn parse_explicit_templates(
    val: &serde_json::Value,
) -> TemplateResult<HashMap<String, j2v_types::TemplateSource>> {
    match val.get("templates") {
        None => Ok(HashMap::new()),
        Some(t) => serde_json::from_value::<HashMap<String, j2v_types::TemplateSource>>(t.clone())
            .map_err(|e| TemplateError::InvalidDefinition {
                path: "<project>/templates".to_string(),
                reason: format!(
                    "invalid 'templates' map (use \"tag\": \"path.json\" or \"tag\": {{\"src\": ..., \"script\": ...}}): {}",
                    e
                ),
            }),
    }
}

/// Expands custom tags, substitutes `${variables}` (pre- and post-expansion),
/// and hoists `={{ }}` frame expressions on an already bundled project value.
pub fn expand_project_value_full(
    mut val: serde_json::Value,
    base_dir: &Path,
) -> TemplateResult<(serde_json::Value, TemplateLoadStats)> {
    // 1b. Resolve `theme` first so `theme.*` variables are available to
    // templates and `${}` substitution (preset / `$ref` / inline).
    // Failures surface as template errors so `validate` reports the path.
    match j2v_types::theme::resolve_theme_value(&mut val, base_dir) {
        Ok(_) => {}
        Err(e) => {
            return Err(TemplateError::InvalidDefinition {
                path: "<project>/theme".to_string(),
                reason: e,
            })
        }
    }
    // 2. Extract + substitute ${variables} (pre-expansion: caller attrs).
    let mut vars = extract_variables(&val);
    if !vars.is_empty() {
        j2v_types::substitute_variables(&mut val, &vars);
    }

    // 3. Load template registry (the shared engine already carries the
    // J2V stdlib + fragment() helper).
    let engine = create_engine();
    let explicit = parse_explicit_templates(&val)?;
    let mut registry = TemplateRegistry::load(&engine, &explicit, base_dir)?;

    let mut stats = TemplateLoadStats::default();
    stats.templates_loaded = registry.len();

    if !registry.is_empty() {
        // 4. Substitute project variables into template definitions.
        vars = extract_variables(&val);
        for loaded in registry.templates.values_mut() {
            if !vars.is_empty() {
                j2v_types::substitute_variables(&mut loaded.def.root, &vars);
                for frag in loaded.def.fragments.values_mut() {
                    j2v_types::substitute_variables(frag, &vars);
                }
            }
        }
    }

    // 5. Expand custom tags + hoist `={{ }}` frame expressions. Always
    // runs (even with zero templates): plain projects may still use
    // `={{ }}` / `onFrame`, which must be hoisted out of typed fields.
    let expand_stats = expand_project_value(&mut val, &registry, &engine, &vars, base_dir)?;
    stats.templates_expanded = expand_stats.templates_expanded;
    stats.nodes_generated = expand_stats.nodes_generated;
    stats.warnings = expand_stats
        .warnings
        .into_iter()
        .map(|w| {
            format!(
                "[{}] {} at {}{}",
                w.code,
                w.message,
                w.at,
                w.suggestion.map(|s| format!(" {}", s)).unwrap_or_default()
            )
        })
        .collect();

    // 6. Post-expansion variable pass (catches ${} emitted by templates).
    if !vars.is_empty() {
        j2v_types::substitute_variables(&mut val, &vars);
    }

    Ok((val, stats))
}
