//! Template discovery, loading, and registry.
//!
//! Resolution order (highest priority first):
//! 1. Explicit `"templates"` map in `project.json` (`tag -> path | {src, script}`).
//! 2. `<project_dir>/templates/<tag>.json` (auto-discovered).
//! 3. `<exe_dir>/templates/<tag>.json` (shipped with the `j2v` binary).
//!
//! A companion Rhai script is loaded from the `"script"` field when present,
//! otherwise from a sibling `<stem>.rhai` file when it exists.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use rhai::AST;

use crate::engine::compile_script;
use crate::error::{best_match, TemplateError, TemplateResult};
use crate::schema::TemplateDefinition;

/// One loaded template: definition + compiled Rhai helper script (if any).
#[derive(Clone, Debug)]
pub struct LoadedTemplate {
    pub def: TemplateDefinition,
    /// Combined compiled Rhai source (`inlineScript` + companion script).
    /// Available to every `{{ ... }}` / `={{ ... }}` / `onFrame` evaluation
    /// of this template's instances (function definitions only — the AST is
    /// never evaluated for side effects at load).
    pub script_ast: Option<AST>,
    /// Where this template was loaded from (for diagnostics).
    pub source: String,
}

impl LoadedTemplate {
    pub fn combined_script(&self) -> Option<String> {
        let mut combined = String::new();
        if let Some(inline) = &self.def.inline_script {
            combined.push_str(inline);
            combined.push('\n');
        }
        if let Some(src) = &self.def.script_source {
            combined.push_str(src);
            combined.push('\n');
        }
        if combined.trim().is_empty() {
            None
        } else {
            Some(combined)
        }
    }
}

/// Registry of all templates available to a project load.
#[derive(Clone, Debug, Default)]
pub struct TemplateRegistry {
    pub templates: HashMap<String, LoadedTemplate>,
}

impl TemplateRegistry {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn get(&self, tag: &str) -> Option<&LoadedTemplate> {
        self.templates.get(tag)
    }

    /// Sorted tag names (for suggestions and `inspect` output).
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.templates.keys().cloned().collect();
        tags.sort();
        tags
    }

    /// Suggests the closest known template tag for a typo.
    pub fn suggest(&self, tag: &str) -> Option<String> {
        let tags: Vec<&str> = self.templates.keys().map(|s| s.as_str()).collect();
        best_match(tag, &tags, 3).map(|s| s.to_string())
    }

    /// Loads templates for a project.
    ///
    /// - `explicit`: the `"templates"` map from `project.json`.
    /// - `project_dir`: directory containing the project file.
    pub fn load(
        engine: &rhai::Engine,
        explicit: &HashMap<String, j2v_types::TemplateSource>,
        project_dir: &Path,
    ) -> TemplateResult<Self> {
        let mut registry = TemplateRegistry::default();

        // 1. Explicit registrations win over everything.
        let mut explicit_paths: HashMap<String, PathBuf> = HashMap::new();
        for (tag, source) in explicit {
            let (src, script_override) = match source {
                j2v_types::TemplateSource::Path(p) => (p.clone(), None),
                j2v_types::TemplateSource::Detailed { src, script } => {
                    (src.clone(), script.clone())
                }
            };
            let resolved = join_contained(project_dir, &src).ok_or_else(|| {
                TemplateError::InvalidDefinition {
                    path: src.clone(),
                    reason: format!(
                        "template '{}' path '{}' escapes the project directory",
                        tag, src
                    ),
                }
            })?;
            let loaded = load_template_file(engine, tag, &resolved, script_override, project_dir)?;
            explicit_paths.insert(tag.clone(), resolved);
            registry.templates.insert(tag.clone(), loaded);
        }

        // 2. Auto-discover <project_dir>/templates/.
        let project_templates = project_dir.join("templates");
        discover_dir(engine, &project_templates, &mut registry, &explicit_paths)?;

        // 3. Auto-discover <exe_dir>/templates/ (shipped standard library).
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                let exe_templates = exe_dir.join("templates");
                if exe_templates != project_templates {
                    discover_dir(engine, &exe_templates, &mut registry, &explicit_paths)?;
                }
            }
        }

        Ok(registry)
    }
}

