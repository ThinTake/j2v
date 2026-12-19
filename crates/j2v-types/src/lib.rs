pub mod animation;
pub mod baked;
pub mod computed;
pub mod config;
pub mod css_math;
pub mod theme;
pub mod data_uri;
pub mod easing;
pub mod image_project;
pub mod math;
pub mod node;
pub mod sfx;
pub mod project;
pub mod runtime_ctx;
pub mod scene;
pub mod schema_spec;
pub mod speech_tags;
pub mod style;
pub mod style_string;
pub mod validator;
pub mod values;
pub mod variables;

pub use animation::{
    AnimationIn, AnimationOut, KeyframeProperty, KeyframeStop, KeyframesRule, PropertyAnimation,
};
pub use easing::{EasingParseError, EasingSpec, spring_out_of_range_note};
pub use math::{
    parse_math_transition, sample_math_state, state_formulas, state_value, static_formula,
    MathDirection, MathStateSample, MathTransition, MathTransitionKind,
};
pub use sfx::{find_sfx, sfx_names, sfx_out_of_range_note, suggest_sfx, SfxError, SfxInfo, SfxSpec, SFX_CATALOG};
pub use baked::{apply_frame_override, is_layout_affecting_style_prop};
pub use computed::{compute_node_styles, compute_node_styles_with_theme, compute_node_styles_with_theme_and_props, expand_style_shorthands, fill_theme_missing, StyleContext, DEFAULT_ROOT_FONT_SIZE};
pub use config::{ConfigError, J2vConfig};
pub use data_uri::{DataUri, DataUriError};
pub use node::{BakedNodeFrames, FrameOverride, Node, TemplateSource, TriggerBy, WordTiming};
pub use runtime_ctx::{
    clock_var_value, contains_el_fn, contains_time_var, extract_el_refs, split_top_level_args,
    BoundsLookup, ElementBounds, FrameClock, BUILTIN_TIME_VARS,
};
pub use style_string::norm_key;
pub use project::{AlignConfig, AlignMode, AudioTracks, AutoSfxConfig, AutoSfxStyle, DuckingSetting, FontDefinition, Project, ProjectAudioTrack, ProjectMeta, RawProject, TtsAudioTagDetail, TtsAudioTagRef, TtsConfig, TtsLanguageDetail, TtsLanguageRef, TtsModelDefinition, TtsServiceDefinition, TtsServiceKind, TtsVoiceDef, default_tts_config, DEFAULT_TTS_JSON};
pub use image_project::*;
pub use theme::{ForbiddenPair, Guardrails, Theme, ThemeReference, ThemeSource};
pub use scene::{Scene, SceneBeat, SceneItem, SceneReference, SceneTransition, TransitionKind};
pub use schema_spec::get_project_spec;
pub use speech_tags::{
    extract_speech_tags, normalize_speech_tag, strip_speech_tags, unescape_speech_brackets,
    SpeechTagOccurrence,
};
pub use style::{
    default_font_size_for_tag, default_font_weight_for_tag, normalize_style_patch_key,
    parse_css_wide_keyword, ua_font_size_for_tag, ua_text_defaults, ua_text_defaults_for_node,
    BackfaceVisibility,
    BackgroundRepeat, BorderStyle, CssWideKeyword, EmptyCells, ImageRendering, Perspective, RegisteredCustomProperty, Style, TransformStyle,
    UaFontSize, UaTextDefaults, DEFAULT_TEXT_FONT_SIZE,
};
pub use validator::{
    format_node_label, validate_project_file, validate_project_value, JsonPointer, ValidationError,
    ValidationReport, ValidationSeverity, ValidationSummary,
};
pub use style_string::{apply_declaration, apply_declaration_checked, parse_inline_style_str};
pub use values::{
    absolute_unit_factor, CalcExpr, Color, LengthPercentage, LengthPercentageAuto,
    MixedLengthCalc, RelativeLength, RelativeUnit,
};
pub use variables::substitute_variables;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum ProjectParseError {
    #[error("JSON deserialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Reference resolution error: {0}")]
    Reference(String),
}

/// Returns the base directory for a project file path, normalizing empty
/// parents (`Path::new("project.json").parent() == Some("")`) to `"."`.
pub fn project_base_dir(path: &std::path::Path) -> &std::path::Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."))
}

/// Loads and resolves a project from a file path, resolving any external scene references
/// ($ref / src) relative to the project file's directory.
pub fn load_project_file(path: impl AsRef<std::path::Path>) -> Result<Project, ProjectParseError> {
    let p = path.as_ref();
    let base_dir = project_base_dir(p);
    let raw = std::fs::read_to_string(p)?;
    parse_project_json_with_base_dir(&raw, base_dir)
}

/// Loads a raw project from a file path without resolving external scene references.
pub fn load_raw_project_file(path: impl AsRef<std::path::Path>) -> Result<RawProject, ProjectParseError> {
    let raw = std::fs::read_to_string(path)?;
    parse_raw_project_json(&raw)
}

/// Loads and resolves an image project from a file path, resolving external
/// image references (`$ref` / `src`) relative to the project file's directory.
pub fn load_image_project_file(
    path: impl AsRef<std::path::Path>,
) -> Result<ImageProject, ProjectParseError> {
    let p = path.as_ref();
    let base_dir = project_base_dir(p);
    let raw = std::fs::read_to_string(p)?;
    parse_image_project_json_with_base_dir(&raw, base_dir)
}

