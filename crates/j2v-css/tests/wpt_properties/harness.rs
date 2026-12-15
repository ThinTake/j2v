//! WPT per-property evaluation harness: vector schema + live tier
//! detection + the five `check_*` evaluators.
//!
//! Environment mirrors the WPT DOM/cascade assumptions: `800x600`
//! viewport, `16px` root font, `#000000` root color, and the target
//! tree `<div id="container"><div id="target"></div></div>` (or
//! `<div class="t">` for invalid-value checks).

use std::collections::{BTreeMap, HashMap};

use j2v_css::{
    apply_project_stylesheets, compile_stylesheets_with_context, CompileContext, CssDiagnostic,
};
use j2v_types::{
    compute_node_styles_with_theme_and_props, Color, Node, Project, ProjectMeta,
    RegisteredCustomProperty, Scene, StyleContext,
};
use serde::Deserialize;

use super::serializer;

// ---------------------------------------------------------------------------
// JSON schema (mirrors scripts/import-wpt-properties.py output)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Manifest {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub wpt_commit: String,
    #[serde(default)]
    pub modules: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ModuleFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub wpt_commit: String,
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub files: Vec<ModuleEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct ModuleEntry {
    #[serde(default)]
    pub wpt_path: String,
    #[serde(default)]
    pub source_sha256: String,
    #[serde(default)]
    pub setup_css: Option<String>,
    #[serde(default)]
    pub skipped_dynamic_calls: Option<usize>,
    #[serde(default)]
    pub cases: Vec<WptCase>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct WptCase {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub property: String,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub expected: Option<Vec<String>>,
    #[serde(default)]
    pub initial: Option<String>,
}

// ---------------------------------------------------------------------------
// Live Tier detection
// ---------------------------------------------------------------------------

pub fn is_implemented_property(kebab_prop: &str) -> bool {
    let lower = kebab_prop.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "-webkit-text-stroke"
            | "-webkit-text-stroke-color"
            | "-webkit-text-stroke-width"
            | "grid-gap"
            | "grid-row-gap"
            | "grid-column-gap"
    ) {
        return true;
    }
    let camel = j2v_types::validator::fuzzy::kebab_to_camel(&lower);
    j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES.contains(&camel.as_str())
}

// ---------------------------------------------------------------------------
// Cascade + compute plumbing
// ---------------------------------------------------------------------------

const VIEWPORT_W: u32 = 800;
const VIEWPORT_H: u32 = 600;

fn compile_context() -> CompileContext {
    CompileContext {
        viewport_width: VIEWPORT_W as f32,
        viewport_height: VIEWPORT_H as f32,
        root_font_size: 16.0,
    }
}

fn style_context() -> StyleContext {
    StyleContext::new(VIEWPORT_W as f32, VIEWPORT_H as f32, 16.0).with_root_color(Color::BLACK)
}

fn el_id(tag: &str, id: &str) -> Node {
    Node {
        tag: tag.to_string(),
        id: Some(id.to_string()),
        ..Default::default()
    }
}

fn el_class(tag: &str, class: &str) -> Node {
    let mut attrs = HashMap::new();
    attrs.insert(
        "class".to_string(),
        serde_json::Value::String(class.to_string()),
    );
    Node {
        tag: tag.to_string(),
        attrs,
        ..Default::default()
    }
}

fn container_target() -> Vec<Node> {
    let mut container = el_id("div", "container");
    container.children = vec![el_id("div", "target")];
    vec![container]
}

fn make_project(css: &str, nodes: Vec<Node>) -> Project {
    Project {
        version: "1.0".to_string(),
        meta: ProjectMeta {
            width: VIEWPORT_W,
            height: VIEWPORT_H,
            root_font_size: Some(16.0),
            ..Default::default()
        },
        styles: vec![css.to_string()],
        scenes: vec![Scene {
            id: "s1".into(),
            duration: Some("1s".into()),
            background: None,
            transition: None,
            beats: vec![],
            nodes,
        }],
        ..Default::default()
    }
}

/// Cascades `css` onto `nodes` via `apply_project_stylesheets` WITHOUT
/// the computed pass. Returns the cascaded nodes, author diagnostics,
/// whether the compiled sheet retained any rule, and the sheet's
/// `@property` registrations (pre-compute recording evidence).
type CascadeOutcome = (
    Vec<Node>,
    Vec<CssDiagnostic>,
    bool,
    BTreeMap<String, RegisteredCustomProperty>,
);

fn cascade_only(css: &str, nodes: Vec<Node>) -> CascadeOutcome {
    let mut project = make_project(css, nodes);
    let diagnostics = apply_project_stylesheets(&mut project);
    // `apply_project_stylesheets` discards the compiled sheet; recompile
    // (cheap, load-time only) to recover rule retention + registrations.
    let sheet = compile_stylesheets_with_context(&project.styles, &compile_context());
    let rules_empty = sheet.rules.is_empty();
    let registered = sheet.registered_properties.clone();
    let nodes = project.scenes.remove(0).nodes;
    (nodes, diagnostics, rules_empty, registered)
}

