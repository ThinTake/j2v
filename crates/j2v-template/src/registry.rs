//! Template discovery, loading, and registry.
//!
//! Resolution order (highest priority first):
//! 1. Explicit `"templates"` map in `project.json` (`tag -> path | {src, script}`).
//! 2. `<project_dir>/templates/<tag>.json` (project auto-discovered).
//! 3. `J2V_TEMPLATES_DIR` environment variable.
//! 4. `<exe_dir>/templates/<tag>.json` (shipped next to the `j2v` binary).
//! 5. `<exe_dir>/assets/templates/<tag>.json`.
//! 6. User data directory (`~/.local/share/j2v/templates` or `%LOCALAPPDATA%/j2v/templates`).
//! 7. Built-in embedded fallback templates (`devices`: iphone, android, desktop, computer, laptop, tablet, browser; `layout`: bento-grid, bento-card, bento-cards, stack, cluster; `scenes`: scene-split-explainer, scene-metric-monument, scene-code-walkthrough, scene-comparison-cards, scene-news-chyron, scene-quote-proof).
//!
//! A companion Rhai script is loaded from the `"script"` field when present,
//! otherwise from a sibling `<stem>.rhai` file when it exists.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rhai::AST;
use serde::{Deserialize, Serialize};

use crate::engine::{compile_helper_script, MAX_SCRIPT_BYTES};
use crate::error::{best_match, TemplateError, TemplateResult};
use crate::schema::{is_reserved_primitive_tag, TemplateDefinition};

/// Describes where a template was resolved from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TemplateSourceKind {
    Explicit,
    Project,
    Env,
    Bundled,
    User,
    Workspace,
    Builtin,
}

impl std::fmt::Display for TemplateSourceKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TemplateSourceKind::Explicit => write!(f, "explicit"),
            TemplateSourceKind::Project => write!(f, "project"),
            TemplateSourceKind::Env => write!(f, "env"),
            TemplateSourceKind::Bundled => write!(f, "bundled"),
            TemplateSourceKind::User => write!(f, "user"),
            TemplateSourceKind::Workspace => write!(f, "workspace"),
            TemplateSourceKind::Builtin => write!(f, "builtin"),
        }
    }
}

/// Metadata about a template prop for introspection and CLI output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplatePropInfo {
    pub name: String,
    pub prop_type: String,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_json::Value>,
}

/// Discovered template metadata for listing, searching, and MCP tooling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateDiscoveryInfo {
    pub tag: String,
    pub name: String,
    pub description: String,
    /// Discovery category (`"devices"`, `"layout"`, or `"general"` fallback).
    pub category: String,
    pub source_kind: TemplateSourceKind,
    pub source_path: String,
    pub props: Vec<TemplatePropInfo>,
    pub slots: Vec<String>,
}

/// Curated template categories with agent-facing descriptions.
///
/// Keep this vocabulary small: `devices` (device mockups with a screen slot),
/// `layout` (grid/flex composition primitives), `scenes` (full-viewport narrative
/// scene shells), and `general` (fallback for user/project templates that declare
/// no category).
pub static TEMPLATE_CATEGORIES: &[(&str, &str)] = &[
    (
        "devices",
        "Realistic device mockups with a customizable screen slot — phones, tablets, computers, and browser windows. Always prefer these over hand-building device frames from divs.",
    ),
    (
        "layout",
        "Composable layout primitives — bento grids, cards, and flex rows/columns. Always prefer these over hand-rolled grids or flex containers.",
    ),
    (
        "scenes",
        "Full-viewport narrative scene shells with safe-zone padding and named copy/visual/footer slots — split explainers, metric monuments, code walkthroughs, comparison cards, news chyrons, and quote proofs. Always prefer these over hand-building scene flex shells.",
    ),
    (
        "general",
        "Project-specific or uncategorized templates.",
    ),
];