/// Joins `rel` onto `base`, rejecting absolute paths, Windows drive/root
/// prefixes, `..` escapes, and symlink/junction escapes outside `base`.
pub fn join_contained(base: &std::path::Path, rel: &str) -> Option<std::path::PathBuf> {
    use std::path::{Component, Path};
    if rel.is_empty() || rel.contains('\0') {
        return None;
    }
    // Reject Unix and Windows root/drive prefixes uniformly across OSes so
    // inputs like `\secret.json` or `C:secret.json` cannot slip past Linux's
    // `Path::components()` (which treats `\` and `:` as normal filename chars).
    let bytes = rel.as_bytes();
    if bytes[0] == b'/'
        || bytes[0] == b'\\'
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
    {
        return None;
    }
    let normalized = rel.replace('\\', "/");
    let norm_path = Path::new(&normalized);
    if norm_path.is_absolute() {
        return None;
    }
    let mut depth: i32 = 0;
    for comp in norm_path.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => return None,
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
        }
    }
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return None;
    }
    let effective_base = if base.as_os_str().is_empty() {
        Path::new(".")
    } else {
        base
    };
    let joined = effective_base.join(rel_path);
    if !is_contained_path(effective_base, &joined) {
        return None;
    }
    Some(joined)
}

/// Verifies via canonicalization that `target` (or its deepest existing ancestor)
/// does not escape `base` through symlinks or junctions.
///
/// Fails closed (`false`) if `base` cannot be canonicalized. Note that this is a
/// point-in-time check prior to reading; do not rely on it against concurrent
/// writers swapping symlinks between validation and file open (TOCTOU).
pub fn is_contained_path(base: &std::path::Path, target: &std::path::Path) -> bool {
    let effective_base = if base.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        base
    };
    let Ok(base_canon) = effective_base.canonicalize() else {
        return false;
    };
    if std::fs::symlink_metadata(target).is_ok() {
        return target
            .canonicalize()
            .map(|t| t.starts_with(&base_canon))
            .unwrap_or(false);
    }
    let mut ancestor = target.parent();
    while let Some(a) = ancestor {
        if std::fs::symlink_metadata(a).is_ok() {
            return a
                .canonicalize()
                .map(|ac| ac.starts_with(&base_canon))
                .unwrap_or(false);
        }
        ancestor = a.parent();
    }
    true
}

fn bundle_ref_container_fail_fast(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    container_key: &str,
    item_noun: &str,
    base_dir: &std::path::Path,
) -> Result<(), ProjectParseError> {
    let container_val = match obj.get_mut(container_key) {
        Some(v) => v,
        None => return Ok(()),
    };
    let arr = container_val.as_array_mut().ok_or_else(|| {
        ProjectParseError::Validation(format!("'{}' must be an array", container_key))
    })?;

    for item in arr.iter_mut() {
        if let Some(item_obj) = item.as_object() {
            let ref_path = item_obj
                .get("$ref")
                .or_else(|| item_obj.get("src"))
                .and_then(|v| v.as_str());

            if let Some(ref_path) = ref_path {
                let full_ref_path = join_contained(base_dir, ref_path).ok_or_else(|| {
                    ProjectParseError::Reference(format!(
                        "Referenced {} path '{}' escapes the project directory",
                        item_noun, ref_path
                    ))
                })?;
                let loaded_raw = std::fs::read_to_string(&full_ref_path).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Failed to read referenced {} file {:?}: {}",
                        item_noun, full_ref_path, e
                    ))
                })?;
                let mut loaded_item: serde_json::Value =
                    serde_json::from_str(&loaded_raw).map_err(|e| {
                        ProjectParseError::Reference(format!(
                            "Invalid JSON in referenced {} {:?}: {}",
                            item_noun, full_ref_path, e
                        ))
                    })?;

                let loaded_obj = loaded_item.as_object_mut().ok_or_else(|| {
                    ProjectParseError::Reference(format!(
                        "Referenced {} {:?} must be a JSON object",
                        item_noun, full_ref_path
                    ))
                })?;

                // Apply optional property overrides from the reference object
                for (k, v) in item_obj {
                    if k != "$ref" && k != "src" {
                        loaded_obj.insert(k.clone(), v.clone());
                    }
                }

                *item = loaded_item;
            }
        }
    }
    Ok(())
}

/// Bundles a project value by inlining all external scene/image references ($ref / src)
/// into self-contained objects directly at the raw JSON level.
/// This preserves exact node attributes, styles, and custom fields without converting
/// through lossy or schema-expanding typed structs.
pub fn bundle_project_value(
    raw_val: &serde_json::Value,
    base_dir: &std::path::Path,
) -> Result<serde_json::Value, ProjectParseError> {
    let mut bundled = raw_val.clone();
    let obj = bundled.as_object_mut().ok_or_else(|| {
        ProjectParseError::Validation("Project root must be a JSON object".to_string())
    })?;
    bundle_ref_container_fail_fast(obj, "scenes", "scene", base_dir)?;
    bundle_ref_container_fail_fast(obj, "images", "image", base_dir)?;
    Ok(bundled)
}