fn compute_only(
    nodes: &mut [Node],
    registered: &BTreeMap<String, RegisteredCustomProperty>,
) {
    let ctx = style_context();
    compute_node_styles_with_theme_and_props(nodes, &ctx, None, registered);
}

fn run_full(css: &str, nodes: Vec<Node>) -> (Vec<Node>, Vec<CssDiagnostic>, bool) {
    let (mut nodes, diagnostics, rules_empty, registered) = cascade_only(css, nodes);
    compute_only(&mut nodes, &registered);
    (nodes, diagnostics, rules_empty)
}

fn formatted(nodes: &[Node], prop: &str) -> Option<String> {
    nodes
        .first()
        .and_then(|n| n.style.as_ref())
        .and_then(|s| serializer::format_computed_property(s, prop))
}

fn target_formatted(nodes: &[Node], prop: &str) -> Option<String> {
    nodes
        .first()
        .and_then(|n| n.children.first())
        .and_then(|n| n.style.as_ref())
        .and_then(|s| serializer::format_computed_property(s, prop))
}

fn is_rejection_diagnostic(message: &str, prop: &str) -> bool {
    let m = message.to_ascii_lowercase();
    if m.contains("css parse error") {
        return true;
    }
    let p = prop.trim().to_ascii_lowercase();
    let mentions_prop = p.is_empty()
        || m.contains(&p)
        || (!p.is_empty() && m.contains(&p.replace('-', "")));
    mentions_prop
        && (m.contains("invalid value")
            || m.contains("unknown css property")
            || m.contains("unknown property")
            || m.contains("not supported in style strings")
            || m.contains("could not serialize"))
}

fn target_css(prop: &str, value: &str, setup_css: Option<&str>) -> String {
    format!(
        "{}\n#target {{ {}: {}; }}",
        setup_css.unwrap_or("").trim(),
        prop,
        value
    )
}

// ---------------------------------------------------------------------------
// Evaluators
// ---------------------------------------------------------------------------

/// The declaration must be accepted: no fatal parse errors or
/// rejection diagnostics for `prop`, and `#target` must actually record
/// the property before compute (typed field / raw decl / CSS-wide
/// keyword) and afterwards (populated field) — silent drops fail.
pub fn check_valid(
    prop: &str,
    value: &str,
    _expected_list: &[String],
    setup_css: Option<&str>,
) -> Result<(), String> {
    let css = target_css(prop, value, setup_css);
    let (mut nodes, diagnostics, _rules_empty, registered) =
        cascade_only(&css, container_target());

    let rejected: Vec<&str> = diagnostics
        .iter()
        .filter(|d| is_rejection_diagnostic(&d.message, prop))
        .map(|d| d.message.as_str())
        .collect();
    if !rejected.is_empty() {
        return Err(format!(
            "check_valid: '{prop}: {value}' was rejected ({})",
            rejected.join("; ")
        ));
    }

    // Pre-compute recording evidence on #target.
    let pre_recorded = target_formatted(&nodes, prop).is_some();
    if !pre_recorded {
        return Err(format!(
            "check_valid: '{prop}: {value}' was silently dropped (not recorded on #target before compute)"
        ));
    }

    compute_only(&mut nodes, &registered);

    let post = target_formatted(&nodes, prop);
    if post.is_none() {
        // `all: <keyword>` resolves into materialized typed fields; the
        // post-compute evidence is a non-empty computed style.
        let post_style_nonempty = nodes
            .first()
            .and_then(|n| n.children.first())
            .and_then(|n| n.style.as_ref())
            .is_some_and(|s| !s.is_empty());
        let prop_norm = prop.trim().to_ascii_lowercase().replace(['-', '_'], "");
        if !(prop_norm == "all" && post_style_nonempty) {
            return Err(format!(
                "check_valid: '{prop}: {value}' not populated on #target after compute"
            ));
        }
    }
    Ok(())
}

/// The declaration must be rejected: `#target`'s formatted field must
/// match a fresh empty element (no mutation), AND the sheet must show
/// rejection evidence (diagnostics non-empty or no retained rules).
/// Only ever runs on Tier-1 implemented properties.
pub fn check_invalid(prop: &str, value: &str) -> Result<(), String> {
    let css = format!(".t {{ {prop}: {value}; }}");
    let (nodes, diagnostics, rules_empty) = run_full(&css, vec![el_class("div", "t")]);
    let actual = formatted(&nodes, prop);

    let (empty_nodes, _, _) = run_full("", vec![el_class("div", "t")]);
    let empty_actual = formatted(&empty_nodes, prop);

    if actual != empty_actual {
        return Err(format!(
            "check_invalid: '{prop}: {value}' mutated the property (actual {actual:?} != empty {empty_actual:?})"
        ));
    }
    if diagnostics.is_empty() && !rules_empty {
        return Err(format!(
            "check_invalid: '{prop}: {value}' was accepted (no diagnostics and rules retained, actual {actual:?})"
        ));
    }
    Ok(())
}