/// Normalizes a raw `"category"` template field: lowercase, trimmed,
/// empty/missing → `"general"`.
pub fn normalize_category(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_lowercase()) {
        Some(c) if !c.is_empty() => c,
        _ => "general".to_string(),
    }
}

/// Agent-facing description for a category (generic fallback for user-defined ones).
pub fn category_description(category: &str) -> &'static str {
    let key = category.trim().to_lowercase();
    for (name, desc) in TEMPLATE_CATEGORIES {
        if *name == key {
            return desc;
        }
    }
    "User-defined template category."
}

/// Counts of each known category over a discovery set, in catalog order
/// (known categories first, then any user-defined ones alphabetically).
pub fn category_counts(infos: &[TemplateDiscoveryInfo]) -> Vec<(String, usize)> {
    use std::collections::HashMap;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for info in infos {
        *counts.entry(info.category.clone()).or_insert(0) += 1;
    }
    let mut ordered: Vec<(String, usize)> = Vec::new();
    for (name, _) in TEMPLATE_CATEGORIES {
        if let Some(n) = counts.remove(*name) {
            ordered.push((name.to_string(), n));
        }
    }
    let mut rest: Vec<(String, usize)> = counts.into_iter().collect();
    rest.sort_by(|a, b| a.0.cmp(&b.0));
    ordered.extend(rest);
    ordered
}

/// Embedded fallback templates compiled directly into the binary.
pub static BUILTIN_TEMPLATES: &[(&str, &str)] = &[
    ("iphone", include_str!("../../../templates/iphone.json")),
    ("android", include_str!("../../../templates/android.json")),
    ("desktop", include_str!("../../../templates/desktop.json")),
    ("computer", include_str!("../../../templates/computer.json")),
    ("laptop", include_str!("../../../templates/laptop.json")),
    ("tablet", include_str!("../../../templates/tablet.json")),
    ("browser", include_str!("../../../templates/browser.json")),
    ("bento-grid", include_str!("../../../templates/bento-grid.json")),
    ("bento-card", include_str!("../../../templates/bento-card.json")),
    ("bento-cards", include_str!("../../../templates/bento-cards.json")),
    ("stack", include_str!("../../../templates/stack.json")),
    ("cluster", include_str!("../../../templates/cluster.json")),
    ("scene-split-explainer", include_str!("../../../templates/scene-split-explainer.json")),
    ("scene-metric-monument", include_str!("../../../templates/scene-metric-monument.json")),
    ("scene-code-walkthrough", include_str!("../../../templates/scene-code-walkthrough.json")),
    ("scene-comparison-cards", include_str!("../../../templates/scene-comparison-cards.json")),
    ("scene-news-chyron", include_str!("../../../templates/scene-news-chyron.json")),
    ("scene-quote-proof", include_str!("../../../templates/scene-quote-proof.json")),
];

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

    pub fn to_discovery_info(&self, tag: &str, source_kind: TemplateSourceKind) -> TemplateDiscoveryInfo {
        let mut props: Vec<TemplatePropInfo> = self
            .def
            .props
            .iter()
            .map(|(name, spec)| TemplatePropInfo {
                name: name.clone(),
                prop_type: spec.prop_type.name().to_string(),
                required: spec.required,
                default: spec.default.clone(),
            })
            .collect();
        props.sort_by(|a, b| a.name.cmp(&b.name));

        TemplateDiscoveryInfo {
            tag: tag.to_string(),
            name: self.def.name.clone(),
            description: self.def.description.clone(),
            category: self.def.category.clone(),
            source_kind,
            source_path: self.source.clone(),
            props,
            slots: self.def.declared_slots(),
        }
    }
}