/// Bundled project plus per-scene file provenance.
///
/// `scene_sources[i]` parallels `value["scenes"][i]`: `Some("scenes/foo.json")`
/// when that scene was inlined from an external `$ref`/`src` file (the ref
/// path as written in the project, forward slashes), `None` when the scene
/// is inline in the main project file. `issues` holds non-fatal per-scene
/// bundle failures (missing file, invalid JSON, non-object) so validation
/// can still report errors for every other scene instead of failing
/// all-or-nothing.
pub struct BundledProject {
    pub value: serde_json::Value,
    pub scene_sources: Vec<Option<String>>,
    pub issues: Vec<ValidationError>,
}

fn bundle_ref_container_with_provenance(
    bundled: &mut serde_json::Value,
    container_key: &str,
    item_noun: &str,
    base_dir: &std::path::Path,
    scene_sources: &mut Vec<Option<String>>,
    issues: &mut Vec<ValidationError>,
) {
    if let Some(items_arr) = bundled
        .get_mut(container_key)
        .and_then(|v| v.as_array_mut())
    {
        for (idx, item) in items_arr.iter_mut().enumerate() {
            let ref_path_opt = item
                .as_object()
                .and_then(|o| o.get("$ref").or_else(|| o.get("src")))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            match ref_path_opt {
                None => scene_sources.push(None),
                Some(ref_path) => {
                    let display = ref_path.replace('\\', "/");
                    let loaded: Result<serde_json::Value, String> =
                        match join_contained(base_dir, &ref_path) {
                            None => Err(format!(
                                "Referenced {} path '{}' escapes the project directory",
                                item_noun, display
                            )),
                            Some(full_ref_path) => std::fs::read_to_string(&full_ref_path)
                                .map_err(|e| {
                                    format!(
                                        "Failed to read referenced {} file '{}': {}",
                                        item_noun, display, e
                                    )
                                })
                                .and_then(|raw| {
                                    serde_json::from_str(&raw).map_err(|e| {
                                        format!(
                                            "Invalid JSON in referenced {} file '{}': {}",
                                            item_noun, display, e
                                        )
                                    })
                                }),
                        };
                    match loaded {
                        Err(msg) => {
                            issues.push(ValidationError {
                                path: format!("/{}/{}", container_key, idx),
                                message: format!(
                                    "Modular {} reference error: {}",
                                    item_noun, msg
                                ),
                                severity: crate::validator::ValidationSeverity::Error,
                                suggestion: Some(format!(
                                    "Ensure '{}' exists relative to the project file and contains a valid {} JSON object with \"id\" and \"nodes\".",
                                    display, item_noun
                                )),
                                scene: item
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string()),
                                scene_index: Some(idx),
                                node_id: None,
                                node_tag: None,
                                file: None,
                            });
                            // Keep the stub so structural validation still
                            // checks the reference wrapper itself.
                            scene_sources.push(None);
                        }
                        Ok(mut loaded_item) => {
                            let is_obj = loaded_item.as_object().is_some();
                            if !is_obj {
                                issues.push(ValidationError {
                                    path: format!("/{}/{}", container_key, idx),
                                    message: format!(
                                        "Modular {} reference error: referenced {} file '{}' must be a JSON object",
                                        item_noun, item_noun, display
                                    ),
                                    severity: crate::validator::ValidationSeverity::Error,
                                    suggestion: Some(format!(
                                        "{} files must be objects like {{\"id\": \"...\", \"nodes\": [...]}}.",
                                        if item_noun == "scene" { "Scene" } else { "Image" }
                                    )),
                                    scene: None,
                                    scene_index: Some(idx),
                                    node_id: None,
                                    node_tag: None,
                                    file: None,
                                });
                                scene_sources.push(None);
                                continue;
                            }
                            if let (Some(dst), Some(src)) =
                                (loaded_item.as_object_mut(), item.as_object())
                            {
                                for (k, v) in src {
                                    if k != "$ref" && k != "src" {
                                        dst.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                            *item = loaded_item;
                            scene_sources.push(Some(display));
                        }
                    }
                }
            }
        }
    }
}

/// Best-effort per-scene/per-image bundling: inline every resolvable external
/// reference, keep unresolvable `$ref` stubs in place, and return one
/// [`ValidationError`] per failure (path `/scenes/N` or `/images/N`) instead
/// of aborting with `Err`.
pub fn bundle_project_value_with_provenance(
    raw_val: &serde_json::Value,
    base_dir: &std::path::Path,
) -> BundledProject {
    let mut bundled = raw_val.clone();
    let mut scene_sources: Vec<Option<String>> = Vec::new();
    let mut issues: Vec<ValidationError> = Vec::new();

    if bundled
        .get("scenes")
        .and_then(|v| v.as_array())
        .is_some()
    {
        bundle_ref_container_with_provenance(
            &mut bundled,
            "scenes",
            "scene",
            base_dir,
            &mut scene_sources,
            &mut issues,
        );
    } else if bundled
        .get("images")
        .and_then(|v| v.as_array())
        .is_some()
    {
        bundle_ref_container_with_provenance(
            &mut bundled,
            "images",
            "image",
            base_dir,
            &mut scene_sources,
            &mut issues,
        );
    }

    BundledProject {
        value: bundled,
        scene_sources,
        issues,
    }
}

/// Annotates a [`ValidationReport`] with origin files: scene-scoped issues
/// (those with `scene_index`) get `file = scene_sources[idx]` when that
/// scene came from an external file, otherwise `file = main_file`;
/// project-level issues get `file = main_file`. Existing `file` values are
/// never overwritten. Pass `main_file` as the project file name
/// (e.g. `"project.json"`) so single-file (fully bundled) projects still
/// identify the file to fix.
pub fn annotate_report_with_sources(
    mut report: crate::validator::ValidationReport,
    scene_sources: &[Option<String>],
    main_file: Option<&str>,
) -> crate::validator::ValidationReport {
    let main = main_file.map(|s| s.to_string());
    let fix = |issue: &mut ValidationError| {
        if issue.file.is_some() {
            return;
        }
        if let Some(idx) = issue.scene_index {
            if let Some(Some(src)) = scene_sources.get(idx) {
                issue.file = Some(src.clone());
                return;
            }
        }
        issue.file = main.clone();
    };
    for issue in report.errors.iter_mut().chain(report.warnings.iter_mut()) {
        fix(issue);
    }
    report
}

/// Validates a (possibly bundled) project value and stamps every issue with
/// its origin file. `scene_sources` parallels `root["scenes"]` (see
/// [`bundle_project_value_with_provenance`]); `main_file` is the project
/// file name used for inline scenes and project-level issues.
pub fn validate_project_value_with_sources(
    root: &serde_json::Value,
    scene_sources: &[Option<String>],
    main_file: Option<&str>,
) -> crate::validator::ValidationReport {
    let report = crate::validator::validate_project_structure(root);
    annotate_report_with_sources(report, scene_sources, main_file)
}

/// Bundles a modular project file into a single monolithic Project JSON file where all external
/// scenes are inlined. Preserves exact node attributes, styles, and custom formatting.
pub fn bundle_project_file(
    input_path: impl AsRef<std::path::Path>,
    output_path: impl AsRef<std::path::Path>,
) -> Result<serde_json::Value, ProjectParseError> {
    let in_path = input_path.as_ref();
    let base_dir = project_base_dir(in_path);
    let raw = std::fs::read_to_string(in_path)?;
    let raw_val: serde_json::Value = serde_json::from_str(&raw)?;

    let bundled_val = bundle_project_value(&raw_val, base_dir)?;

    let out_path = output_path.as_ref();
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let json_str = serde_json::to_string_pretty(&bundled_val)?;
    std::fs::write(out_path, json_str)?;

    Ok(bundled_val)
}


/// Units with a defined resolution in the engine. Values are only flagged
/// when they are *purely* a number plus a unit outside this list (e.g.
/// `12foo`), so free-form strings (`transform`, `background`, `boxShadow`,
/// `fontFamily`, …) are untouched.
const SUPPORTED_UNITS: [&str; 31] = [
    "px", "%", "em", "rem", "vh", "vw", "vmin", "vmax", "ch", "ex", "lh", "rlh", "in", "cm",
    "mm", "q", "pt", "pc", "deg", "rad", "grad", "turn", "fr", "s", "ms", "hz", "khz", "dpi",
    "dpcm", "dppx", "x",
];

fn value_has_unsupported_unit(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let suffix_start = trimmed
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphabetic() || *c == '%')
        .last()
        .map(|(i, _)| i)?;
    if suffix_start == 0 {
        return None;
    }
    let (number, unit) = trimmed.split_at(suffix_start);
    if number.trim().parse::<f32>().is_err() {
        return None;
    }
    if SUPPORTED_UNITS.contains(&unit.to_ascii_lowercase().as_str()) {
        return None;
    }
    Some(unit.to_string())
}

/// Walks the raw JSON looking for a style value the engine cannot parse,
/// returning a message with the property path (`scenes[0].nodes[1].style.padding`).
/// Only values inside `"style"` objects are checked: outside them, strings
/// like `tag: "3d"` or `attrs.value: "132.3k"` are not CSS lengths.
fn find_unsupported_unit(value: &serde_json::Value, path: &str, in_style: bool) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                let child_path = if key == "style" {
                    format!("{}.style", path)
                } else if path == "project" {
                    key.clone()
                } else {
                    format!("{}.{}", path, key)
                };
                // `customProperties` (`--*` keys) hold arbitrary tokens, not lengths.
                let child_in_style = (in_style || key == "style")
                    && key != "customProperties"
                    && !key.starts_with("--");
                if child_in_style {
                    if let serde_json::Value::String(s) = child {
                        if let Some(unit) = value_has_unsupported_unit(s) {
                            return Some(format!(
                                "{}: \"{}\" uses \"{}\", which the engine cannot resolve — use px, %, em, rem, vh, vw, vmin, vmax, ch, ex, lh, rlh, in, cm, mm, q, pt, pc, or a plain number",
                                child_path, s, unit
                            ));
                        }
                    }
                }
                if let Some(msg) = find_unsupported_unit(child, &child_path, child_in_style) {
                    return Some(msg);
                }
            }
            None
        }
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(i, child)| find_unsupported_unit(child, &format!("{}[{}]", path, i), in_style)),
        _ => None,
    }
}

