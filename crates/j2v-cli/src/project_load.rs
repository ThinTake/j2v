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

use j2v_audio::{ensure_word_timings, AlignOverrides, AudioCache, TtsManager};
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
    /// Per-scene origin files parallel to `target["scenes"]`:
    /// `Some("scenes/foo.json")` for inlined `$ref`s, `None` for inline
    /// scenes (which live in `main_file`).
    pub scene_sources: Vec<Option<String>>,
    /// Project file name (e.g. `"project.json"`) used as the origin file
    /// for inline scenes and project-level issues.
    pub main_file: Option<String>,
    /// Original 0-based scene indices when validation was filtered to a subset
    /// via `--scenes` / `scenes` (`filtered_idx -> original_idx`).
    pub scene_index_map: Option<Vec<usize>>,
}

/// Validates `--align-mode` / `alignMode` overrides.
pub fn normalize_align_mode(raw: &str) -> Result<String, String> {
    let norm = raw.trim().to_ascii_lowercase();
    match norm.as_str() {
        "auto" | "estimate" | "none" | "off" | "forced" | "required" => Ok(norm),
        _ => Err(format!(
            "Invalid alignMode '{}'. Expected one of: auto, estimate, off (or none), required (or forced).",
            raw
        )),
    }
}

/// Flattens comma-separated scene selectors into clean trimmed tokens.
pub fn expand_scene_specs(specs: &[String]) -> Vec<String> {
    specs
        .iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when every scene selector token can be resolved purely by index/range/`all`
/// without needing to read scene IDs from external `$ref` files first.
fn specs_are_positional_only(tokens: &[String]) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|tok| {
            tok.eq_ignore_ascii_case("all")
                || tok.parse::<usize>().is_ok()
                || parse_inclusive_range(tok).is_some()
        })
}

fn parse_inclusive_range(tok: &str) -> Option<(usize, usize)> {
    let (start_s, end_s) = if let Some(pair) = tok.split_once("..=") {
        pair
    } else if let Some(pair) = tok.split_once("..") {
        pair
    } else {
        return None;
    };
    let start = start_s.trim().parse::<usize>().ok()?;
    let end = end_s.trim().parse::<usize>().ok()?;
    Some((start, end))
}

/// Resolves scene selectors (`"0"`, `"0..4"`, `"0..=4"`, `"intro"`, `"all"`)
/// into deduplicated 0-based indices preserving selection order.
pub fn resolve_scene_selection(
    scene_ids: &[Option<&str>],
    specs: &[String],
) -> Result<Vec<usize>, String> {
    let tokens = expand_scene_specs(specs);
    if tokens.is_empty() {
        return Err("Scene filter cannot be empty".to_string());
    }
    let len = scene_ids.len();
    if len == 0 {
        return Err("Project contains no scenes to select".to_string());
    }

    let mut out = Vec::new();
    let mut push_unique = |idx: usize| {
        if !out.contains(&idx) {
            out.push(idx);
        }
    };

    for tok in tokens {
        if tok.eq_ignore_ascii_case("all") {
            for idx in 0..len {
                push_unique(idx);
            }
            continue;
        }
        if let Some((start, end)) = parse_inclusive_range(&tok) {
            if start > end || end >= len {
                return Err(format!(
                    "Scene range '{}' is out of bounds for {} scene(s) (valid indices 0..={})",
                    tok,
                    len,
                    len - 1
                ));
            }
            for idx in start..=end {
                push_unique(idx);
            }
            continue;
        }
        if let Ok(idx) = tok.parse::<usize>() {
            if idx < len {
                push_unique(idx);
                continue;
            }
            // Fall through to ID check in case a scene actually has numeric ID > len,
            // though normally out-of-range index should report clearly.
            if let Some(found) = scene_ids
                .iter()
                .position(|id| id.is_some_and(|s| s.eq_ignore_ascii_case(&tok)))
            {
                push_unique(found);
                continue;
            }
            return Err(format!(
                "Scene index '{}' is out of bounds (project has {} scene(s), 0..={})",
                tok,
                len,
                len - 1
            ));
        }

        if let Some(found) = scene_ids
            .iter()
            .position(|id| id.is_some_and(|s| s.eq_ignore_ascii_case(&tok)))
        {
            push_unique(found);
        } else {
            let known: Vec<&str> = scene_ids.iter().flatten().copied().collect();
            return Err(format!(
                "Scene '{}' not found. Known scene IDs: {:?}",
                tok, known
            ));
        }
    }

    Ok(out)
}

/// File name of a project path for `file` provenance
/// (e.g. `.../project.json` -> `"project.json"`).
pub fn main_file_label(path: &Path) -> Option<String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
}

/// Bundles `$ref`s, loads the template registry, checks template usage,
/// and expands (always — `={{ }}`/`onFrame` hoisting must run so typed
/// fields parse). Used by `validate` and by the `frame`/`strip`
/// pre-validation so all commands agree on what "valid" means.
///
/// `main_file` is the project file name recorded as the origin of inline
/// scenes and project-level issues (pass `main_file_label(path)`).
pub fn prepare_validation_tree_from_value_with_files(
    val: &serde_json::Value,
    base_dir: &Path,
    main_file: Option<&str>,
) -> ValidationTree {
    prepare_validation_tree_from_value_with_options(val, base_dir, main_file, None)
        .expect("unfiltered validation tree preparation cannot fail scene filter")
}