/// Resolves the list of candidate search directories in priority order.
pub fn standard_template_search_dirs(project_dir: Option<&Path>) -> Vec<(PathBuf, TemplateSourceKind)> {
    let mut candidates = Vec::new();

    // 1. Project-local directory
    if let Some(p) = project_dir {
        candidates.push((p.join("templates"), TemplateSourceKind::Project));
    }

    // 2. Explicit environment variable
    if let Ok(dir) = std::env::var("J2V_TEMPLATES_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed), TemplateSourceKind::Env));
        }
    }

    // 3. Adjacent to executable and executable subdirectories
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push((exe_dir.join("templates"), TemplateSourceKind::Bundled));
            candidates.push((exe_dir.join("assets").join("templates"), TemplateSourceKind::Bundled));
            // Target build directories during development
            candidates.push((exe_dir.join("..").join("templates"), TemplateSourceKind::Workspace));
            candidates.push((exe_dir.join("..").join("..").join("templates"), TemplateSourceKind::Workspace));
        }
    }

    // 4. Current working directory
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push((cwd.join("templates"), TemplateSourceKind::Workspace));
    }

    // 5. Cargo manifest root
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    candidates.push((manifest_dir.join("../../templates"), TemplateSourceKind::Workspace));
    candidates.push((manifest_dir.join("../../assets/templates"), TemplateSourceKind::Workspace));

    // 6. User / OS data directories
    if let Ok(appdata) = std::env::var("LOCALAPPDATA") {
        let trimmed = appdata.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed).join("j2v").join("templates"), TemplateSourceKind::User));
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed).join("j2v").join("templates"), TemplateSourceKind::User));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed).join(".local").join("share").join("j2v").join("templates"), TemplateSourceKind::User));
            candidates.push((PathBuf::from(trimmed).join("Library").join("Application Support").join("j2v").join("templates"), TemplateSourceKind::User));
        }
    }

    // Deduplicate existing directories while preserving priority order
    let mut unique_dirs = Vec::new();
    let mut seen_canonical = HashSet::new();

    for (dir, kind) in candidates {
        if dir.is_dir() {
            if let Ok(can) = dir.canonicalize() {
                if seen_canonical.insert(can) {
                    unique_dirs.push((dir, kind));
                }
            } else {
                unique_dirs.push((dir, kind));
            }
        }
    }

    unique_dirs
}

/// Registry of all templates available to a project load.
#[derive(Clone, Debug, Default)]
pub struct TemplateRegistry {
    pub templates: HashMap<String, LoadedTemplate>,
    pub builtins: HashMap<String, LoadedTemplate>,
}

impl TemplateRegistry {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty() && self.builtins.is_empty()
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn get(&self, tag: &str) -> Option<&LoadedTemplate> {
        self.templates.get(tag).or_else(|| self.builtins.get(tag))
    }

    /// Sorted tag names (for suggestions and `inspect` output).
    pub fn tags(&self) -> Vec<String> {
        let mut set = HashSet::new();
        set.extend(self.templates.keys().cloned());
        set.extend(self.builtins.keys().cloned());
        let mut tags: Vec<String> = set.into_iter().collect();
        tags.sort();
        tags
    }