fn extract_project_variables(
    val: &serde_json::Value,
    vars_map: &mut std::collections::HashMap<String, String>,
) {
    if let Some(vars_obj) = val.get("variables").and_then(|v| v.as_object()) {
        for (k, v) in vars_obj {
            if let Some(s) = v.as_str() {
                vars_map.insert(k.clone(), s.to_string());
            } else if let Some(inner) = v.as_object() {
                if let Some(s) = inner.get("value").and_then(|val| val.as_str()) {
                    vars_map.insert(k.clone(), s.to_string());
                } else if let Some(n) = inner.get("value").and_then(|val| val.as_f64()) {
                    vars_map.insert(k.clone(), n.to_string());
                }
            } else if let Some(n) = v.as_f64() {
                vars_map.insert(k.clone(), n.to_string());
            }
        }
    }
}

fn resolve_theme_into_vars(
    val: &mut serde_json::Value,
    base_dir: &std::path::Path,
    vars_map: &mut std::collections::HashMap<String, String>,
) -> Result<(), ProjectParseError> {
    // Resolve `theme` (preset / `$ref` / inline): loads external brand.json,
    // expands `${colors.*}`, publishes `theme.*` variables, and normalizes to
    // inline so typed parsing sees guardrails without further IO.
    if val.get("theme").is_some() {
        match crate::theme::resolve_theme_value(val, base_dir) {
            Ok(Some(theme)) => {
                for (k, v) in theme.color_variables() {
                    vars_map.entry(k).or_insert(v);
                }
                for (k, v) in &theme.colors {
                    vars_map.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            Ok(None) => {}
            Err(e) => return Err(ProjectParseError::Validation(e)),
        }
    }
    Ok(())
}

/// Parses a raw project JSON string without resolving external scene references.
pub fn parse_raw_project_json(raw_json: &str) -> Result<RawProject, ProjectParseError> {
    let val: serde_json::Value = serde_json::from_str(raw_json)?;
    let raw_project: RawProject = serde_json::from_value(val)?;
    Ok(raw_project)
}

/// Parses and deserializes a project JSON string with an explicit base directory
/// for resolving external scene references ($ref or src).
pub fn parse_project_json_with_base_dir(
    raw_json: &str,
    base_dir: &std::path::Path,
) -> Result<Project, ProjectParseError> {
    let mut val: serde_json::Value = serde_json::from_str(raw_json)?;

    // Fail with an actionable message before serde's untagged-enum buffering
    // swallows the real cause (a style value like `"1em"` otherwise surfaces as
    // "data did not match any variant of untagged enum SceneItem").
    if let Some(msg) = find_unsupported_unit(&val, "project", false) {
        return Err(ProjectParseError::Validation(msg));
    }

    // Extract variables if present
    let mut vars_map = std::collections::HashMap::new();
    extract_project_variables(&val, &mut vars_map);
    if !vars_map.is_empty() {
        substitute_variables(&mut val, &vars_map);
    }

    resolve_theme_into_vars(&mut val, base_dir, &mut vars_map)?;

    let raw_project: RawProject = serde_json::from_value(val)?;
    let mut resolved_scenes = Vec::with_capacity(raw_project.scenes.len());

    for scene_item in raw_project.scenes {
        match scene_item {
            SceneItem::Inline(scene) => {
                resolved_scenes.push(scene);
            }
            SceneItem::Reference(scene_ref) => {
                let ref_path = base_dir.join(&scene_ref.ref_path);
                let scene_raw = std::fs::read_to_string(&ref_path).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Failed to read referenced scene file {:?}: {}",
                        ref_path, e
                    ))
                })?;
                let mut scene_val: serde_json::Value = serde_json::from_str(&scene_raw).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Failed to parse referenced scene JSON {:?}: {}",
                        ref_path, e
                    ))
                })?;

                if !vars_map.is_empty() {
                    substitute_variables(&mut scene_val, &vars_map);
                }

                let mut scene: Scene = serde_json::from_value(scene_val).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Invalid scene schema in {:?}: {}",
                        ref_path, e
                    ))
                })?;

                // Apply optional property overrides from scene_ref
                if let Some(id) = scene_ref.id {
                    scene.id = id;
                }
                if let Some(duration) = scene_ref.duration {
                    scene.duration = Some(duration);
                }
                if let Some(background) = scene_ref.background {
                    scene.background = Some(background);
                }
                if let Some(transition) = scene_ref.transition {
                    scene.transition = Some(transition);
                }

                resolved_scenes.push(scene);
            }
        }
    }

    Ok(Project {
        version: raw_project.version,
        meta: raw_project.meta,
        variables: raw_project.variables,
        fonts: raw_project.fonts,
        audio: raw_project.audio,
        outro: raw_project.outro,
        tts: raw_project.tts,
        theme: raw_project.theme,
        auto_sfx: raw_project.auto_sfx,
        scenes: resolved_scenes,
        overlays: raw_project.overlays,
        templates: raw_project.templates,
        styles: raw_project.styles,
        keyframes: raw_project.keyframes,
    })
}