/// Variant of [`prepare_validation_tree_from_value_with_files`] that optionally
/// scopes bundling/expansion/validation to selected scenes (`scene_filters`).
pub fn prepare_validation_tree_from_value_with_options(
    val: &serde_json::Value,
    base_dir: &Path,
    main_file: Option<&str>,
    scene_filters: Option<&[String]>,
) -> Result<ValidationTree, String> {
    let filter_tokens = scene_filters.map(expand_scene_specs).filter(|t| !t.is_empty());
    let mut scene_index_map: Option<Vec<usize>> = None;
    let container_key = if val.get("images").and_then(|v| v.as_array()).is_some()
        && val.get("scenes").and_then(|v| v.as_array()).is_none()
    {
        "images"
    } else {
        "scenes"
    };

    let mut prefiltered_val;
    let bundle_input = if let Some(ref tokens) = filter_tokens {
        if specs_are_positional_only(tokens) {
            if let Some(arr) = val.get(container_key).and_then(|v| v.as_array()) {
                let raw_ids: Vec<Option<&str>> = arr
                    .iter()
                    .map(|s| s.get("id").and_then(|v| v.as_str()))
                    .collect();
                let indices = resolve_scene_selection(&raw_ids, tokens)?;
                prefiltered_val = val.clone();
                let subset: Vec<serde_json::Value> =
                    indices.iter().filter_map(|&i| arr.get(i).cloned()).collect();
                prefiltered_val[container_key] = serde_json::Value::Array(subset);
                scene_index_map = Some(indices);
                &prefiltered_val
            } else {
                val
            }
        } else {
            val
        }
    } else {
        val
    };

    let mut bundled = j2v_types::bundle_project_value_with_provenance(bundle_input, base_dir);
    if let Some(ref tokens) = filter_tokens {
        if scene_index_map.is_none() {
            if let Some(arr) = bundled
                .value
                .get(container_key)
                .and_then(|v| v.as_array())
                .cloned()
            {
                let ids: Vec<Option<&str>> = arr
                    .iter()
                    .map(|s| s.get("id").and_then(|v| v.as_str()))
                    .collect();
                let indices = resolve_scene_selection(&ids, tokens)?;
                let subset_items: Vec<serde_json::Value> =
                    indices.iter().filter_map(|&i| arr.get(i).cloned()).collect();
                let subset_sources: Vec<Option<String>> = indices
                    .iter()
                    .map(|&i| bundled.scene_sources.get(i).cloned().flatten())
                    .collect();
                bundled.value[container_key] = serde_json::Value::Array(subset_items);
                bundled.scene_sources = subset_sources;
                scene_index_map = Some(indices);
            } else {
                return Err(format!(
                    "Project contains no {} array to filter",
                    container_key
                ));
            }
        }
    }

    let mut target_val = bundled.value;
    let mut scene_sources = bundled.scene_sources;
    let main = main_file.map(|s| s.to_string());

    // Phase 9: load external `theme: {"$ref": "brand.json"}` relative to the
    // project file, publish `theme.*` variables, and normalize to inline so
    // validation sees guardrails. Failures become validation errors.
    let mut theme_error: Option<String> = None;
    match j2v_types::theme::resolve_theme_value(&mut target_val, base_dir) {
        Ok(_) => {}
        Err(e) => {
            theme_error = Some(e);
        }
    }

    let engine = j2v_template::create_engine();
    let mut template_issues = bundled.issues;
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
                        file: None,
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
    if expanded_val.is_some() {
        scene_sources = remap_sources(&target, &target_val, &scene_sources);
    }
    if let Some(msg) = theme_error {
        // Surface theme load failures without hiding other issues.
        template_issues.push(j2v_types::ValidationError {
            path: "/theme".to_string(),
            message: format!("Theme reference error: {}", msg),
            severity: j2v_types::ValidationSeverity::Error,
            suggestion: Some("Ensure the theme preset name or $ref path is correct and relative to the project file.".to_string()),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
            file: None,
        });
    }
    let mut tree = ValidationTree {
        target,
        expanded: expanded_val,
        template_issues,
        registry,
        registry_ok,
        scene_sources,
        main_file: main.clone(),
        scene_index_map,
    };
    // Disjoint field borrows: issues mutably, provenance immutably.
    annotate_issues_in_place(
        &mut tree.template_issues,
        &tree.target,
        &tree.scene_sources,
        &tree.main_file,
    );
    Ok(tree)
}

/// Shared CLI/MCP project validation pipeline with optional `alignMode` override
/// and `scenes` subset filtering.
pub fn validate_project_value_with_options(
    val: &serde_json::Value,
    base_dir: &Path,
    main_file: Option<&str>,
    align_mode: Option<&str>,
    scenes: Option<&[String]>,
    config_path: Option<&Path>,
) -> Result<(j2v_types::ValidationReport, ValidationTree), String> {
    let mut align = AlignOverrides::from_env();
    if let Some(raw_mode) = align_mode {
        align.mode = Some(normalize_align_mode(raw_mode)?);
    }
    if let Some(cfg) = config_path {
        align.config_path = Some(cfg.to_path_buf());
    }

    let tree = prepare_validation_tree_from_value_with_options(
        val,
        base_dir,
        main_file,
        scenes,
    )?;
    let mut report = j2v_types::validate_project_value_with_sources(
        &tree.target,
        &tree.scene_sources,
        main_file,
    );
    report = merge_validation_report(report, &tree, base_dir, &align);
    crate::commands::validate::append_animation_name_warnings(&mut report, &tree.target);
    remap_report_scene_indices(&mut report, &tree);
    Ok((report, tree))
}

/// Maps filtered validation issue `scene_index` values and `/scenes/<n>` paths
/// back to the original `project.json` scene indices when `scenes` filtering was active.
pub fn remap_report_scene_indices(report: &mut j2v_types::ValidationReport, tree: &ValidationTree) {
    let Some(ref map) = tree.scene_index_map else {
        return;
    };
    let remap_issue = |issue: &mut j2v_types::ValidationError| {
        if let Some(filtered_idx) = issue.scene_index {
            if let Some(&orig_idx) = map.get(filtered_idx) {
                issue.scene_index = Some(orig_idx);
            }
        }
        for prefix in ["/scenes/", "/images/"] {
            if let Some(rest) = issue.path.strip_prefix(prefix) {
                let mut parts = rest.splitn(2, '/');
                if let Some(idx_str) = parts.next() {
                    if let Ok(filtered_idx) = idx_str.parse::<usize>() {
                        if let Some(&orig_idx) = map.get(filtered_idx) {
                            issue.path = match parts.next() {
                                Some(tail) => format!("{}{}/{}", prefix, orig_idx, tail),
                                None => format!("{}{}", prefix, orig_idx),
                            };
                        }
                    }
                }
                break;
            }
        }
    };
    for err in &mut report.errors {
        remap_issue(err);
    }
    for w in &mut report.warnings {
        remap_issue(w);
    }
}