/// Scans `dir` for `<tag>.json` (and `<tag>/template.json`) files, loading
/// any tag not already registered. `claimed` maps tags to their canonical
/// source path so explicit registrations are never shadowed.
fn discover_dir(
    engine: &rhai::Engine,
    dir: &Path,
    registry: &mut TemplateRegistry,
    claimed: &HashMap<String, PathBuf>,
) -> TemplateResult<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()), // Missing templates/ dir is fine.
    };
    // Deterministic order so shadowing is predictable.
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();

    for path in paths {
        if path.is_dir() {
            let candidate = path.join("template.json");
            if candidate.is_file() {
                if let Some(stem) = path.file_name().and_then(|s| s.to_str()) {
                    if !registry.templates.contains_key(stem)
                        && !shadowed(stem, &candidate, claimed)
                    {
                        let loaded = load_template_file(engine, stem, &candidate, None, dir)?;
                        registry.templates.insert(stem.to_string(), loaded);
                    }
                }
            }
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if stem.is_empty() || stem.starts_with('.') {
                continue;
            }
            if registry.templates.contains_key(stem) || shadowed(stem, &path, claimed) {
                continue;
            }
            let loaded = load_template_file(engine, stem, &path, None, dir)?;
            registry.templates.insert(stem.to_string(), loaded);
        }
    }
    Ok(())
}

fn shadowed(tag: &str, candidate: &Path, claimed: &HashMap<String, PathBuf>) -> bool {
    if let Some(existing) = claimed.get(tag) {
        if let (Ok(a), Ok(b)) = (existing.canonicalize(), candidate.canonicalize()) {
            return a != b;
        }
        return true;
    }
    false
}

/// Loads + validates one template file, compiling its Rhai helpers.
fn load_template_file(
    engine: &rhai::Engine,
    tag: &str,
    path: &Path,
    script_override: Option<String>,
    base_dir: &Path,
) -> TemplateResult<LoadedTemplate> {
    let raw = std::fs::read_to_string(path).map_err(|e| TemplateError::Io {
        path: path.display().to_string(),
        reason: e.to_string(),
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| TemplateError::InvalidJson {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;
    let mut def =
        TemplateDefinition::parse(&value, tag, &path.display().to_string())?;

    // Apply project-level ${variables} inside the template file now, so
    // template authors can share the project theme.
    // (Done by the caller via `apply_variables`; kept here as a no-op hook.)

    // Resolve the companion Rhai script.
    let script_path: Option<PathBuf> = if let Some(s) = script_override {
        Some(join_contained(base_dir, &s).ok_or_else(|| {
            TemplateError::InvalidDefinition {
                path: path.display().to_string(),
                reason: format!("template '{}' script '{}' escapes its directory", tag, s),
            }
        })?)
    } else if let Some(declared) = def.script_path.clone() {
        let parent = path.parent().unwrap_or(base_dir);
        Some(join_contained(parent, &declared).ok_or_else(|| {
            TemplateError::InvalidDefinition {
                path: path.display().to_string(),
                reason: format!("template '{}' script '{}' escapes its directory", tag, declared),
            }
        })?)
    } else {
        let sibling = path.with_extension("rhai");
        if sibling.is_file() {
            Some(sibling)
        } else {
            None
        }
    };

    if let Some(sp) = script_path {
        let src = std::fs::read_to_string(&sp).map_err(|e| TemplateError::Io {
            path: sp.display().to_string(),
            reason: e.to_string(),
        })?;
        def.script_source = Some(src);
        def.script_path = Some(sp.display().to_string());
    }

    // Compile inline + companion helpers into one AST.
    let mut combined = String::new();
    if let Some(inline) = &def.inline_script {
        combined.push_str(inline);
        combined.push('\n');
    }
    if let Some(src) = &def.script_source {
        combined.push_str(src);
        combined.push('\n');
    }
    let script_ast = if combined.trim().is_empty() {
        None
    } else {
        let script_label = def
            .script_path
            .clone()
            .unwrap_or_else(|| format!("{}:inlineScript", def.path));
        Some(compile_script(engine, &combined, &script_label, &def.path)?)
    };

    Ok(LoadedTemplate {
        def,
        script_ast,
        source: path.display().to_string(),
    })
}

/// Joins `rel` onto `base`, rejecting absolute paths and `..` escapes.
/// Returns the joined path (not necessarily canonicalized — callers
/// canonicalize when the file must exist).
pub(crate) fn join_contained(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return None;
    }
    // Lexical containment check: no `..` may escape the base.
    let mut depth: i32 = 0;
    for comp in rel_path.components() {
        match comp {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir | Component::Prefix(_) | Component::RootDir => {}
        }
    }
    Some(base.join(rel_path))
}
