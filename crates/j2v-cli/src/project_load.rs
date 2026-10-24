//! Template-aware project loading shared by all CLI commands.
//!
//! Drop-in pipeline used by `render`, `frame`, `strip`, `duration`,
//! `inspect`, and `validate`:
//!
//! 1. Load + expand reusable node templates (`j2v-template`).
//! 2. Resolve the DAG timeline (`j2v-timeline`).
//! 3. Pre-bake node-scoped frame scripts (`={{ ... }}` / `onFrame`) for the
//!    exact frames each dynamic node is active in — after any `--fps`
//!    override, before any Skia rendering.

use std::path::Path;

use j2v_audio::AudioCache;
use j2v_timeline::types::ResolvedProject;
use j2v_types::Project;

/// Bundled + template-expanded validation tree plus diagnostics.
pub struct ValidationTree {
    /// Value to run core validation against (expanded when possible).
    pub target: serde_json::Value,
    /// The expanded tree (`None` when expansion failed/skipped).
    pub expanded: Option<serde_json::Value>,
    /// Template usage + expansion diagnostics.
    pub template_issues: Vec<j2v_types::ValidationError>,
    /// Registry used (for suppressing stale unknown-tag warnings).
    pub registry: j2v_template::TemplateRegistry,
    /// Whether the registry loaded cleanly.
    pub registry_ok: bool,
}

/// Bundles `$ref`s, loads the template registry, checks template usage,
/// and expands (always — `={{ }}`/`onFrame` hoisting must run so typed
/// fields parse). Used by `validate` and by the `frame`/`strip`
/// pre-validation so all commands agree on what "valid" means.
pub fn prepare_validation_tree_from_value(
    val: &serde_json::Value,
    base_dir: &Path,
) -> ValidationTree {
    let target_val = j2v_types::bundle_project_value(val, base_dir)
        .unwrap_or_else(|_| val.clone());

    let engine = j2v_template::create_engine();
    let mut template_issues = Vec::new();
    let mut expanded_val = None;

    let explicit: std::collections::HashMap<String, j2v_types::TemplateSource> =
        match target_val.get("templates") {
            None => Default::default(),
            Some(t) => serde_json::from_value(t.clone()).unwrap_or_default(),
        };
    let (registry, registry_ok) =
        match j2v_template::TemplateRegistry::load(&engine, &explicit, base_dir) {
            Ok(r) => (r, true),
            Err(e) => {
                template_issues.push(e.to_validation_error());
                (j2v_template::TemplateRegistry::default(), false)
            }
        };

    if registry_ok {
        template_issues.extend(j2v_template::check_template_usage(&target_val, &registry));
        let mut to_expand = target_val.clone();
        match j2v_template::expander::expand_project_value(
            &mut to_expand,
            &registry,
            &engine,
            &Default::default(),
            base_dir,
        ) {
            Ok(stats) => {
                for w in stats.warnings {
                    template_issues.push(j2v_types::ValidationError {
                        path: w.at,
                        message: w.message,
                        severity: j2v_types::ValidationSeverity::Warning,
                        suggestion: w.suggestion,
                        scene: None,
                        scene_index: None,
                        node_id: None,
                        node_tag: None,
                    });
                }
                expanded_val = Some(to_expand);
            }
            Err(e) => {
                let owned = matches!(
                    e.code(),
                    "template-missing-prop"
                        | "template-prop-type"
                        | "template-unknown-prop"
                        | "template-unknown-slot"
                );
                if !owned {
                    template_issues.push(e.to_validation_error());
                }
            }
        }
    }

    let target = expanded_val.clone().unwrap_or_else(|| target_val.clone());
    ValidationTree {
        target,
        expanded: expanded_val,
        template_issues,
        registry,
        registry_ok,
    }
}

/// File-based wrapper around [`prepare_validation_tree_from_value`].
pub fn prepare_validation_tree(path: &Path) -> Result<ValidationTree, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read project file: {}", e))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {}", e))?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    Ok(prepare_validation_tree_from_value(&val, base_dir))
}