/// Legacy entry point (no file provenance for inline scenes).
pub fn prepare_validation_tree_from_value(
    val: &serde_json::Value,
    base_dir: &Path,
) -> ValidationTree {
    prepare_validation_tree_from_value_with_files(val, base_dir, None)
}

/// File-based wrapper around [`prepare_validation_tree_from_value`].
/// Records the project file name so inline-scene issues carry `file`.
pub fn prepare_validation_tree(path: &Path) -> Result<ValidationTree, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read project file: {}", e))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {}", e))?;
    let base_dir = j2v_types::project_base_dir(path);
    Ok(prepare_validation_tree_from_value_with_files(
        &val,
        base_dir,
        main_file_label(path).as_deref(),
    ))
}

/// Re-aligns per-scene sources after template expansion. Expansion
/// preserves scene order, so same-length trees reuse sources as-is;
/// otherwise sources are remapped by scene `id` (new scenes without a
/// match fall back to the main file).
fn remap_sources(
    expanded: &serde_json::Value,
    bundled: &serde_json::Value,
    sources: &[Option<String>],
) -> Vec<Option<String>> {
    let bundled_scenes = bundled.get("scenes").and_then(|v| v.as_array());
    let expanded_scenes = expanded.get("scenes").and_then(|v| v.as_array());
    let (Some(b), Some(e)) = (bundled_scenes, expanded_scenes) else {
        return sources.to_vec();
    };
    if b.len() == e.len() {
        return sources.to_vec();
    }
    let mut by_id: std::collections::HashMap<&str, Option<String>> =
        std::collections::HashMap::new();
    for (scene, src) in b.iter().zip(sources.iter()) {
        if let Some(id) = scene.get("id").and_then(|v| v.as_str()) {
            by_id.insert(id, src.clone());
        }
    }
    e.iter()
        .map(|scene| {
            scene
                .get("id")
                .and_then(|v| v.as_str())
                .and_then(|id| by_id.get(id).cloned())
                .unwrap_or(None)
        })
        .collect()
}

/// Appends [`j2v_render::ShaderDiagnostic`] items as validation errors on `report`.
fn push_shader_diagnostics(
    report: &mut j2v_types::ValidationReport,
    diags: Vec<j2v_render::ShaderDiagnostic>,
) {
    for diag in diags {
        report.errors.push(j2v_types::ValidationError {
            path: diag.path,
            message: diag.message,
            severity: j2v_types::ValidationSeverity::Error,
            suggestion: Some(
                "Fix the GLSL/SkSL shader syntax or uniform types before rendering.".to_string(),
            ),
            scene: diag.scene_id,
            scene_index: diag.scene_index,
            node_id: diag.node_id,
            node_tag: diag.node_tag,
            file: None,
        });
    }
    report.success = report.errors.is_empty();
}

/// Normalizes pre-render and runtime [`j2v_render::ShaderDiagnostic`] items into the
/// shared `--json` error payload (`{ success: false, error, shaderErrors }`).
pub fn shader_error_payload(diags: &[j2v_render::ShaderDiagnostic]) -> serde_json::Value {
    let primary = diags
        .first()
        .map(|d| d.message.as_str())
        .unwrap_or("Shader compilation failed");
    serde_json::json!({
        "success": false,
        "error": primary,
        "shaderErrors": diags,
    })
}

/// Converts raw runtime shader error messages (deduplicated) into [`j2v_render::ShaderDiagnostic`]s.
pub fn runtime_shader_diagnostics(errors: Vec<String>) -> Vec<j2v_render::ShaderDiagnostic> {
    let mut seen = std::collections::HashSet::new();
    errors
        .into_iter()
        .filter(|e| seen.insert(e.clone()))
        .map(j2v_render::ShaderDiagnostic::runtime)
        .collect()
}

/// Emits normalized shader diagnostics to stdout (when `json`) or stderr and exits with code 1.
pub fn emit_shader_errors_and_exit(json: bool, diags: &[j2v_render::ShaderDiagnostic]) -> ! {
    if json {
        println!("{}", shader_error_payload(diags));
    } else {
        for d in diags {
            if d.path.is_empty() {
                eprintln!("\x1b[1;31m✕ {}\x1b[0m", d.message);
            } else {
                eprintln!("\x1b[1;31m✕ [{}] {}\x1b[0m", d.path, d.message);
            }
        }
    }
    std::process::exit(1);
}

/// Leading `/scenes/N` or `/images/N` index of a JSON-pointer path, if present.
fn scene_index_from_path(path: &str) -> Option<usize> {
    let rest = path
        .strip_prefix("/scenes/")
        .or_else(|| path.strip_prefix("/images/"))?;
    rest.split('/').next()?.parse::<usize>().ok()
}

/// Index of the scene/image with this `id` in `target`.
fn scene_index_by_id(target: &serde_json::Value, id: &str) -> Option<usize> {
    for key in ["scenes", "images"] {
        if let Some(arr) = target.get(key).and_then(|v| v.as_array()) {
            if let Some(idx) = arr
                .iter()
                .position(|s| s.get("id").and_then(|v| v.as_str()) == Some(id))
            {
                return Some(idx);
            }
        }
    }
    None
}

/// Stamps `file` (and missing `scene_index`) on issues that lack them:
/// scene-scoped issues resolve via `scene_sources`, project-level issues
/// via the main file. Never overwrites an existing `file`.
fn annotate_issues_in_place(
    issues: &mut [j2v_types::ValidationError],
    target: &serde_json::Value,
    scene_sources: &[Option<String>],
    main_file: &Option<String>,
) {
    for issue in issues.iter_mut() {
        if issue.scene_index.is_none() {
            if let Some(idx) = scene_index_from_path(&issue.path) {
                issue.scene_index = Some(idx);
            } else if let Some(scene_id) = issue.scene.clone() {
                if let Some(idx) = scene_index_by_id(target, &scene_id) {
                    issue.scene_index = Some(idx);
                }
            }
        }
        if issue.file.is_none() {
            if let Some(idx) = issue.scene_index {
                if let Some(Some(src)) = scene_sources.get(idx) {
                    issue.file = Some(src.clone());
                    continue;
                }
            }
            issue.file = main_file.clone();
        }
    }
}