/// Parses and deserializes an image project JSON string with an explicit base
/// directory for resolving external image references ($ref or src).
///
/// Applies `${variables}` substitution and theme resolution identically to
/// [`parse_project_json_with_base_dir`].
pub fn parse_image_project_json_with_base_dir(
    raw_json: &str,
    base_dir: &std::path::Path,
) -> Result<ImageProject, ProjectParseError> {
    let mut val: serde_json::Value = serde_json::from_str(raw_json)?;

    if let Some(msg) = find_unsupported_unit(&val, "project", false) {
        return Err(ProjectParseError::Validation(msg));
    }

    let mut vars_map = std::collections::HashMap::new();
    extract_project_variables(&val, &mut vars_map);
    if !vars_map.is_empty() {
        substitute_variables(&mut val, &vars_map);
    }

    resolve_theme_into_vars(&mut val, base_dir, &mut vars_map)?;

    let raw_project: RawImageProject = serde_json::from_value(val)?;
    let mut resolved_images = Vec::with_capacity(raw_project.images.len());

    for image_item in raw_project.images {
        match image_item {
            ImageItem::Inline(spec) => resolved_images.push(spec),
            ImageItem::Reference(image_ref) => {
                let full_ref_path = join_contained(base_dir, &image_ref.ref_path)
                    .ok_or_else(|| {
                        ProjectParseError::Reference(format!(
                            "Referenced image path '{}' escapes the project directory",
                            image_ref.ref_path
                        ))
                    })?;
                let image_raw = std::fs::read_to_string(&full_ref_path).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Failed to read referenced image file {:?}: {}",
                        full_ref_path, e
                    ))
                })?;
                let mut image_val: serde_json::Value =
                    serde_json::from_str(&image_raw).map_err(|e| {
                        ProjectParseError::Reference(format!(
                            "Failed to parse referenced image JSON {:?}: {}",
                            full_ref_path, e
                        ))
                    })?;

                if !vars_map.is_empty() {
                    substitute_variables(&mut image_val, &vars_map);
                }

                if !image_val.is_object() {
                    return Err(ProjectParseError::Reference(format!(
                        "Referenced image {:?} must be a JSON object",
                        full_ref_path
                    )));
                }

                // Apply inline override fields from the reference before typed
                // deserialization (so a ref may supply `id` for a file).
                let overrides = serde_json::to_value(&image_ref).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Invalid image reference for {:?}: {}",
                        full_ref_path, e
                    ))
                })?;
                if let (Some(dst), Some(src)) =
                    (image_val.as_object_mut(), overrides.as_object())
                {
                    for (k, v) in src {
                        if k != "$ref" {
                            dst.insert(k.clone(), v.clone());
                        }
                    }
                }

                let spec: ImageSpec = serde_json::from_value(image_val).map_err(|e| {
                    ProjectParseError::Reference(format!(
                        "Invalid image schema in {:?}: {}",
                        full_ref_path, e
                    ))
                })?;
                resolved_images.push(spec);
            }
        }
    }

    Ok(ImageProject {
        version: raw_project.version,
        meta: raw_project.meta,
        variables: raw_project.variables,
        fonts: raw_project.fonts,
        theme: raw_project.theme,
        overlays: raw_project.overlays,
        templates: raw_project.templates,
        styles: raw_project.styles,
        keyframes: raw_project.keyframes,
        images: resolved_images,
    })
}