/// The computed value on `#target` must match one of `expected_list`.
pub fn check_computed(
    prop: &str,
    value: &str,
    expected_list: &[String],
    setup_css: Option<&str>,
) -> Result<(), String> {
    let css = target_css(prop, value, setup_css);
    let (nodes, _, _) = run_full(&css, container_target());
    let actual = target_formatted(&nodes, prop)
        .ok_or_else(|| format!("check_computed: '{prop}: {value}' produced no computed value"))?;
    if expected_list
        .iter()
        .any(|e| serializer::css_values_equivalent(&actual, e))
    {
        return Ok(());
    }
    Err(format!(
        "check_computed: '{prop}: {value}' computed {actual:?}, expected one of {expected_list:?}"
    ))
}

/// `#target` with `setup_css` (if any) must not disagree with `initial`
/// when materialized, and with `#container { prop: other }` both
/// `#container` and `#target` must compute to `other`.
pub fn check_inherited(
    prop: &str,
    initial: &str,
    other: &str,
    setup_css: Option<&str>,
) -> Result<(), String> {
    let base_css = setup_css.unwrap_or("").trim();
    let (empty_nodes, _, _) = run_full(base_css, container_target());
    let empty_actual = target_formatted(&empty_nodes, prop);
    if base_css.is_empty() {
        if let Some(a) = empty_actual.as_deref() {
            if !serializer::css_values_equivalent(a, initial) {
                return Err(format!(
                    "check_inherited: '{prop}' empty #target is Some({a:?}), expected initial {initial:?}"
                ));
            }
        }
    }

    let css = format!("{base_css}\n#container {{ {prop}: {other}; }}");
    let (nodes, _, _) = run_full(&css, container_target());
    let container_actual = formatted(&nodes, prop);
    if !container_actual
        .as_deref()
        .is_some_and(|a| serializer::css_values_equivalent(a, other))
    {
        return Err(format!(
            "check_inherited: '#container {{ {prop}: {other}; }}' container is {container_actual:?}, expected {other:?}"
        ));
    }
    let target_actual = target_formatted(&nodes, prop);
    if !target_actual
        .as_deref()
        .is_some_and(|a| serializer::css_values_equivalent(a, other))
    {
        return Err(format!(
            "check_inherited: #target is {target_actual:?}, expected inherited {other:?}"
        ));
    }
    Ok(())
}

/// With `#container { prop: other }`, `#container` must get `other`
/// AND `#target` must not inherit `other` (must stay at its pre-change
/// baseline, matching `initial` if materialized without `setup_css`).
pub fn check_not_inherited(
    prop: &str,
    initial: &str,
    other: &str,
    setup_css: Option<&str>,
) -> Result<(), String> {
    let base_css = setup_css.unwrap_or("").trim();
    let (empty_nodes, _, _) = run_full(base_css, container_target());
    let before = target_formatted(&empty_nodes, prop);
    if base_css.is_empty() {
        if let Some(a) = before.as_deref() {
            if !serializer::css_values_equivalent(a, initial) {
                return Err(format!(
                    "check_not_inherited: '{prop}' empty #target is Some({a:?}), expected initial {initial:?}"
                ));
            }
        }
    }

    let css = format!("{base_css}\n#container {{ {prop}: {other}; }}");
    let (nodes, _, _) = run_full(&css, container_target());
    let container_actual = formatted(&nodes, prop);
    if !container_actual
        .as_deref()
        .is_some_and(|a| serializer::css_values_equivalent(a, other))
    {
        return Err(format!(
            "check_not_inherited: '#container {{ {prop}: {other}; }}' container is {container_actual:?}, expected {other:?}"
        ));
    }
    let target_actual = target_formatted(&nodes, prop);
    if target_actual != before {
        return Err(format!(
            "check_not_inherited: #target changed from {before:?} to {target_actual:?} (property must not inherit {other:?})"
        ));
    }
    if target_actual
        .as_deref()
        .is_some_and(|a| serializer::css_values_equivalent(a, other))
        && !serializer::css_values_equivalent(initial, other)
    {
        return Err(format!(
            "check_not_inherited: #target is {target_actual:?}, matches container {other:?} instead of initial {initial:?}"
        ));
    }
    Ok(())
}

/// Dispatches one extracted WPT case to its evaluator.
pub fn run_case(case: &WptCase, setup_css: Option<&str>) -> Result<(), String> {
    let prop = case.property.as_str();
    let value = case
        .value
        .as_deref()
        .ok_or_else(|| format!("case '{}' is missing a value", case.id))?;
    let expected: &[String] = case.expected.as_deref().unwrap_or(&[]);
    match case.kind.as_str() {
        "valid" => check_valid(prop, value, expected, setup_css),
        "invalid" => check_invalid(prop, value),
        "computed" => check_computed(prop, value, expected, setup_css),
        "inherited" | "not_inherited" => {
            let initial = case
                .initial
                .as_deref()
                .ok_or_else(|| format!("case '{}' is missing an initial value", case.id))?;
            if case.kind == "inherited" {
                check_inherited(prop, initial, value, setup_css)
            } else {
                check_not_inherited(prop, initial, value, setup_css)
            }
        }
        other => Err(format!("case '{}' has unknown kind '{other}'", case.id)),
    }
}