/// Merges template diagnostics into a core validation report, suppressing
/// stale unknown-tag warnings for registered templates when expansion
/// failed (their usages are reported with better paths already).
/// Appends `project.styles` stylesheet diagnostics (unknown selectors,
/// unparseable declarations) as warnings so sheet authors get the same
/// guidance as inline-style authors.
///
/// Timeline resolution & DAG check: the typed tree runs through the same
/// word-timing pipeline as `inspect`/`render` (warm TTS cache injection,
/// synthesis when `@word:` refs exist, alignment via sidecar cache or the
/// configured aligner) before `resolve_project`, so `validate` agrees with
/// the render path on `@word:` anchors. When the aligner/TTS service is
/// unavailable and timings are missing, the service error is reported
/// directly — timings are never silently estimated here.
pub fn merge_validation_report(
    mut report: j2v_types::ValidationReport,
    tree: &ValidationTree,
    base_dir: &Path,
    align: &AlignOverrides,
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
    append_stylesheet_issues(&mut report, &tree.target, tree.expanded.is_some());

    // Live TTS catalog, shader compilation, and timeline DAG checks.
    if !j2v_types::is_image_project_value(&tree.target) {
        if let Ok(mut project) = serde_json::from_value::<j2v_types::Project>(tree.target.clone()) {
            let tts = TtsManager::with_config(&project, base_dir, align.config_path.as_deref());
            // Replace static `data/default-tts.json` voice warnings/errors with
            // checks against the live merged TTS registry (default + machine + project).
            report.warnings.retain(|w| {
                !(w.node_tag.as_deref() == Some("narrator")
                    && w.message.contains("is not listed in the"))
            });
            report.errors.retain(|e| {
                !(e.node_tag.as_deref() == Some("narrator")
                    && e.message.contains("does not support language"))
            });
            validate_narrator_voices(
                &project,
                &tts.registry,
                &mut report.errors,
                &mut report.warnings,
            );
            validate_narrator_audio_tags(&project, &tts.registry, &mut report.warnings);

            push_shader_diagnostics(
                &mut report,
                j2v_render::validate_project_shaders(&project, base_dir),
            );

            let offline_align = matches!(
                align.mode.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
                Some("estimate" | "off" | "none")
            );
            if report.success {
                tts.inject_cached_durations(&mut project);
                if !offline_align
                    && (j2v_timeline::project_uses_word_refs(&project)
                        || align.mode.as_deref() == Some("forced"))
                {
                    let _ = tts.synthesize_project(&mut project);
                }
                if let Err(e) = ensure_word_timings(&mut project, base_dir, align) {
                    report.errors.push(j2v_types::ValidationError {
                        path: "/timeline".to_string(),
                        message: format!("Word-timing alignment error: {}", e),
                        severity: j2v_types::ValidationSeverity::Error,
                        suggestion: Some("Run inspect_timeline or capture_strip once with the aligner/TTS service available to synthesize and cache word timings.".to_string()),
                        scene: None,
                        scene_index: None,
                        node_id: None,
                        node_tag: None,
                        file: None,
                    });
                    report.success = false;
                    annotate_issues_in_place(
                        &mut report.errors,
                        &tree.target,
                        &tree.scene_sources,
                        &tree.main_file,
                    );
                    annotate_issues_in_place(
                        &mut report.warnings,
                        &tree.target,
                        &tree.scene_sources,
                        &tree.main_file,
                    );
                    return report;
                }
                match j2v_timeline::resolve_project(&project) {
                    Ok(resolved) => {
                        // Re-evaluate narrator overlaps using actual resolved
                        // timings (cached TTS / local WAV durations) instead of
                        // preliminary word-count estimates.
                        report.warnings.retain(|w| {
                            !(w.node_tag.as_deref() == Some("narrator")
                                && w.message.starts_with("Overlapping narrator nodes "))
                        });
                        check_resolved_narrator_overlaps(&resolved, &mut report.warnings);

                        for tw in &resolved.warnings {
                            report.warnings.push(j2v_types::ValidationError {
                                path: format!("/scenes/{}", tw.scene_id.as_deref().unwrap_or("0")),
                                message: tw.message.clone(),
                                severity: j2v_types::ValidationSeverity::Warning,
                                suggestion: tw.suggestion.clone(),
                                scene: tw.scene_id.clone(),
                                scene_index: None,
                                node_id: tw.node_id.clone(),
                                node_tag: None,
                                file: None,
                            });
                        }

                        if let Err(err) = j2v_render::check_layout_el_cycles(&resolved) {
                            report.errors.push(j2v_types::ValidationError {
                                path: "/scenes".to_string(),
                                message: err.to_string(),
                                severity: j2v_types::ValidationSeverity::Error,
                                suggestion: Some(
                                    "Break the cyclic el(...) layout dependency so each referenced element resolves without depending on itself."
                                        .to_string(),
                                ),
                                scene: None,
                                scene_index: None,
                                node_id: None,
                                node_tag: None,
                                file: None,
                            });
                            report.success = false;
                        }

                        // Check for element video boundary overflow warnings
                        let font_registry = j2v_render::FontRegistry::new();
                        let layout_cache = j2v_render::SceneLayoutCache::new();
                        let overflow_warnings = j2v_render::check_project_overflows(
                            &resolved,
                            &font_registry,
                            &layout_cache,
                        );
                        report.warnings.extend(overflow_warnings);
                    }
                    Err(err) => {
                        report.errors.push(j2v_types::ValidationError {
                            path: "/timeline".to_string(),
                            message: format!("Timeline resolution error: {}", err),
                            severity: j2v_types::ValidationSeverity::Error,
                            suggestion: Some("Check timeline triggerBy and duration references for cycles or missing nodes.".to_string()),
                            scene: None,
                            scene_index: None,
                            node_id: None,
                            node_tag: None,
                            file: None,
                        });
                        report.success = false;
                    }
                }
            }
        }
    } else if let Ok(target_json) = serde_json::to_string(&tree.target) {
        if let Ok(image_project) =
            j2v_types::parse_image_project_json_with_base_dir(&target_json, base_dir)
        {
            let jobs = image_project.into_single_frame_projects();
            push_shader_diagnostics(
                &mut report,
                j2v_render::validate_image_jobs_shaders(&jobs, base_dir),
            );
        }
    }

    annotate_issues_in_place(
        &mut report.errors,
        &tree.target,
        &tree.scene_sources,
        &tree.main_file,
    );
    annotate_issues_in_place(
        &mut report.warnings,
        &tree.target,
        &tree.scene_sources,
        &tree.main_file,
    );
    report
}

