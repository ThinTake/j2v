//! Phase 3: native WPT animation-interpolation conformance harness.
//!
//! Loads every module JSON registered in `wpt_vectors/manifest.json`,
//! executes the extracted `test_interpolation` cases for Tier-1
//! (implemented) properties against the real `@keyframes` engine
//! (`evaluate_css_transform_opacity_with_base` +
//! `evaluate_css_animation`), skips Tier-2 (roadmap) properties via
//! `wpt_interpolation_xfail.json`'s `unimplemented_properties`, and
//! enforces the triple ratchet (`FAIL`, `XPASS`, `STALE_XFAIL`,
//! `STALE_ROADMAP`, `PROMOTE_ROADMAP_PROPERTY`) exactly as Phase 2.
//! With the initial empty manifest this suite passes cleanly and the
//! 5 canaries + 2 smoke tests below prove the harness bites.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use j2v_animation::{
    evaluate_css_animation, evaluate_css_transform_opacity_with_base, AnimationFillMode, Easing,
    ParsedAnimationSpec,
};
use j2v_css::{compile_stylesheets_with_context, style_from_declaration_str, CompileContext};
use j2v_types::{Color, LengthPercentage, LengthPercentageAuto, Style, StyleContext};
use serde::{Deserialize, Serialize};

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
    pub cases: Vec<InterpCase>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterpCase {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub property: String,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(rename = "from", default)]
    pub from_value: String,
    #[serde(rename = "to", default)]
    pub to_value: String,
    #[serde(default)]
    pub underlying: Option<String>,
    #[serde(default)]
    pub expectations: Vec<Expectation>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Expectation {
    #[serde(default)]
    pub at: f64,
    #[serde(default)]
    pub expect: String,
}

// ---------------------------------------------------------------------------
// Live Tier detection (identical to Phase 2)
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
// Two-tier xfail manifest + triple ratchet (mirrors Phase 2)
// ---------------------------------------------------------------------------

pub const ALLOWED_CATEGORIES: &[&str] = &[
    "unsupported_syntax",
    "intentional_scope",
    "engine_bug",
    "serializer_gap",
];

#[derive(Debug, Clone, Deserialize)]
pub struct XfailEntry {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct XfailManifest {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub unimplemented_properties: BTreeMap<String, String>,
    #[serde(default)]
    pub entries: BTreeMap<String, XfailEntry>,
}

#[derive(Debug, Default)]
pub struct RatchetReport {
    pub passed: usize,
    pub xfailed: usize,
    pub roadmap_skipped: usize,
    pub failures: Vec<String>,
    pub xpasses: Vec<String>,
    pub stale_xfails: Vec<String>,
    pub stale_roadmap: Vec<String>,
    pub promote_roadmap: Vec<String>,
}

impl RatchetReport {
    pub fn is_clean(&self) -> bool {
        self.failures.is_empty()
            && self.xpasses.is_empty()
            && self.stale_xfails.is_empty()
            && self.stale_roadmap.is_empty()
            && self.promote_roadmap.is_empty()
    }
}

pub fn load_xfail(path: &Path) -> Result<XfailManifest, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load_default_xfail() -> Result<XfailManifest, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wpt_interpolation_xfail.json");
    load_xfail(&path)
}

/// Structural validation: schema version, allowed categories, and
/// non-blank reasons in both maps. Returns human-readable errors.
pub fn validate_xfail(manifest: &XfailManifest) -> Vec<String> {
    let mut errors = Vec::new();
    if manifest.schema_version != 1 {
        errors.push(format!(
            "wpt_interpolation_xfail.json: schema_version {} != 1",
            manifest.schema_version
        ));
    }
    for (id, entry) in &manifest.entries {
        if !ALLOWED_CATEGORIES.contains(&entry.category.as_str()) {
            errors.push(format!(
                "wpt_interpolation_xfail.json: entry '{id}' has category '{}', expected one of {}",
                entry.category,
                ALLOWED_CATEGORIES.join(", ")
            ));
        }
        if entry.reason.trim().is_empty() {
            errors.push(format!(
                "wpt_interpolation_xfail.json: entry '{id}' has a blank reason"
            ));
        }
    }
    for (prop, reason) in &manifest.unimplemented_properties {
        if reason.trim().is_empty() {
            errors.push(format!(
                "wpt_interpolation_xfail.json: unimplemented_properties '{prop}' has a blank reason"
            ));
        }
    }
    errors
}