/// Parses and deserializes an image project JSON string, applying theme and
/// variable substitutions. Relative image references resolve against the
/// current working directory.
pub fn parse_image_project_json(raw_json: &str) -> Result<ImageProject, ProjectParseError> {
    parse_image_project_json_with_base_dir(raw_json, std::path::Path::new("."))
}

/// Parses and deserializes a project JSON string, applying theme and variable substitutions.
/// Relative scene references are resolved relative to the current working directory.
pub fn parse_project_json(raw_json: &str) -> Result<Project, ProjectParseError> {
    parse_project_json_with_base_dir(raw_json, std::path::Path::new("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_social_post_json() {
        let json = r##"{
          "version": "1.0",
          "meta": {
            "title": "Social Post",
            "width": 1080,
            "height": 1920,
            "fps": 30
          },
          "scenes": [
            {
              "id": "main",
              "duration": "5s",
              "background": "${bg}",
              "nodes": [
                {
                  "tag": "h1",
                  "content": "PORTRAIT MODE",
                  "style": {
                    "color": "${accent}",
                    "fontSize": "120px",
                    "textAlign": "center"
                  },
                  "animationIn": {
                    "preset": "zoomIn",
                    "duration": "1s"
                  }
                }
              ]
            }
          ],
          "variables": {
            "bg": "#111111",
            "accent": "#ff00ff"
          }
        }"##;

        let proj = parse_project_json(json).expect("Failed to parse project");
        assert_eq!(proj.meta.title, "Social Post");
        assert_eq!(proj.meta.width, 1080);
        assert_eq!(proj.meta.height, 1920);
        assert_eq!(proj.scenes.len(), 1);
        let scene = &proj.scenes[0];
        assert_eq!(scene.background.as_deref(), Some("#111111"));
        let h1 = &scene.nodes[0];
        assert_eq!(h1.tag, "h1");
        assert_eq!(h1.content.as_deref(), Some("PORTRAIT MODE"));
        assert_eq!(h1.style.as_ref().unwrap().color, Some(Color::new(1.0, 0.0, 1.0, 1.0)));
        assert_eq!(h1.style.as_ref().unwrap().font_size, Some(LengthPercentage::Points(120.0)));
    }

    #[test]
    fn test_parse_project_with_scene_references() {
        let temp_dir = std::env::temp_dir().join("j2v_test_modular_scenes");
        let _ = std::fs::create_dir_all(&temp_dir);

        let scene1_path = temp_dir.join("scene1.json");
        std::fs::write(
            &scene1_path,
            r##"{
                "id": "scene-one",
                "duration": "3s",
                "background": "#ff0000",
                "nodes": [
                    { "tag": "h1", "content": "Scene One Content" }
                ]
            }"##,
        ).unwrap();

        let scene2_path = temp_dir.join("scene2.json");
        std::fs::write(
            &scene2_path,
            r##"{
                "id": "scene-two",
                "duration": "4s",
                "background": "${themeBg}",
                "nodes": [
                    { "tag": "p", "content": "Scene Two with ${themeColor}" }
                ]
            }"##,
        ).unwrap();

        let project_json = r##"{
            "version": "1.0",
            "meta": { "title": "Modular Project" },
            "variables": {
                "themeBg": "#00ff00",
                "themeColor": "emerald"
            },
            "scenes": [
                { "$ref": "scene1.json", "duration": "5s" },
                { "src": "scene2.json" }
            ]
        }"##;

        let proj = parse_project_json_with_base_dir(project_json, &temp_dir).expect("Failed to parse modular project");
        assert_eq!(proj.scenes.len(), 2);

        // Scene 1 duration was overridden from 3s to 5s
        assert_eq!(proj.scenes[0].id, "scene-one");
        assert_eq!(proj.scenes[0].duration.as_deref(), Some("5s"));
        assert_eq!(proj.scenes[0].background.as_deref(), Some("#ff0000"));
        assert_eq!(proj.scenes[0].nodes[0].content.as_deref(), Some("Scene One Content"));

        // Scene 2 variables were substituted
        assert_eq!(proj.scenes[1].id, "scene-two");
        assert_eq!(proj.scenes[1].duration.as_deref(), Some("4s"));
        assert_eq!(proj.scenes[1].background.as_deref(), Some("#00ff00"));
        assert_eq!(proj.scenes[1].nodes[0].content.as_deref(), Some("Scene Two with emerald"));

        // Clean up
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_missing_reference_file_error() {
        let temp_dir = std::env::temp_dir().join("j2v_test_missing_ref");
        let _ = std::fs::create_dir_all(&temp_dir);

        let project_json = r##"{
            "scenes": [
                { "$ref": "nonexistent_scene.json" }
            ]
        }"##;

        let result = parse_project_json_with_base_dir(project_json, &temp_dir);
        assert!(result.is_err());
        match result.err().unwrap() {
            ProjectParseError::Reference(msg) => {
                assert!(msg.contains("nonexistent_scene.json"));
            }
            other => panic!("Expected Reference error, got {:?}", other),
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_node_and_style_serialization_skips_unset_properties() {
        // Node with no style and no optional fields
        let minimal_node = Node {
            tag: "rect".to_string(),
            ..Default::default()
        };
        let minimal_json = serde_json::to_string(&minimal_node).unwrap();
        assert_eq!(minimal_json, r#"{"tag":"rect"}"#);

        // Node with style containing only color and fontSize
        let mut style = Style::default();
        style.color = Some(Color::new(1.0, 0.0, 0.0, 1.0));
        style.font_size = Some(LengthPercentage::Points(24.0));
        let styled_node = Node {
            tag: "text".to_string(),
            content: Some("Hello World".to_string()),
            style: Some(style),
            ..Default::default()
        };
        let styled_val = serde_json::to_value(&styled_node).unwrap();
        let styled_obj = styled_val.as_object().unwrap();

        assert_eq!(styled_obj.get("tag").unwrap(), "text");
        assert_eq!(styled_obj.get("content").unwrap(), "Hello World");
        assert!(!styled_obj.contains_key("id"));
        assert!(!styled_obj.contains_key("start"));
        assert!(!styled_obj.contains_key("duration"));
        assert!(!styled_obj.contains_key("attrs"));
        assert!(!styled_obj.contains_key("animations"));
        assert!(!styled_obj.contains_key("children"));

        let style_obj = styled_obj.get("style").unwrap().as_object().unwrap();
        assert_eq!(style_obj.len(), 2);
        assert!(style_obj.contains_key("color"));
        assert!(style_obj.contains_key("fontSize"));
        assert!(!style_obj.contains_key("display"));
        assert!(!style_obj.contains_key("width"));
        assert!(!style_obj.contains_key("height"));
        assert!(!style_obj.contains_key("margin"));

        // Ensure no null values exist anywhere in the serialized tree
        let json_str = serde_json::to_string(&styled_val).unwrap();
        assert!(!json_str.contains("null"), "Found unexpected null: {}", json_str);
    }

    #[test]
    fn test_bundle_project_preserves_raw_structure_and_skips_unset_fields() {
        let temp_dir = std::env::temp_dir().join("j2v_test_bundle_clean");
        let _ = std::fs::create_dir_all(&temp_dir);

        let scene1_path = temp_dir.join("01-intro.json");
        std::fs::write(
            &scene1_path,
            r##"{
                "id": "intro",
                "duration": "2s",
                "nodes": [
                    {
                        "tag": "h1",
                        "content": "Clean Title",
                        "style": { "color": "#ffffff" }
                    }
                ]
            }"##,
        ).unwrap();

        let proj_path = temp_dir.join("project.json");
        std::fs::write(
            &proj_path,
            r##"{
                "version": "1.0",
                "meta": { "title": "Bundle Test", "width": 1920, "height": 1080, "fps": 60 },
                "scenes": [
                    { "$ref": "01-intro.json", "duration": "4s" }
                ]
            }"##,
        ).unwrap();

        let out_path = temp_dir.join("bundled.json");
        let bundled = bundle_project_file(&proj_path, &out_path).expect("bundle failed");

        let out_content = std::fs::read_to_string(&out_path).unwrap();
        assert!(!out_content.contains("null"), "Bundled output contained nulls: {}", out_content);
        assert!(!out_content.contains("\"variables\":"), "Bundled output contained phantom variables");
        assert!(!out_content.contains("\"audio\":"), "Bundled output contained phantom audio");
        assert!(!out_content.contains("\"outro\":"), "Bundled output contained phantom outro");

        // Verify scene duration override was applied
        let scenes = bundled.get("scenes").unwrap().as_array().unwrap();
        assert_eq!(scenes.len(), 1);
        let s0 = &scenes[0];
        assert_eq!(s0.get("id").unwrap(), "intro");
        assert_eq!(s0.get("duration").unwrap(), "4s");

        // Verify node attributes and styles were preserved exactly
        let nodes = s0.get("nodes").unwrap().as_array().unwrap();
        assert_eq!(nodes.len(), 1);
        let node0 = &nodes[0];
        assert_eq!(node0.get("tag").unwrap(), "h1");
        assert_eq!(node0.get("content").unwrap(), "Clean Title");
        let style = node0.get("style").unwrap().as_object().unwrap();
        assert_eq!(style.len(), 1);
        assert_eq!(style.get("color").unwrap(), "#ffffff");
        assert!(!node0.as_object().unwrap().contains_key("attrs"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

#[cfg(test)]
mod style_unit_tests {
    use super::*;

    fn project_with_style(value: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "version": "1.0",
            "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
            "scenes": [{ "id": "s", "duration": "1s", "nodes": [
                { "tag": "table", "style": value, "children": [
                    { "tag": "tr", "children": [{ "tag": "td", "content": "x" }] }
                ]}
            ]}]
        })
    }

    #[test]
    fn rejects_bogus_units_with_a_path() {
        let err = parse_project_json(&project_with_style(serde_json::json!({ "padding": "12foo" })).to_string())
            .expect_err("bogus unit foo must be rejected");
        let msg = err.to_string();
        assert!(msg.contains("scenes[0].nodes[0].style.padding"), "{msg}");
        assert!(msg.contains("px, %"), "{msg}");
        assert!(msg.contains("foo"), "{msg}");
        // Values-4 units that used to be rejected now parse.
        for style in [
            serde_json::json!({ "padding": "1ch" }),
            serde_json::json!({ "padding": "1in" }),
            serde_json::json!({ "fontSize": "12pt" }),
            serde_json::json!({ "width": "2lh" }),
        ] {
            let raw = project_with_style(style.clone()).to_string();
            parse_project_json(&raw).unwrap_or_else(|e| panic!("{style} should parse: {e}"));
        }
    }

    #[test]
    fn accepts_supported_units_and_free_form_strings() {
        for style in [
            serde_json::json!({ "padding": "18px 24px" }),
            serde_json::json!({ "width": "50%" }),
            serde_json::json!({ "padding": 12 }),
            serde_json::json!({ "padding": "1em" }),
            serde_json::json!({ "padding": "2rem" }),
            serde_json::json!({ "width": "10vh" }),
            serde_json::json!({ "width": "10vw" }),
            serde_json::json!({ "width": "10vmin" }),
            serde_json::json!({ "width": "10vmax" }),
            serde_json::json!({ "transform": "translateX(10em) scale(2)" }),
            serde_json::json!({ "boxShadow": "0 4px 12px rgba(0,0,0,0.5)" }),
            serde_json::json!({ "fontFamily": "Inter" }),
        ] {
            let raw = project_with_style(style.clone()).to_string();
            parse_project_json(&raw).unwrap_or_else(|e| panic!("{style} should parse: {e}"));
        }
    }

    #[test]
    fn bundle_and_join_contained_reject_path_escapes() {
        let base = std::env::temp_dir().join("j2v_test_join_contained");
        let _ = std::fs::create_dir_all(&base);
        for bad in ["../secret.json", "a/../../secret.json", "\\secret.json", "C:secret.json", "/etc/passwd"] {
            assert!(join_contained(&base, bad).is_none(), "expected None for {bad}");
            let proj = serde_json::json!({
                "version": "1.0",
                "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
                "scenes": [{ "$ref": bad }]
            });
            assert!(bundle_project_value(&proj, &base).is_err(), "expected bundle err for {bad}");
            let prov = bundle_project_value_with_provenance(&proj, &base);
            assert!(!prov.issues.is_empty(), "expected provenance issue for {bad}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn is_contained_path_fails_closed_when_base_missing() {
        let missing_base = std::env::temp_dir().join("j2v_missing_base_dir_for_containment_test");
        let _ = std::fs::remove_dir_all(&missing_base);
        let candidate = missing_base.join("scene.json");
        assert!(!is_contained_path(&missing_base, &candidate));
        assert!(join_contained(&missing_base, "scene.json").is_none());
    }

    #[test]
    fn project_base_dir_and_join_contained_handle_bare_relative_paths() {
        assert_eq!(
            project_base_dir(std::path::Path::new("project.json")),
            std::path::Path::new(".")
        );
        assert_eq!(
            project_base_dir(std::path::Path::new("sub/project.json")),
            std::path::Path::new("sub")
        );
        // Empty base (from bare filename `.parent()`) normalizes to `.` rather
        // than failing canonicalize() on Windows/Unix.
        assert!(join_contained(std::path::Path::new(""), "crates/j2v-types/Cargo.toml").is_some());
        assert!(join_contained(std::path::Path::new("."), "crates/j2v-types/Cargo.toml").is_some());
    }
}