/// Validates narrator `voice` and `lang` attributes against the live merged TTS
/// registry (`default-tts.json` + global/local/project config).
fn validate_narrator_voices(
    project: &j2v_types::Project,
    registry: &j2v_audio::TtsRegistry,
    errors: &mut Vec<j2v_types::ValidationError>,
    warnings: &mut Vec<j2v_types::ValidationError>,
) {
    fn lang_matches(entry: &str, lang: &str) -> bool {
        let e = entry.trim().replace('_', "-").to_lowercase();
        let l = lang.trim().replace('_', "-").to_lowercase();
        if e == "*" || e == l {
            return true;
        }
        let e_base = e.split('-').next().unwrap_or(&e);
        let l_base = l.split('-').next().unwrap_or(&l);
        e_base == l_base
    }

    fn walk_nodes(
        nodes: &[j2v_types::Node],
        prefix: &str,
        scene_id: &str,
        scene_idx: usize,
        registry: &j2v_audio::TtsRegistry,
        errors: &mut Vec<j2v_types::ValidationError>,
        warnings: &mut Vec<j2v_types::ValidationError>,
    ) {
        for (idx, node) in nodes.iter().enumerate() {
            let node_ptr = format!("{}/{}", prefix, idx);
            if node.tag == "narrator" {
                let voice_clean = node
                    .attrs
                    .get("voice")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(voice) = voice_clean {
                    let model_attr = node
                        .attrs
                        .get("model")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let lang_attr = node
                        .attrs
                        .get("lang")
                        .or_else(|| node.attrs.get("language"))
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());

                    if let Ok((svc_id, model_name)) = registry.resolve_model(model_attr) {
                        if let Some(model) = registry.get_model(&svc_id, &model_name) {
                            let catalog_voice = model
                                .voices
                                .iter()
                                .find(|v| v.id.eq_ignore_ascii_case(voice));
                            if let Some(cv) = catalog_voice {
                                if let Some(lang) = lang_attr {
                                    if !cv.languages.is_empty()
                                        && !cv.languages.iter().any(|sl| lang_matches(sl, lang))
                                    {
                                        let l_clean = lang.replace('_', "-").to_lowercase();
                                        let suggestion = if l_clean.starts_with("en") {
                                            "Use a voice that supports English, or choose another voice via `j2v voices --lang en`."
                                        } else if l_clean.starts_with("hi") {
                                            "Use a voice that supports Hindi, or choose another voice via `j2v voices --lang hi`."
                                        } else {
                                            "Choose a voice matching the target language code via `j2v voices`."
                                        };
                                        errors.push(j2v_types::ValidationError {
                                            path: format!("{}/attrs/voice", node_ptr),
                                            message: format!(
                                                "Voice '{}' does not support language '{}'",
                                                voice, lang
                                            ),
                                            severity: j2v_types::ValidationSeverity::Error,
                                            suggestion: Some(suggestion.to_string()),
                                            scene: Some(scene_id.to_string()),
                                            scene_index: Some(scene_idx),
                                            node_id: node.id.clone(),
                                            node_tag: Some("narrator".to_string()),
                                            file: None,
                                        });
                                    }
                                }
                            } else if !model.voices.is_empty() {
                                warnings.push(j2v_types::ValidationError {
                                    path: format!("{}/attrs/voice", node_ptr),
                                    message: format!(
                                        "Voice '{}' is not listed in the '{}:{}' catalog; passing it through as a custom voice id",
                                        voice, svc_id, model_name
                                    ),
                                    severity: j2v_types::ValidationSeverity::Warning,
                                    suggestion: Some(format!(
                                        "Pick a catalog voice via `j2v voices --service {} --model {}`.",
                                        svc_id, model_name
                                    )),
                                    scene: Some(scene_id.to_string()),
                                    scene_index: Some(scene_idx),
                                    node_id: node.id.clone(),
                                    node_tag: Some("narrator".to_string()),
                                    file: None,
                                });
                            }
                        }
                    }
                }
            }
            if !node.children.is_empty() {
                walk_nodes(
                    &node.children,
                    &format!("{}/children", node_ptr),
                    scene_id,
                    scene_idx,
                    registry,
                    errors,
                    warnings,
                );
            }
        }
    }

    for (si, scene) in project.scenes.iter().enumerate() {
        walk_nodes(
            &scene.nodes,
            &format!("/scenes/{}/nodes", si),
            &scene.id,
            si,
            registry,
            errors,
            warnings,
        );
    }
}