    /// Suggests the closest known template tag for a typo.
    pub fn suggest(&self, tag: &str) -> Option<String> {
        let tags = self.tags();
        let tag_refs: Vec<&str> = tags.iter().map(|s| s.as_str()).collect();
        best_match(tag, &tag_refs, 3).map(|s| s.to_string())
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
            if is_reserved_primitive_tag(tag) {
                return Err(TemplateError::InvalidDefinition {
                    path: tag.clone(),
                    reason: format!(
                        "template tag '{}' shadows a built-in J2V primitive tag",
                        tag
                    ),
                });
            }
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

        // 3. Auto-discover J2V_TEMPLATES_DIR if set
        if let Ok(dir) = std::env::var("J2V_TEMPLATES_DIR") {
            let p = PathBuf::from(dir.trim());
            if p.is_dir() && p != project_templates {
                discover_dir(engine, &p, &mut registry, &explicit_paths)?;
            }
        }

        // 4. Auto-discover <exe_dir>/templates/ (shipped standard library).
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                let exe_templates = exe_dir.join("templates");
                if exe_templates != project_templates {
                    discover_dir(engine, &exe_templates, &mut registry, &explicit_paths)?;
                }
            }
        }

        // 5. Load built-in embedded fallback templates into `builtins`.
        for (tag, raw_json) in BUILTIN_TEMPLATES {
            if !registry.templates.contains_key(*tag) {
                if let Ok(loaded) = load_template_str(engine, tag, raw_json, &format!("<builtin>:{}", tag)) {
                    registry.builtins.insert(tag.to_string(), loaded);
                }
            }
        }

        Ok(registry)
    }

    /// Discovers all available templates across all supported paths and built-ins.
    pub fn discover_all(project_dir: Option<&Path>, engine: &rhai::Engine) -> Vec<TemplateDiscoveryInfo> {
        let mut results = Vec::new();
        let mut seen_tags = HashSet::new();

        let search_dirs = standard_template_search_dirs(project_dir);
        for (dir, kind) in search_dirs {
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(_) => continue,
            };
            let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
            paths.sort();

            for path in paths {
                let (candidate, stem) = if path.is_dir() {
                    let sub = path.join("template.json");
                    if sub.is_file() {
                        if let Some(stem) = path.file_name().and_then(|s| s.to_str()) {
                            (sub, stem.to_string())
                        } else {
                            continue;
                        }
                    } else {
                        continue;
                    }
                } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if stem.is_empty() || stem.starts_with('.') {
                            continue;
                        }
                        (path.clone(), stem.to_string())
                    } else {
                        continue;
                    }
                } else {
                    continue;
                };

                if seen_tags.insert(stem.clone()) {
                    if let Ok(loaded) = load_template_file(engine, &stem, &candidate, None, &dir) {
                        results.push(loaded.to_discovery_info(&stem, kind));
                    }
                }
            }
        }

        // Add built-in fallbacks not shadowed by on-disk templates
        for (tag, raw_json) in BUILTIN_TEMPLATES {
            if seen_tags.insert(tag.to_string()) {
                if let Ok(loaded) = load_template_str(engine, tag, raw_json, &format!("<builtin>:{}", tag)) {
                    results.push(loaded.to_discovery_info(tag, TemplateSourceKind::Builtin));
                }
            }
        }

        results.sort_by(|a, b| a.tag.cmp(&b.tag));
        results
    }

    /// Search available templates matching a query against tag, name, description, props, and slots.
    pub fn search(query: &str, project_dir: Option<&Path>, engine: &rhai::Engine) -> Vec<TemplateDiscoveryInfo> {
        let all = Self::discover_all(project_dir, engine);
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return all;
        }

        all.into_iter()
            .filter(|info| {
                info.tag.to_lowercase().contains(&q)
                    || info.name.to_lowercase().contains(&q)
                    || info.description.to_lowercase().contains(&q)
                    || info.props.iter().any(|p| p.name.to_lowercase().contains(&q))
                    || info.slots.iter().any(|s| s.to_lowercase().contains(&q))
            })
            .collect()
    }

    /// Inspect a single template by tag across all supported paths and built-ins.
    pub fn find_info(tag: &str, project_dir: Option<&Path>, engine: &rhai::Engine) -> Option<TemplateDiscoveryInfo> {
        let all = Self::discover_all(project_dir, engine);
        let tag_lower = tag.trim().to_lowercase();
        all.into_iter().find(|info| info.tag.to_lowercase() == tag_lower)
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
        if !j2v_types::is_contained_path(dir, &path) {
            continue;
        }
        if path.is_dir() {
            let candidate = path.join("template.json");
            if candidate.is_file() && j2v_types::is_contained_path(dir, &candidate) {
                if let Some(stem) = path.file_name().and_then(|s| s.to_str()) {
                    if !is_reserved_primitive_tag(stem)
                        && !registry.templates.contains_key(stem)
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
            if stem.is_empty() || stem.starts_with('.') || is_reserved_primitive_tag(stem) {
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

/// Parses and compiles a template from raw JSON string (e.g. for built-in templates).
fn load_template_str(
    engine: &rhai::Engine,
    tag: &str,
    raw: &str,
    source_label: &str,
) -> TemplateResult<LoadedTemplate> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| TemplateError::InvalidJson {
            path: source_label.to_string(),
            reason: e.to_string(),
        })?;
    let def = TemplateDefinition::parse(&value, tag, source_label)?;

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
        Some(compile_helper_script(engine, &combined, &script_label, &def.path)?)
    };

    Ok(LoadedTemplate {
        def,
        script_ast,
        source: source_label.to_string(),
    })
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

    // Resolve the companion Rhai script.
    let mut explicit_script = false;
    let script_path: Option<PathBuf> = if let Some(s) = script_override {
        explicit_script = true;
        Some(join_contained(base_dir, &s).ok_or_else(|| {
            TemplateError::InvalidDefinition {
                path: path.display().to_string(),
                reason: format!("template '{}' script '{}' escapes its directory", tag, s),
            }
        })?)
    } else if let Some(declared) = def.script_path.clone() {
        explicit_script = true;
        let parent = path.parent().unwrap_or(base_dir);
        Some(join_contained(parent, &declared).ok_or_else(|| {
            TemplateError::InvalidDefinition {
                path: path.display().to_string(),
                reason: format!("template '{}' script '{}' escapes its directory", tag, declared),
            }
        })?)
    } else {
        let sibling = path.with_extension("rhai");
        let parent = path.parent().unwrap_or(base_dir);
        if sibling.is_file() && j2v_types::is_contained_path(parent, &sibling) {
            Some(sibling)
        } else {
            None
        }
    };

    if let Some(sp) = script_path {
        if let Ok(meta) = std::fs::metadata(&sp) {
            if meta.len() > MAX_SCRIPT_BYTES as u64 {
                return Err(TemplateError::ScriptLimitExceeded {
                    at: def.path.clone(),
                    reason: format!(
                        "template script '{}' ({} bytes) exceeds maximum {} bytes",
                        sp.display(),
                        meta.len(),
                        MAX_SCRIPT_BYTES
                    ),
                });
            }
        }
        let src = std::fs::read_to_string(&sp).map_err(|e| TemplateError::Io {
            path: sp.display().to_string(),
            reason: e.to_string(),
        })?;
        def.script_source = Some(src);
        def.script_path = Some(sp.display().to_string());
    }

    // Compile inline + companion helpers into one function-only AST.
    // Note: explicit `script` / `scriptPath` sources reject top-level statements
    // via `compile_helper_script`, whereas auto-discovered sibling `<stem>.rhai`
    // files strip top-level statements via `clone_functions_only()` because they
    // intentionally double as `onFrame: "file:<stem>.rhai"` hooks (kept for
    // backward compatibility).
    let mut script_ast: Option<AST> = None;
    if let Some(inline) = &def.inline_script {
        if !inline.trim().is_empty() {
            let label = format!("{}:inlineScript", def.path);
            let ast = compile_helper_script(engine, inline, &label, &def.path)?;
            script_ast = Some(ast);
        }
    }
    if let Some(src) = &def.script_source {
        if !src.trim().is_empty() {
            let label = def.script_path.as_deref().unwrap_or(&def.path);
            let ast = if explicit_script {
                compile_helper_script(engine, src, label, &def.path)?
            } else {
                crate::engine::compile_script(engine, src, label, &def.path)?
                    .clone_functions_only()
            };
            script_ast = Some(match script_ast {
                Some(prev) => prev.merge(&ast),
                None => ast,
            });
        }
    }

    Ok(LoadedTemplate {
        def,
        script_ast,
        source: path.display().to_string(),
    })
}

/// Joins `rel` onto `base`, rejecting absolute paths, Windows prefixes,
/// `..` escapes, and symlink/junction escapes.
pub(crate) fn join_contained(base: &Path, rel: &str) -> Option<PathBuf> {
    j2v_types::join_contained(base, rel)
}