/// Merges template diagnostics into a core validation report, suppressing
/// stale unknown-tag warnings for registered templates when expansion
/// failed (their usages are reported with better paths already).
pub fn merge_validation_report(
    mut report: j2v_types::ValidationReport,
    tree: &ValidationTree,
) -> j2v_types::ValidationReport {
    if tree.expanded.is_none() && tree.registry_ok && !tree.registry.is_empty() {
        report.warnings.retain(|w| {
            if !w.message.starts_with("Unknown node tag") {
                return true;
            }
            match &w.node_tag {
                Some(t) => tree.registry.get(t).is_none(),
                None => true,
            }
        });
    }
    for issue in &tree.template_issues {
        match issue.severity {
            j2v_types::ValidationSeverity::Error => {
                report.errors.push(issue.clone());
                report.success = false;
            }
            j2v_types::ValidationSeverity::Warning => report.warnings.push(issue.clone()),
        }
    }
    report
}

/// A fully loaded project: typed tree + resolved timeline.
pub struct LoadedProject {
    pub project: Project,
    /// Template discovery/expansion summary (empty when unused).
    pub template_stats: j2v_template::TemplateLoadStats,
    pub resolved: ResolvedProject,
    /// Frame pre-bake summary (zero nodes when no dynamics).
    pub bake_stats: j2v_template::BakeStats,
    /// Non-fatal template warnings (unknown props/slots) for display.
    pub warnings: Vec<String>,
}

/// Loads `path` with template expansion and resolves the timeline without
/// frame pre-baking. Used by metadata commands (`duration`, `inspect`) that
/// do not need baked frames and should not decode audio.
pub fn load_and_resolve(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
) -> Result<LoadedProject, String> {
    let (project, template_stats) = j2v_template::load_project_with_templates(path)
        .map_err(|e| format_template_error(&e))?;

    let warnings: Vec<String> = template_stats.warnings.clone();
    if !json {
        for w in &warnings {
            eprintln!("\x1b[1;33m⚠ template: {}\x1b[0m", w);
        }
        if template_stats.templates_expanded > 0 {
            eprintln!(
                "\x1b[90m[templates] {} loaded, {} expanded, {} nodes generated\x1b[0m",
                template_stats.templates_loaded,
                template_stats.templates_expanded,
                template_stats.nodes_generated
            );
        }
    }

    let mut resolved =
        j2v_timeline::resolve_project(&project).map_err(|e| format!("Timeline resolution error: {}", e))?;
    if let Some(fps) = fps_override {
        resolved.fps = fps.max(1);
    }

    Ok(LoadedProject {
        project,
        template_stats,
        resolved,
        bake_stats: j2v_template::BakeStats::default(),
        warnings,
    })
}

/// Loads `path` with template expansion, resolves the timeline, and
/// pre-bakes frame dynamics. `fps_override` mirrors `render --fps`.
/// On template warnings, messages are collected (not printed) when `json`
/// is true; otherwise they are printed to stderr immediately.
pub fn load_resolve_and_bake(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
) -> Result<LoadedProject, String> {
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut loaded = load_and_resolve(path, fps_override, json)?;

    let audio_cache = AudioCache::with_base_dir(base_dir);
    let bake_stats = j2v_template::bake_resolved_project(&mut loaded.resolved, &audio_cache)
        .map_err(|e| format_template_error(&e))?;
    if !json && bake_stats.nodes_baked > 0 {
        eprintln!(
            "\x1b[90m[templates] pre-baked {} dynamic node(s) across {} frame(s)\x1b[0m",
            bake_stats.nodes_baked, bake_stats.frames_baked
        );
    }
    loaded.bake_stats = bake_stats;

    Ok(loaded)
}

/// Renders a [`j2v_template::TemplateError`] as a one-line actionable message.
pub fn format_template_error(e: &j2v_template::TemplateError) -> String {
    format!("{}", e)
}