/// Checks for overlapping narrator intervals using exact resolved start/end
/// timestamps (which incorporate real cached TTS / local WAV durations).
fn check_resolved_narrator_overlaps(
    resolved: &ResolvedProject,
    warnings: &mut Vec<j2v_types::ValidationError>,
) {
    struct NarratorInterval<'a> {
        id: &'a str,
        path: String,
        start: f64,
        end: f64,
    }

    fn collect<'a>(
        nodes: &'a [j2v_timeline::ResolvedNode],
        prefix: &str,
        out: &mut Vec<NarratorInterval<'a>>,
    ) {
        for (idx, n) in nodes.iter().enumerate() {
            let ptr = format!("{}/{}", prefix, idx);
            if n.tag == "narrator" {
                out.push(NarratorInterval {
                    id: n.id.as_deref().unwrap_or("narrator"),
                    path: ptr.clone(),
                    start: n.resolved_start,
                    end: n.resolved_end,
                });
            }
            if !n.children.is_empty() {
                collect(&n.children, &format!("{}/children", ptr), out);
            }
        }
    }

    for (si, scene) in resolved.scenes.iter().enumerate() {
        let mut intervals = Vec::new();
        collect(&scene.nodes, &format!("/scenes/{}/nodes", si), &mut intervals);
        intervals.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.end.total_cmp(&b.end)));
        for i in 0..intervals.len() {
            for j in (i + 1)..intervals.len() {
                let a = &intervals[i];
                let b = &intervals[j];
                if a.start < b.end - 1e-4 && b.start < a.end - 1e-4 {
                    warnings.push(j2v_types::ValidationError {
                        path: format!("{}/start", b.path),
                        message: format!(
                            "Overlapping narrator nodes '{}' and '{}' in scene '{}'. Multiple narrations will play simultaneously.",
                            a.id, b.id, scene.id
                        ),
                        severity: j2v_types::ValidationSeverity::Warning,
                        suggestion: Some(format!(
                            "Sequence narrator nodes using 'triggerBy' or 'start: \"{}@end\"' so narrations do not overlap.",
                            a.id
                        )),
                        scene: Some(scene.id.clone()),
                        scene_index: Some(si),
                        node_id: Some(b.id.to_string()),
                        node_tag: Some("narrator".to_string()),
                        file: None,
                    });
                }
            }
        }
    }
}

