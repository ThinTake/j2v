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
    let (project, template_stats) = j2v_template::load_project_with_templates(path)
        .map_err(|e| format_template_error(&e))?;

    let mut warnings: Vec<String> = template_stats.warnings.clone();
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

    let audio_cache = AudioCache::with_base_dir(base_dir);
    let bake_stats = j2v_template::bake_resolved_project(&mut resolved, &audio_cache)
        .map_err(|e| format_template_error(&e))?;
    if !json && bake_stats.nodes_baked > 0 {
        eprintln!(
            "\x1b[90m[templates] pre-baked {} dynamic node(s) across {} frame(s)\x1b[0m",
            bake_stats.nodes_baked, bake_stats.frames_baked
        );
        // Surface the warnings alongside bake info (dedup not needed).
        let _ = &mut warnings;
    }

    Ok(LoadedProject {
        project,
        template_stats,
        resolved,
        bake_stats,
        warnings,
    })
}

/// Renders a [`j2v_template::TemplateError`] as a one-line actionable message.
pub fn format_template_error(e: &j2v_template::TemplateError) -> String {
    format!("{}", e)
}