/// Executes every case under the two-tier rules and collects the
/// ratchet report without panicking (see [`assert_clean`]).
pub fn run_cases<I>(cases: I, manifest: &XfailManifest) -> RatchetReport
where
    I: Iterator<Item = InterpCase>,
{
    let mut report = RatchetReport::default();

    for error in validate_xfail(manifest) {
        report.failures.push(format!(
            "FAIL: invalid wpt_interpolation_xfail.json: {error}"
        ));
    }

    // Pre-check roadmap properties against the live Tier-1 set.
    for prop in manifest.unimplemented_properties.keys() {
        if is_implemented_property(prop) {
            report.promote_roadmap.push(format!(
                "PROMOTE_ROADMAP_PROPERTY: '{prop}' is now in KNOWN_CSS_PROPERTIES — remove from unimplemented_properties to activate its WPT tests!"
            ));
        }
    }

    let mut hit_entries: HashSet<String> = HashSet::new();
    let mut hit_roadmap: HashSet<String> = HashSet::new();

    for case in cases {
        if manifest
            .unimplemented_properties
            .contains_key(&case.property)
        {
            hit_roadmap.insert(case.property.clone());
            report.roadmap_skipped += 1;
            continue;
        }
        if !is_implemented_property(&case.property) {
            report.failures.push(format!(
                "FAIL: '{}' untracked unimplemented property '{}': add to unimplemented_properties or implement in KNOWN_CSS_PROPERTIES",
                case.id, case.property
            ));
            continue;
        }

        let in_entries = manifest.entries.contains_key(&case.id);
        if in_entries {
            hit_entries.insert(case.id.clone());
        }
        match (check_interpolation(&case), in_entries) {
            (Ok(()), false) => report.passed += 1,
            (Err(_), true) => report.xfailed += 1,
            (Ok(()), true) => report.xpasses.push(format!(
                "XPASS: '{}' ({}) passes but is listed in wpt_interpolation_xfail.json entries — remove it",
                case.id, case.property
            )),
            (Err(msg), false) => report.failures.push(format!(
                "FAIL: '{}' ({}): {msg}",
                case.id, case.property
            )),
        }
    }

    for id in manifest.entries.keys() {
        if !hit_entries.contains(id.as_str()) {
            report.stale_xfails.push(id.clone());
        }
    }
    for prop in manifest.unimplemented_properties.keys() {
        if !hit_roadmap.contains(prop.as_str()) {
            report.stale_roadmap.push(prop.clone());
        }
    }

    report
}