/// Validates inline `[tag]` speech audio tags in `narrator` nodes against the
/// merged TTS registry (`default-tts.json` + global/local/project config).
/// Emits warnings when a model has no `audioTags` support (tags will be
/// stripped before synthesis) or when an unlisted tag is used on a supporting model.
fn validate_narrator_audio_tags(
    project: &j2v_types::Project,
    registry: &j2v_audio::TtsRegistry,
    warnings: &mut Vec<j2v_types::ValidationError>,
) {
    fn walk_nodes(
        nodes: &[j2v_types::Node],
        prefix: &str,
        scene_id: &str,
        scene_idx: usize,
        registry: &j2v_audio::TtsRegistry,
        warnings: &mut Vec<j2v_types::ValidationError>,
    ) {
        for (idx, node) in nodes.iter().enumerate() {
            let node_ptr = format!("{}/{}", prefix, idx);
            if node.tag == "narrator" {
                let has_src = node
                    .attrs
                    .get("src")
                    .and_then(|v| v.as_str())
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
                let text = node
                    .attrs
                    .get("text")
                    .and_then(|v| v.as_str())
                    .or_else(|| node.content.as_deref())
                    .unwrap_or("");
                if !has_src && !text.trim().is_empty() {
                    let tags = j2v_types::extract_speech_tags(text);
                    if !tags.is_empty() {
                        let model_attr = node
                            .attrs
                            .get("model")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty());
                        if let Ok((svc_id, model_name)) = registry.resolve_model(model_attr) {
                            let label = j2v_types::format_node_label(
                                Some(&node.tag),
                                node.id.as_deref(),
                            );
                            let text_ptr = if node.attrs.contains_key("text") {
                                format!("{}/attrs/text", node_ptr)
                            } else {
                                format!("{}/content", node_ptr)
                            };
                            if let Some(model) = registry.get_model(&svc_id, &model_name) {
                                if model.audio_tags.is_empty() {
                                    let found = tags
                                        .iter()
                                        .map(|t| format!("[{}]", t.tag))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    warnings.push(j2v_types::ValidationError {
                                        path: text_ptr,
                                        message: format!(
                                            "Speech audio tag(s) {} used on {}, but model '{}:{}' does not declare audioTags support; tags will be stripped before TTS synthesis",
                                            found, label, svc_id, model_name
                                        ),
                                        severity: j2v_types::ValidationSeverity::Warning,
                                        suggestion: Some(
                                            "Pick a tag-capable model via `j2v voices --audio-tags` / MCP `list_audio_tags`, configure `audioTags` on the model, or escape literal brackets with `\\[`."
                                                .to_string(),
                                        ),
                                        scene: Some(scene_id.to_string()),
                                        scene_index: Some(scene_idx),
                                        node_id: node.id.clone(),
                                        node_tag: Some("narrator".to_string()),
                                        file: None,
                                    });
                                } else {
                                    let candidates: Vec<&str> = model
                                        .audio_tags
                                        .iter()
                                        .flat_map(|t| {
                                            std::iter::once(t.tag.as_str())
                                                .chain(t.aliases.iter().map(|a| a.as_str()))
                                        })
                                        .collect();
                                    let supported_preview = model
                                        .audio_tags
                                        .iter()
                                        .take(10)
                                        .map(|t| t.syntax.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    for occ in &tags {
                                        let known = model
                                            .audio_tags
                                            .iter()
                                            .any(|t| t.matches_tag(&occ.tag));
                                        if !known {
                                            let best = j2v_types::validator::fuzzy::find_best_match(
                                                &occ.tag,
                                                &candidates,
                                                2,
                                            );
                                            let suggestion = match best {
                                                Some(m) => format!(
                                                    "Did you mean '[{}]'? Supported tags for '{}:{}': {}",
                                                    m, svc_id, model_name, supported_preview
                                                ),
                                                None => format!(
                                                    "Supported tags for '{}:{}': {} (query full list via `list_audio_tags`)",
                                                    svc_id, model_name, supported_preview
                                                ),
                                            };
                                            warnings.push(j2v_types::ValidationError {
                                                path: text_ptr.clone(),
                                                message: format!(
                                                    "Speech audio tag '[{}]' on {} is not in the '{}:{}' audioTags catalog",
                                                    occ.raw, label, svc_id, model_name
                                                ),
                                                severity: j2v_types::ValidationSeverity::Warning,
                                                suggestion: Some(suggestion),
                                                scene: Some(scene_id.to_string()),
                                                scene_index: Some(scene_idx),
                                                node_id: node.id.clone(),
                                                node_tag: Some("narrator".to_string()),
                                                file: None,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !node.children.is_empty() {
                walk_nodes(
                    &node.children,
                    &format!("{}/children", node_ptr),
                    scene_id,
                    scene_idx,
                    registry,
                    warnings,
                );
            }
        }
    }

    for (si, scene) in project.scenes.iter().enumerate() {
        walk_nodes(
            &scene.nodes,
            &format!("/scenes/{}/nodes", si),
            &scene.id,
            si,
            registry,
            warnings,
        );
    }
}

/// Compiles `project.styles` from an expanded project value and surfaces
/// `j2v-css` diagnostics (unsupported selectors, unparseable declarations)
/// as validation warnings, plus per-declaration value diagnostics for
/// inline CSS-string styles. Core `validate_project_structure` already
/// checks style-string property *names*; the lightningcss-backed walk here
/// contributes only parse/value diagnostics (name warnings are filtered to
/// avoid doubles).
///
/// `walk_strings` gates the inline-string walk: when expansion already
/// failed, the raw tree still holds unhoisted `={{ }}` placeholders whose
/// lightningcss complaints would only duplicate the hard error.
fn append_stylesheet_issues(
    report: &mut j2v_types::ValidationReport,
    target: &serde_json::Value,
    walk_strings: bool,
) {
    use j2v_types::validator::KNOWN_CSS_PROPERTIES;

    let styles: Vec<String> = target
        .get("styles")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if !styles.is_empty() {
        let compile_ctx = j2v_css::CompileContext::from_meta_value(target.get("meta"));
        for d in j2v_css::compile_stylesheets_with_context(&styles, &compile_ctx).diagnostics {
            report.warnings.push(j2v_types::ValidationError {
                path: d.pointer.clone(),
                message: format!("stylesheet: {}", d.message),
                severity: j2v_types::ValidationSeverity::Warning,
                suggestion: Some(
                    "Supported selectors: *, tag, .class, #id, descendant/child combinators. Declarations use standard CSS Color 4 values.".to_string(),
                ),
                scene: None,
                scene_index: None,
                node_id: None,
                node_tag: None,
                file: None,
            });
        }
    }

    // Inline string styles: surface lightningcss parse/value diagnostics.
    // (Name checking lives in the core validator to avoid duplicates.)
    fn walk_nodes(
        nodes: &[serde_json::Value],
        ptr: &j2v_types::JsonPointer,
        scene: Option<&str>,
        scene_index: Option<usize>,
        warnings: &mut Vec<j2v_types::ValidationError>,
    ) {
        for (i, node) in nodes.iter().enumerate() {
            let mut node_ptr = ptr.clone();
            node_ptr.push("nodes");
            node_ptr.push_index(i);
            let obj = match node.as_object() {
                Some(o) => o,
                None => continue,
            };
            let node_id = obj.get("id").and_then(|v| v.as_str());
            let node_tag = obj.get("tag").and_then(|v| v.as_str());
            if let Some(s) = obj.get("style").and_then(|v| v.as_str()) {
                let (_, decl_warnings) = j2v_css::style_from_declaration_str(s);
                for w in decl_warnings {
                    if let Some(name) = unknown_property_name(&w) {
                        // Core validator already reports unknown names (with
                        // fuzzy suggestions); skip the duplicate here.
                        if !KNOWN_CSS_PROPERTIES.iter().any(|k| {
                            k.to_lowercase() == name.to_lowercase().replace(['-', '_'], "")
                        }) {
                            continue;
                        }
                    }
                    warnings.push(j2v_types::ValidationError {
                        path: node_ptr.join("style"),
                        message: format!("style string: {}", w),
                        severity: j2v_types::ValidationSeverity::Warning,
                        suggestion: None,
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: node_tag.map(|s| s.to_string()),
                        file: None,
                    });
                }
            }
            if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
                walk_nodes(children, &node_ptr, scene, scene_index, warnings);
            }
        }
    }

    if walk_strings {
        if let Some(scenes) = target.get("scenes").and_then(|v| v.as_array()) {
            for (s_idx, scene_val) in scenes.iter().enumerate() {
                let mut scene_ptr = j2v_types::JsonPointer::root();
                scene_ptr.push("scenes");
                scene_ptr.push_index(s_idx);
                let scene_obj = match scene_val.as_object() {
                    Some(o) => o,
                    None => continue,
                };
                let scene_id = scene_obj.get("id").and_then(|v| v.as_str());
                if scene_obj.get("$ref").or_else(|| scene_obj.get("src")).is_some() {
                    continue;
                }
                if let Some(nodes) = scene_obj.get("nodes").and_then(|v| v.as_array()) {
                    let mut warnings = Vec::new();
                    walk_nodes(nodes, &scene_ptr, scene_id, Some(s_idx), &mut warnings);
                    report.warnings.extend(warnings);
                }
            }
        }
        if let Some(images) = target.get("images").and_then(|v| v.as_array()) {
            for (i, image_val) in images.iter().enumerate() {
                let mut image_ptr = j2v_types::JsonPointer::root();
                image_ptr.push("images");
                image_ptr.push_index(i);
                let image_id = image_val.get("id").and_then(|v| v.as_str());
                if let Some(nodes) = image_val.get("nodes").and_then(|v| v.as_array()) {
                    let mut warnings = Vec::new();
                    walk_nodes(nodes, &image_ptr, image_id, Some(i), &mut warnings);
                    report.warnings.extend(warnings);
                }
            }
        }
        if let Some(overlays) = target.get("overlays").and_then(|v| v.as_array()) {
            let mut overlay_ptr = j2v_types::JsonPointer::root();
            overlay_ptr.push("overlays");
            let mut warnings = Vec::new();
            walk_nodes(overlays, &overlay_ptr, None, None, &mut warnings);
            report.warnings.extend(warnings);
        }
    }
}

/// Extracts the property name from j2v-css's
/// `unknown CSS property 'NAME' (ignored)` diagnostic, if applicable.
fn unknown_property_name(warning: &str) -> Option<&str> {
    const PREFIX: &str = "unknown CSS property '";
    warning
        .strip_prefix(PREFIX)
        .and_then(|rest| rest.split_once('\'').map(|(name, _)| name))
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
///
/// Word timings are injected from the alignment sidecar cache (or the
/// estimator — never over the network) so offline commands agree with
/// `render` on `@word:` references. Alignment runs only when the project
/// actually uses word refs (auto-detect) unless the mode override says
/// otherwise. Honors `J2V_ALIGN_*` env vars.
pub fn load_and_resolve(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
) -> Result<LoadedProject, String> {
    load_and_resolve_with_align(path, fps_override, json, &AlignOverrides::from_env())
}

/// [`load_and_resolve`] with explicit alignment overrides (CLI flags).
pub fn load_and_resolve_with_align(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
    align: &AlignOverrides,
) -> Result<LoadedProject, String> {
    let (mut project, template_stats) = j2v_template::load_project_with_templates(path)
        .map_err(|e| format_template_error(&e))?;

    // Apply project.styles to the typed tree before anything downstream
    // reads node styles. Font collection (`load_project_fonts`) runs on
    // `loaded.project`, and `resolve_project` re-applies sheets to its own
    // clones (idempotent), so sheet-provided `fontFamily` values are
    // discovered here instead of silently falling back.
    // Diagnostics are surfaced by `validate`, which owns warning display;
    // resolution itself stays quiet.
    let _ = j2v_css::apply_project_stylesheets(&mut project);

    // Warm-TTS-cache injection: when synthesized WAVs are already on disk,
    // resolve narrators to their exact durations so offline commands agree
    // with `render`. Cache misses keep estimate-based timing; no synthesis
    // ever runs here.
    let base_dir = j2v_types::project_base_dir(path);
    let tts = TtsManager::with_config(&project, base_dir, align.config_path.as_deref());
    tts.inject_cached_durations(&mut project);
    let offline_align = matches!(
        align.mode.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("estimate" | "off" | "none")
    );
    if !offline_align
        && (j2v_timeline::project_uses_word_refs(&project)
            || align.mode.as_deref() == Some("forced"))
    {
        let _ = tts.synthesize_project(&mut project);
    }

    // Word-timing alignment (sidecar cache first; calls aligner if enabled and online):
    // a no-op scan when no `@word:` refs exist.
    match ensure_word_timings(&mut project, base_dir, align) {
        Ok(report) => {
            if !json && report.used_word_refs && !report.warnings.is_empty() {
                for w in &report.warnings {
                    eprintln!("\x1b[1;33m⚠ align: {}\x1b[0m", w);
                }
            }
        }
        Err(e) => {
            return Err(format!("Word-timing alignment error: {}", e));
        }
    }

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
/// Honors `J2V_ALIGN_*` env vars for word timings.
pub fn load_resolve_and_bake(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
) -> Result<LoadedProject, String> {
    load_resolve_and_bake_with_align(path, fps_override, json, &AlignOverrides::from_env())
}

/// [`load_resolve_and_bake`] with explicit alignment overrides (CLI flags).
pub fn load_resolve_and_bake_with_align(
    path: &Path,
    fps_override: Option<u32>,
    json: bool,
    align: &AlignOverrides,
) -> Result<LoadedProject, String> {
    let base_dir = j2v_types::project_base_dir(path);
    let mut loaded = load_and_resolve_with_align(path, fps_override, json, align)?;

    let audio_cache = AudioCache::with_base_dir(base_dir);
    let bake_stats = if j2v_render::project_needs_layout_for_bake(&loaded.resolved) {
        let mut fonts = j2v_render::FontRegistry::new();
        fonts.load_project_fonts(&loaded.project, base_dir);
        let svgs = j2v_render::SvgCache::with_base_dir(base_dir);
        j2v_render::bake_resolved_project_with_layout(
            &mut loaded.resolved,
            &audio_cache,
            &fonts,
            &svgs,
        )
    } else {
        j2v_template::bake_resolved_project(&mut loaded.resolved, &audio_cache, None)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_resolved_narrator_overlaps_sorts_by_start_time() {
        // Declare the chronologically later narrator FIRST in JSON order (`vo-late` at 0.5..2.0,
        // `vo-early` at 0.0..1.5). The warning and `@end` suggestion must point to `vo-late`
        // depending on `vo-early`, never the reverse.
        let project: j2v_types::Project = serde_json::from_value(serde_json::json!({
            "version": "1.0",
            "meta": { "title": "overlap-order", "width": 640, "height": 360, "fps": 30 },
            "scenes": [{
                "id": "s1",
                "duration": "3s",
                "nodes": [
                    { "id": "vo-late", "tag": "narrator", "start": "0.5s", "duration": "1.5s", "attrs": { "text": "late" } },
                    { "id": "vo-early", "tag": "narrator", "start": "0s", "duration": "1.5s", "attrs": { "text": "early" } }
                ]
            }]
        }))
        .unwrap();
        let resolved = j2v_timeline::resolve_project(&project).unwrap();

        let mut warnings = Vec::new();
        check_resolved_narrator_overlaps(&resolved, &mut warnings);
        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert_eq!(w.node_id.as_deref(), Some("vo-late"));
        assert_eq!(w.path, "/scenes/0/nodes/0/start");
        assert!(
            w.suggestion
                .as_deref()
                .is_some_and(|s| s.contains("start: \"vo-early@end\"")),
            "expected suggestion to reference vo-early@end, got {:?}",
            w.suggestion
        );
    }

    #[test]
    fn merge_validation_report_validates_shaders_in_image_projects() {
        let val = serde_json::json!({
            "version": "1.0",
            "meta": { "title": "img-shader", "width": 320, "height": 180 },
            "images": [{
                "id": "card-1",
                "nodes": [{
                    "id": "bad-fx",
                    "tag": "shader",
                    "attrs": {
                        "glsl": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }"
                    }
                }]
            }]
        });
        let (report, _) = validate_project_value_with_options(
            &val,
            Path::new("."),
            Some("project.json"),
            None,
            None,
            None,
        )
        .unwrap();
        assert!(!report.success, "bad shader in images[] must fail validation");
        assert!(
            report.errors.iter().any(|e| e.path == "/images/0/nodes/0/attrs/glsl"
                && e.node_id.as_deref() == Some("bad-fx")
                && e.scene.as_deref() == Some("card-1")
                && e.scene_index == Some(0)),
            "expected mapped image shader error, got {:?}",
            report.errors
        );
    }
}