/// Panics with a structured report (containing `FAIL`, `XPASS`,
/// `STALE_XFAIL`, `STALE_ROADMAP`, and/or `PROMOTE_ROADMAP_PROPERTY`
/// sections) when the report is not clean.
pub fn assert_clean(report: &RatchetReport) {
    if report.is_clean() {
        return;
    }
    let mut msg = String::from("WPT interpolation ratchet failed:");
    if !report.promote_roadmap.is_empty() {
        msg.push_str("\nPROMOTE_ROADMAP_PROPERTY:");
        for line in &report.promote_roadmap {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    if !report.xpasses.is_empty() {
        msg.push_str("\nXPASS:");
        for line in &report.xpasses {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    if !report.stale_xfails.is_empty() {
        msg.push_str("\nSTALE_XFAIL:");
        for id in &report.stale_xfails {
            msg.push_str(&format!(
                "\n  {id} (listed in entries but never hit — remove it)"
            ));
        }
    }
    if !report.stale_roadmap.is_empty() {
        msg.push_str("\nSTALE_ROADMAP (stale_roadmap):");
        for prop in &report.stale_roadmap {
            msg.push_str(&format!(
                "\n  {prop} (listed in unimplemented_properties but no vector uses it — remove it)"
            ));
        }
    }
    if !report.failures.is_empty() {
        msg.push_str("\nFAIL:");
        for line in &report.failures {
            msg.push_str(&format!("\n  {line}"));
        }
    }
    msg.push_str(&format!(
        "\npassed={} xfailed={} roadmap_skipped={}",
        report.passed, report.xfailed, report.roadmap_skipped
    ));
    panic!("{msg}");
}

// ---------------------------------------------------------------------------
// Keyframe evaluation
// ---------------------------------------------------------------------------

fn compile_interp_keyframes(
    property: &str,
    from: &str,
    to: &str,
) -> Result<BTreeMap<String, j2v_types::animation::KeyframesRule>, String> {
    let css = format!(
        "@keyframes wpt_interp {{ 0% {{ {property}: {from}; }} 100% {{ {property}: {to}; }} }}"
    );
    let ctx = CompileContext {
        viewport_width: 800.0,
        viewport_height: 600.0,
        root_font_size: 16.0,
    };
    let mut sheet = compile_stylesheets_with_context(&[css], &ctx);
    // Resolve keyframe stop relative units / `calc()` before sampling.
    let style_ctx = StyleContext::new(800.0, 600.0, 16.0);
    if let Some(rule) = sheet.keyframes.get_mut("wpt_interp") {
        for stop in &mut rule.stops {
            style_ctx.resolve_keyframe_style(&mut stop.style);
        }
    }
    if sheet.keyframes.contains_key("wpt_interp") {
        Ok(sheet.keyframes)
    } else {
        let diags: Vec<String> = sheet
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect();
        Err(format!(
            "no 'wpt_interp' keyframes compiled for '{property}: {from} -> {to}' (diagnostics: {})",
            diags.join("; ")
        ))
    }
}

fn build_base_style(property: &str, underlying: Option<&str>) -> Style {
    match underlying {
        Some(u) => {
            let decl = format!("{property}: {u}");
            let (mut style, _warnings) = style_from_declaration_str(&decl);
            StyleContext::new(800.0, 600.0, 16.0).resolve_keyframe_style(&mut style);
            style
        }
        None => Style::default(),
    }
}

/// Samples one extracted interpolation case at every `{ at, expect }`
/// point. Both evaluators run at every point: the transform/opacity
/// fast path is the authority for `opacity`/`transform` (the styling
/// evaluator deliberately never writes those channels), while
/// `evaluate_css_animation` supplies every other property into a
/// cloned base style.
pub fn check_interpolation(case: &InterpCase) -> Result<(), String> {
    let property = case.property.trim().to_ascii_lowercase();
    let keyframes = compile_interp_keyframes(&property, &case.from_value, &case.to_value)?;
    let base = build_base_style(&property, case.underlying.as_deref());
    let specs = vec![ParsedAnimationSpec {
        name: "wpt_interp".to_string(),
        duration: 1.0,
        timing_function: Easing::Linear,
        fill_mode: AnimationFillMode::Both,
        ..Default::default()
    }];

    for exp in &case.expectations {
        let local_time = exp.at;
        let mut sampled_style = base.clone();
        evaluate_css_animation(&specs, &keyframes, &mut sampled_style, local_time);
        let (fast_opacity, fast_transform) =
            evaluate_css_transform_opacity_with_base(&specs, &keyframes, &base, local_time);

        let actual: Option<String> = match property.as_str() {
            "opacity" => fast_opacity.map(fmt_num),
            "transform" => fast_transform.clone(),
            _ => format_sampled_property(&sampled_style, &property),
        };
        let actual = actual.ok_or_else(|| {
            format!(
                "interpolation of '{property}' ({} -> {}) at {} produced no sampled value (fast_opacity={fast_opacity:?}, fast_transform={fast_transform:?})",
                case.from_value, case.to_value, exp.at
            )
        })?;
        if !css_values_equivalent(&actual, &exp.expect) {
            return Err(format!(
                "interpolation of '{property}' ({} -> {}) at {} was {actual:?}, expected {:?}",
                case.from_value, case.to_value, exp.at, exp.expect
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Serializer (compact subset for the channels the engine animates,
// plus a generic serde fallback — same approach as Phase 2)
// ---------------------------------------------------------------------------

fn fmt_num(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn fmt_lp(v: &LengthPercentage) -> String {
    match v {
        LengthPercentage::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentage::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentage::Relative(rel) => rel.to_string(),
        LengthPercentage::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_lpa(v: &LengthPercentageAuto) -> String {
    match v {
        LengthPercentageAuto::Auto => "auto".to_string(),
        LengthPercentageAuto::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentageAuto::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentageAuto::Relative(rel) => rel.to_string(),
        LengthPercentageAuto::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_color(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    if (c.a - 1.0).abs() < 0.001 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", fmt_num(c.a))
    }
}

fn camel_to_kebab(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        match ch {
            '_' | ' ' => out.push('-'),
            'A'..='Z' => {
                if i > 0 && !out.ends_with('-') {
                    out.push('-');
                }
                out.push(ch.to_ascii_lowercase());
            }
            _ => out.push(ch.to_ascii_lowercase()),
        }
    }
    out
}

fn opt_enum<T: Serialize>(v: &Option<T>) -> Option<String> {
    v.as_ref().map(enum_css)
}

fn enum_css<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => camel_to_kebab(&s),
        Ok(other) => value_to_css(&other).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

fn value_to_css(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(value_to_css).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        }
        serde_json::Value::Object(_) => Some(v.to_string()),
        serde_json::Value::Null => None,
    }
}

fn norm_key(name: &str) -> String {
    let raw = name.trim().to_ascii_lowercase().replace(['-', '_'], "");
    match raw.as_str() {
        "webkittextstroke" => "textstroke".to_string(),
        "webkittextstrokewidth" => "textstrokewidth".to_string(),
        "webkittextstrokecolor" => "textstrokecolor".to_string(),
        _ => raw,
    }
}

/// Serializes `style`'s sampled value for kebab-case `prop`.
/// `None` means no channel recorded a value for this property.
pub fn format_sampled_property(style: &Style, prop: &str) -> Option<String> {
    let lp = |v: &Option<LengthPercentage>| v.as_ref().map(fmt_lp);
    let lpa = |v: &Option<LengthPercentageAuto>| v.as_ref().map(fmt_lpa);
    let color = |v: &Option<Color>| v.as_ref().map(|c| fmt_color(*c));
    let s = |v: &Option<String>| v.clone();

    let direct: Option<String> = match prop {
        // Colors (interpolated in Oklab by the engine).
        "color" => color(&style.color),
        "background-color" => color(&style.background_color),
        "border-color" => color(&style.border_color),
        "border-top-color" => color(&style.border_top_color),
        "border-right-color" => color(&style.border_right_color),
        "border-bottom-color" => color(&style.border_bottom_color),
        "border-left-color" => color(&style.border_left_color),
        "outline-color" => color(&style.outline_color),
        "text-stroke-color" | "-webkit-text-stroke-color" => color(&style.text_stroke_color),
        "text-decoration-color" => color(&style.text_decoration_color),
        // Lengths / percentages.
        "border-radius" => lp(&style.border_radius),
        "border-top-left-radius" => lp(&style.border_top_left_radius),
        "border-top-right-radius" => lp(&style.border_top_right_radius),
        "border-bottom-left-radius" => lp(&style.border_bottom_left_radius),
        "border-bottom-right-radius" => lp(&style.border_bottom_right_radius),
        "border-width" => lp(&style.border_width),
        "border-top-width" => lp(&style.border_top_width),
        "border-right-width" => lp(&style.border_right_width),
        "border-bottom-width" => lp(&style.border_bottom_width),
        "border-left-width" => lp(&style.border_left_width),
        "letter-spacing" => lp(&style.letter_spacing),
        "word-spacing" => lp(&style.word_spacing),
        "outline-width" => lp(&style.outline_width),
        "outline-offset" => lp(&style.outline_offset),
        "text-stroke-width" | "-webkit-text-stroke-width" => lp(&style.text_stroke_width),
        "text-decoration-thickness" => lp(&style.text_decoration_thickness),
        // Phase 6 typography channels.
        "font-stretch" | "font-width" => style
            .font_stretch
            .as_ref()
            .map(|f| f.as_css_str()),
        "text-indent" => style.text_indent.as_ref().map(|t| t.as_css_str()),
        "text-underline-offset" => style.text_underline_offset.as_ref().map(|o| match o {
            j2v_types::style::TextUnderlineOffset::Auto => "auto".to_string(),
            // Interpolation endpoints keep their calc() form (unlike
            // computed values, which fold pure percentages).
            j2v_types::style::TextUnderlineOffset::Length(lp) => match lp {
                LengthPercentage::Calc(calc) => calc.to_css_string(),
                other => fmt_lp(other),
            },
        }),
        "tab-size" => style.tab_size.as_ref().map(|t| t.as_css_str()),
        "-webkit-text-fill-color" | "webkit-text-fill-color" => {
            color(&style.webkit_text_fill_color)
        }
        "font-size" => lp(&style.font_size),
        "width" => lpa(&style.width),
        "height" => lpa(&style.height),
        "min-width" => lpa(&style.min_width),
        "min-height" => lpa(&style.min_height),
        "max-width" => lpa(&style.max_width),
        "max-height" => lpa(&style.max_height),
        // Strings the styling evaluator interpolates.
        "box-shadow" => s(&style.box_shadow),
        "filter" => s(&style.filter),
        "backdrop-filter" => s(&style.backdrop_filter),
        "clip-path" => s(&style.clip_path),
        "text-shadow" => s(&style.text_shadow),
        "background-position" => s(&style.background_position),
        // Phase 7: background position axes & border-image tracks.
        "background-position-x" => s(&style.background_position_x),
        "background-position-y" => s(&style.background_position_y),
        "border-image-slice" => s(&style.border_image_slice),
        "border-image-width" => s(&style.border_image_width),
        "border-image-outset" => s(&style.border_image_outset),
        "background-size" => s(&style.background_size),
        // Phase 8: multi-column & list-image tracks.
        "column-count" => s(&style.column_count),
        "column-width" => lpa(&style.column_width),
        "column-rule-width" => s(&style.column_rule_width),
        "column-rule-color" => color(&style.column_rule_color),
        "columns" => s(&style.columns),
        "list-style-image" => s(&style.list_style_image).map(|v| {
            // CSSOM serializes url() unquoted when the reference is safe;
            // lightningcss keeps the authored quotes.
            let mut out = v.clone();
            for q in ['"', '\''] {
                let open = format!("url({q}");
                let close = format!("{q})");
                out = out.replace(&open, "url(").replace(&close, ")");
            }
            out
        }),
        "mask-position" => s(&style.mask_position),
        "mask-size" => s(&style.mask_size),
        "transform" => s(&style.transform),
        // Phase 5: individual transforms & motion path (sampled strings).
        "translate" => s(&style.translate),
        "scale" => s(&style.scale),
        "rotate" => s(&style.rotate),
        "transform-box" => s(&style.transform_box),
        "offset" => s(&style.offset),
        "offset-path" => s(&style.offset_path),
        "offset-distance" => s(&style.offset_distance),
        "offset-rotate" => s(&style.offset_rotate),
        "offset-anchor" => s(&style.offset_anchor),
        "offset-position" => s(&style.offset_position),
        // Discrete / enum channels.
        "visibility" => opt_enum(&style.visibility),
        "mix-blend-mode" => opt_enum(&style.mix_blend_mode),
        "border-style" => opt_enum(&style.border_style),
        "border-top-style" => opt_enum(&style.border_top_style),
        "border-right-style" => opt_enum(&style.border_right_style),
        "border-bottom-style" => opt_enum(&style.border_bottom_style),
        "border-left-style" => opt_enum(&style.border_left_style),
        "aspect-ratio" => style
            .aspect_ratio
            .map(|r| r.ratio_value().map(fmt_num).unwrap_or_else(|| "auto".to_string())),
        "margin" => match &style.margin {
            Some(m) => Some(fmt_lpa(m)),
            None => {
                let parts: Vec<String> = [
                    lpa(&style.margin_top),
                    lpa(&style.margin_right),
                    lpa(&style.margin_bottom),
                    lpa(&style.margin_left),
                ]
                .into_iter()
                .flatten()
                .collect();
                if parts.is_empty() {
                    None
                } else if parts.len() == 4 && parts.iter().all(|p| *p == parts[0]) {
                    Some(parts[0].clone())
                } else {
                    Some(parts.join(" "))
                }
            }
        },
        "padding" => match &style.padding {
            Some(e) => {
                let parts = [
                    fmt_lp(&e.top),
                    fmt_lp(&e.right),
                    fmt_lp(&e.bottom),
                    fmt_lp(&e.left),
                ];
                if parts.iter().all(|p| *p == parts[0]) {
                    Some(parts[0].clone())
                } else {
                    Some(parts.join(" "))
                }
            }
            None => {
                let parts: Vec<String> = [
                    lp(&style.padding_top),
                    lp(&style.padding_right),
                    lp(&style.padding_bottom),
                    lp(&style.padding_left),
                ]
                .into_iter()
                .flatten()
                .collect();
                if parts.is_empty() {
                    None
                } else if parts.len() == 4 && parts.iter().all(|p| *p == parts[0]) {
                    Some(parts[0].clone())
                } else {
                    Some(parts.join(" "))
                }
            }
        },
        // Numbers.
        "opacity" => style.opacity.map(fmt_num),
        "flex-grow" => style.flex_grow.map(fmt_num),
        "flex-shrink" => style.flex_shrink.map(fmt_num),
        "z-index" => style.z_index.map(|v| v.to_string()),
        "order" => style.order.map(|v| v.to_string()),
        _ => None,
    };
    if direct.is_some() {
        return direct;
    }

    // Deferred raw declarations / CSS-wide keywords.
    let nk = norm_key(prop);
    for (k, v) in &style.raw_css_decls {
        if norm_key(k) == nk {
            return Some(v.trim().to_string());
        }
    }
    for (k, v) in &style.css_keywords {
        if norm_key(k) == nk {
            return Some(v.as_str().to_string());
        }
    }
    // Generic fallback: any typed field the explicit arms missed.
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(style) {
        let camel = j2v_types::validator::fuzzy::kebab_to_camel(prop);
        if let Some(v) = map.get(&camel) {
            return value_to_css(v);
        }
        if let Some(v) = map.get(prop) {
            return value_to_css(v);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tolerant comparator: ±0.05px for lengths, ±0.01 for numbers,
// ±2/255 for sRGB channels. Units must match exactly.
// ---------------------------------------------------------------------------

const LENGTH_TOL: f64 = 0.05;
const NUMBER_TOL: f64 = 0.01;
const COLOR_TOL: f32 = 2.0 / 255.0;

fn normalize_css(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c.to_ascii_lowercase());
            last_space = false;
        }
    }
    out.replace(", ", ",")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(" / ", "/")
        .replace(" /", "/")
        .replace("/ ", "/")
}

fn top_level_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
                cur.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn split_top_level_commas(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn colors_equivalent(a: &str, b: &str) -> bool {
    let (Some(ca), Some(cb)) = (Color::parse(a), Color::parse(b)) else {
        return false;
    };
    (ca.r - cb.r).abs() <= COLOR_TOL
        && (ca.g - cb.g).abs() <= COLOR_TOL
        && (ca.b - cb.b).abs() <= COLOR_TOL
        && (ca.a - cb.a).abs() <= NUMBER_TOL as f32
}

fn parse_number_unit(token: &str) -> Option<(f64, String)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let mut split_at = t.len();
    for (i, c) in t.char_indices() {
        if c.is_ascii_alphabetic() || c == '%' {
            split_at = i;
            break;
        }
    }
    let (num_str, unit) = t.split_at(split_at);
    let value: f64 = num_str.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some((value, unit.trim().to_ascii_lowercase()))
}

fn parse_ratio_or_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some((a, b)) = t.split_once('/') {
        if a.contains('(') || b.contains('(') {
            return None;
        }
        let den: f64 = b.trim().parse().ok()?;
        if den == 0.0 {
            return None;
        }
        let num: f64 = a.trim().parse().ok()?;
        let v = num / den;
        return if v.is_finite() { Some(v) } else { None };
    }
    let v: f64 = t.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn split_function(token: &str) -> Option<(&str, &str)> {
    let open = token.find('(')?;
    if !token.ends_with(')') {
        return None;
    }
    Some((&token[..open], &token[open + 1..token.len() - 1]))
}

fn tokens_equivalent(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if colors_equivalent(a, b) {
        return true;
    }
    // Functional notation (`translateX(20px)`, `rgb(...)`): same name,
    // comma-separated arguments compared recursively. Only functions whose
    // CSS grammar omits a trailing zero second argument (`translate`, `skew`)
    // may drop it.
    if let (Some((name_a, args_a)), Some((name_b, args_b))) = (split_function(a), split_function(b))
    {
        if name_a != name_b {
            return false;
        }
        let mut parts_a = split_top_level_commas(args_a);
        let mut parts_b = split_top_level_commas(args_b);
        if matches!(name_a, "translate" | "skew") {
            let is_zero = |t: &str| parse_number_unit(t.trim()).is_some_and(|(v, _)| v == 0.0);
            while parts_a.len() > parts_b.len() && parts_a.last().is_some_and(|t| is_zero(t)) {
                parts_a.pop();
            }
            while parts_b.len() > parts_a.len() && parts_b.last().is_some_and(|t| is_zero(t)) {
                parts_b.pop();
            }
        }
        if parts_a.len() != parts_b.len() {
            return false;
        }
        return parts_a
            .iter()
            .zip(&parts_b)
            .all(|(x, y)| css_values_equivalent(x, y));
    }
    // Ratios (`16/9`) vs unitless numbers, or ratio vs ratio.
    if (a.contains('/') || b.contains('/')) && !a.contains('(') && !b.contains('(') {
        if let (Some(va), Some(vb)) = (parse_ratio_or_number(a), parse_ratio_or_number(b)) {
            return (va - vb).abs() <= NUMBER_TOL;
        }
    }
    // Numeric tokens: units must match exactly (never px vs %, px vs
    // em), except angle units which canonicalize to degrees and zero
    // lengths (`0` == `0px`, never `0%`).
    if let (Some((va, ua)), Some((vb, ub))) = (parse_number_unit(a), parse_number_unit(b)) {
        if ua != ub {
            // Zero lengths are equivalent across length units (`0` == `0px`),
            // but percentages (`0%`) are a distinct CSS type.
            let len_units = [
                "", "px", "em", "rem", "vw", "vh", "vmin", "vmax", "cm", "mm", "in", "pt", "pc",
                "ch", "ex", "svw", "svh", "lvw", "lvh", "dvw", "dvh",
            ];
            if va == 0.0
                && vb == 0.0
                && len_units.contains(&ua.as_str())
                && len_units.contains(&ub.as_str())
            {
                return true;
            }
            let to_deg = |v: f64, unit: &str| match unit {
                "deg" => Some(v),
                "grad" => Some(v * 0.9),
                "rad" => Some(v * 180.0 / std::f64::consts::PI),
                "turn" => Some(v * 360.0),
                _ => None,
            };
            return match (to_deg(va, &ua), to_deg(vb, &ub)) {
                (Some(da), Some(db)) => (da - db).abs() <= LENGTH_TOL,
                _ => false,
            };
        }
        let tol = if ua.is_empty() {
            NUMBER_TOL
        } else {
            LENGTH_TOL
        };
        return (va - vb).abs() <= tol;
    }
    false
}

/// Compares an actual sampled value against an expected WPT value:
/// case-insensitive, whitespace-normalized, with tight tolerances
/// (`±0.05px` for lengths, `±0.01` for unitless numbers, `±2/255`
/// per sRGB channel) and no cross-unit confusion. Color tolerance is
/// deliberately not weakened to mask Oklab-vs-sRGB differences.
pub fn css_values_equivalent(actual: &str, expected: &str) -> bool {
    let na = normalize_css(actual);
    let nb = normalize_css(expected);
    if na == nb {
        return true;
    }
    if colors_equivalent(&na, &nb) {
        return true;
    }
    if let (Some(va), Some(vb)) = (parse_ratio_or_number(&na), parse_ratio_or_number(&nb)) {
        if !na.contains('(') && !nb.contains('(') {
            return (va - vb).abs() <= NUMBER_TOL;
        }
    }
    // Corner directions are unordered (`to left bottom` == `to bottom left`).
    let is_dir = |t: &str| matches!(t, "top" | "bottom" | "left" | "right");
    let da: Vec<&str> = na.split(' ').collect();
    let db: Vec<&str> = nb.split(' ').collect();
    if da.len() == db.len()
        && da.len() >= 2
        && da[0] == "to"
        && db[0] == "to"
        && da[1..].iter().all(|t| is_dir(t))
        && db[1..].iter().all(|t| is_dir(t))
        && da[1..].iter().collect::<std::collections::HashSet<_>>()
            == db[1..].iter().collect::<std::collections::HashSet<_>>()
    {
        return true;
    }
    // Identity transform functions (`scale(1, 1)`, `rotate(0deg)`,
    // `translate(0px, 0px)`) emitted by the engine's matrix path carry
    // no visual effect; dropping them from both sides is canonical
    // formatting, not a tolerance change.
    let is_identity_transform = |token: &str| {
        let Some((name, args)) = split_function(token) else {
            return false;
        };
        let parts = split_top_level_commas(args);
        let nums: Vec<Option<f64>> = parts
            .iter()
            .map(|p| parse_number_unit(p.trim()).map(|(v, _)| v))
            .collect();
        match name {
            "scale" | "scalex" | "scaley" | "scalez" | "scale3d" => {
                nums.iter().all(|n| *n == Some(1.0))
            }
            "rotate" | "rotatex" | "rotatey" | "rotatez" | "skew" | "skewx" | "skewy" => {
                nums.iter().all(|n| *n == Some(0.0))
            }
            "translate" | "translatex" | "translatey" | "translatez" | "translate3d" => {
                nums.iter().all(|n| *n == Some(0.0))
            }
            _ => false,
        }
    };
    let ta: Vec<String> = top_level_tokens(&na)
        .into_iter()
        .filter(|t| !is_identity_transform(t))
        .collect();
    let tb: Vec<String> = top_level_tokens(&nb)
        .into_iter()
        .filter(|t| !is_identity_transform(t))
        .collect();
    if ta.len() != tb.len() {
        return false;
    }
    ta.iter()
        .zip(tb.iter())
        .all(|(x, y)| tokens_equivalent(x, y))
}

// ---------------------------------------------------------------------------
// Main suite: manifest coverage + triple ratchet
// ---------------------------------------------------------------------------

#[test]
fn wpt_interpolation_all_vectors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let vectors_dir = root.join("tests").join("wpt_vectors");
    let manifest_path = vectors_dir.join("manifest.json");

    let manifest_text = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", manifest_path.display()));
    let manifest: Manifest = serde_json::from_str(&manifest_text)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", manifest_path.display()));
    assert_eq!(
        manifest.schema_version, 1,
        "wpt_vectors/manifest.json schema_version must be 1"
    );

    // Every `.json` file on disk in `wpt_vectors/` (except
    // `manifest.json` itself) must be registered in the manifest.
    let mut on_disk: Vec<String> = Vec::new();
    let entries = std::fs::read_dir(&vectors_dir)
        .unwrap_or_else(|e| panic!("failed to list {}: {e}", vectors_dir.display()));
    for entry in entries {
        let entry = entry.expect("wpt_vectors directory entry");
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name != "manifest.json" {
                    on_disk.push(name.to_string());
                }
            }
        }
    }
    on_disk.sort();
    let unregistered: Vec<&str> = on_disk
        .iter()
        .map(String::as_str)
        .filter(|name| !manifest.modules.iter().any(|m| m == name))
        .collect();
    assert!(
        unregistered.is_empty(),
        "wpt_vectors/*.json files missing from manifest.json modules: {unregistered:?}"
    );

    let mut cases: Vec<InterpCase> = Vec::new();
    for module_name in &manifest.modules {
        let module_path = vectors_dir.join(module_name);
        let text = std::fs::read_to_string(&module_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", module_path.display()));
        let module: ModuleFile = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", module_path.display()));
        assert_eq!(
            module.schema_version,
            1,
            "{} schema_version must be 1",
            module_path.display()
        );
        for file in module.files {
            cases.extend(file.cases);
        }
    }

    let manifest_xfail = load_default_xfail()
        .unwrap_or_else(|e| panic!("failed to load wpt_interpolation_xfail.json: {e}"));

    let report = run_cases(cases.into_iter(), &manifest_xfail);
    eprintln!(
        "wpt_interpolation: passed={} xfailed={} roadmap_skipped={}",
        report.passed, report.xfailed, report.roadmap_skipped
    );
    assert_clean(&report);
}

// ---------------------------------------------------------------------------
// Smoke tests + mandatory canaries
// ---------------------------------------------------------------------------

fn interp_case(
    id: &str,
    property: &str,
    from: &str,
    to: &str,
    underlying: Option<&str>,
    expectations: Vec<(f64, &str)>,
) -> InterpCase {
    InterpCase {
        id: id.to_string(),
        property: property.to_string(),
        tier: Some("implemented".to_string()),
        from_value: from.to_string(),
        to_value: to.to_string(),
        underlying: underlying.map(str::to_string),
        expectations: expectations
            .into_iter()
            .map(|(at, expect)| Expectation {
                at,
                expect: expect.to_string(),
            })
            .collect(),
    }
}

#[test]
fn json_module_file_round_trips_from_and_to() {
    // Extractor schema (phase-1.md Step 1.2.C) uses `"from"`/`"to"`;
    // both must land in `from_value`/`to_value`, then sample correctly.
    let json = r#"{
        "schema_version": 1,
        "wpt_commit": "",
        "module": "css-opacity",
        "files": [{
            "wpt_path": "css/css-opacity/animation/opacity-interpolation.html",
            "source_sha256": "00",
            "setup_css": null,
            "skipped_dynamic_calls": 0,
            "cases": [{
                "id": "css/css-opacity/animation/opacity-interpolation.html#0",
                "property": "opacity",
                "tier": "implemented",
                "from": "0",
                "to": "1",
                "underlying": null,
                "expectations": [{"at": 0.5, "expect": "0.5"}]
            }]
        }]
    }"#;
    let module: ModuleFile = serde_json::from_str(json).expect("module JSON must parse");
    let case = &module.files[0].cases[0];
    assert_eq!(case.from_value, "0");
    assert_eq!(case.to_value, "1");
    check_interpolation(case).expect("deserialized opacity 0 -> 1 must sample at midpoint");
}

#[test]
fn smoke_linear_opacity_interpolation() {
    let case = interp_case(
        "smoke-opacity",
        "opacity",
        "0",
        "1",
        None,
        vec![
            (0.0, "0"),
            (0.25, "0.25"),
            (0.5, "0.5"),
            (0.75, "0.75"),
            (1.0, "1"),
        ],
    );
    check_interpolation(&case).expect("linear opacity 0 -> 1 must sample exactly");
}

#[test]
fn smoke_linear_border_radius_interpolation() {
    let case = interp_case(
        "smoke-border-radius",
        "border-radius",
        "0px",
        "40px",
        None,
        vec![(0.5, "20px")],
    );
    check_interpolation(&case).expect("linear border-radius 0px -> 40px must hit 20px at 0.5");
}

#[test]
#[should_panic]
fn canary_interpolation_fails_on_wrong_midpoint() {
    // Real midpoint is 0.5; expecting 0.9 must fail.
    let case = interp_case(
        "canary-wrong-midpoint",
        "opacity",
        "0",
        "1",
        None,
        vec![(0.5, "0.9")],
    );
    check_interpolation(&case).expect("canary: wrong opacity midpoint must fail");
}

#[test]
#[should_panic]
fn canary_interpolation_fails_on_wrong_length_midpoint() {
    // Real midpoint is 50px; expecting 10px must fail.
    let case = interp_case(
        "canary-wrong-length-midpoint",
        "border-radius",
        "0px",
        "100px",
        None,
        vec![(0.5, "10px")],
    );
    check_interpolation(&case).expect("canary: wrong border-radius midpoint must fail");
}

fn canary_entry() -> XfailEntry {
    XfailEntry {
        category: "engine_bug".to_string(),
        reason: "canary".to_string(),
    }
}

#[test]
#[should_panic(expected = "XPASS")]
fn canary_interpolation_xfail_ratchet_panics_on_xpass() {
    // The case passes, but its id is (incorrectly) listed in entries:
    // the XPASS ratchet must panic until the entry is removed.
    let mut entries = BTreeMap::new();
    entries.insert("canary-interp".to_string(), canary_entry());
    let manifest = XfailManifest {
        schema_version: 1,
        unimplemented_properties: BTreeMap::new(),
        entries,
    };
    let case = interp_case(
        "canary-interp",
        "opacity",
        "0",
        "1",
        None,
        vec![(0.5, "0.5")],
    );
    let report = run_cases(std::iter::once(case), &manifest);
    assert_clean(&report);
}

#[test]
#[should_panic(expected = "STALE_XFAIL")]
fn canary_interpolation_xfail_ratchet_panics_on_stale_entry() {
    // The entry's id is never hit by any case: stale ratchet must panic.
    let mut entries = BTreeMap::new();
    entries.insert("canary-no-such-case".to_string(), canary_entry());
    let manifest = XfailManifest {
        schema_version: 1,
        unimplemented_properties: BTreeMap::new(),
        entries,
    };
    let report = run_cases(std::iter::empty(), &manifest);
    assert_clean(&report);
}

#[test]
#[should_panic(expected = "PROMOTE_ROADMAP_PROPERTY")]
fn canary_interpolation_roadmap_ratchet_panics_on_implemented_property() {
    // `opacity` IS in KNOWN_CSS_PROPERTIES, so listing it as a roadmap
    // (unimplemented) property must trigger PROMOTE_ROADMAP_PROPERTY.
    let mut unimplemented = BTreeMap::new();
    unimplemented.insert("opacity".to_string(), "canary roadmap entry".to_string());
    let manifest = XfailManifest {
        schema_version: 1,
        unimplemented_properties: unimplemented,
        entries: BTreeMap::new(),
    };
    let report = run_cases(std::iter::empty(), &manifest);
    assert_clean(&report);
}
