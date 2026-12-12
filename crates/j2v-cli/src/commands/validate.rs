use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use j2v_types::{ValidationError, ValidationReport, ValidationSeverity};

pub fn run_validate_command(
    project_path: &Path,
    json: bool,
    align_mode: Option<&str>,
    scenes: Option<&[String]>,
    config_path: Option<&Path>,
) {
    if !project_path.exists() {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "success": false,
                    "error": format!("File not found: {:?}", project_path)
                })
            );
        } else {
            eprintln!("\n\x1b[1;31m✕ File not found: {:?}\x1b[0m\n", project_path);
        }
        std::process::exit(1);
    }

    let raw = match fs::read_to_string(project_path) {
        Ok(s) => s,
        Err(e) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "success": false,
                        "error": format!("Failed to read project file: {}", e)
                    })
                );
            } else {
                eprintln!("\n\x1b[1;31m✕ Failed to read project file: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "success": false,
                        "error": format!("Invalid JSON: {} (line {}, column {})", e, e.line(), e.column())
                    })
                );
            } else {
                eprintln!(
                    "\n\x1b[1;31m✕ Invalid JSON: {} (line {}, column {})\x1b[0m\n",
                    e,
                    e.line(),
                    e.column()
                );
            }
            std::process::exit(1);
        }
    };

    let base_dir = project_path.parent().unwrap_or_else(|| Path::new("."));
    let main_file = crate::project_load::main_file_label(project_path);

    let (report, _tree) = match crate::project_load::validate_project_value_with_options(
        &val,
        base_dir,
        main_file.as_deref(),
        align_mode,
        scenes,
        config_path,
    ) {
        Ok(r) => r,
        Err(e) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "success": false,
                        "error": e
                    })
                );
            } else {
                eprintln!("\n\x1b[1;31m✕ {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        if !report.success {
            std::process::exit(1);
        }
        return;
    }

    // Terminal Diagnostic Output
    println!("\n\x1b[1mJ2V Project Validation Diagnostic:\x1b[0m");
    println!("\x1b[90mFile: {:?}\x1b[0m\n", project_path);

    if report.success {
        println!("\x1b[1;32m✓ Valid! Project strictly conforms to J2V specification.\x1b[0m");
        println!("\x1b[36m  Scenes:     {}\x1b[0m", report.summary.scenes);
        println!(
            "\x1b[36m  Resolution: {} @ {}fps\x1b[0m",
            report.summary.resolution, report.summary.fps
        );
        if report.summary.audio_tracks > 0 {
            println!(
                "\x1b[36m  Audio:      {} track{}\x1b[0m",
                report.summary.audio_tracks,
                if report.summary.audio_tracks == 1 { "" } else { "s" }
            );
        }

        if !report.warnings.is_empty() {
            println!(
                "\n\x1b[1;33m⚠ {} warning{}:\x1b[0m",
                report.warnings.len(),
                if report.warnings.len() == 1 { "" } else { "s" }
            );
            for w in &report.warnings {
                println!("  \x1b[33m•\x1b[0m [\x1b[33m{}\x1b[0m]{} {}", w.path, issue_node_suffix(w), w.message);
                print_issue_details(w);
            }
        }
        println!();
    } else {
        println!(
            "\x1b[1;31m✕ Validation Failed ({} issue{}):\x1b[0m",
            report.total_issues(),
            if report.total_issues() == 1 { "" } else { "s" }
        );

        for err in &report.errors {
            println!("  \x1b[31m•\x1b[0m [\x1b[33m{}\x1b[0m]{} {}", err.path, issue_node_suffix(err), err.message);
            print_issue_details(err);
        }

        for w in &report.warnings {
            println!("  \x1b[33m•\x1b[0m [\x1b[33m{}\x1b[0m]{} (warning) {}", w.path, issue_node_suffix(w), w.message);
            print_issue_details(w);
        }

        println!();
        std::process::exit(1);
    }
}

fn issue_node_suffix(issue: &j2v_types::ValidationError) -> String {
    match &issue.node_id {
        Some(id) if !id.trim().is_empty() => format!(" (#{})", id.trim()),
        _ => String::new(),
    }
}

fn print_issue_details(issue: &j2v_types::ValidationError) {
    let mut loc_parts = Vec::new();
    if let Some(file) = &issue.file {
        if !file.trim().is_empty() {
            loc_parts.push(format!("file: {}", file.trim()));
        }
    }
    if let Some(s_idx) = issue.scene_index {
        if let Some(s_name) = &issue.scene {
            loc_parts.push(format!("scene[{}]: {}", s_idx, s_name));
        } else {
            loc_parts.push(format!("scene[{}]", s_idx));
        }
    }
    if let Some(tag) = &issue.node_tag {
        if let Some(id) = &issue.node_id {
            loc_parts.push(format!("{}#{}", tag, id));
        } else {
            loc_parts.push(format!("'{}'", tag));
        }
    } else if let Some(id) = &issue.node_id {
        loc_parts.push(format!("#{}", id));
    }

    if !loc_parts.is_empty() {
        println!("    \x1b[90mLocation: {}\x1b[0m", loc_parts.join(" > "));
    }

    if let Some(suggestion) = &issue.suggestion {
        println!("    \x1b[1;36mFix: {}\x1b[0m", suggestion);
    }
}

/// Adds warnings for `animation`/`animationName` values that do not match a
/// declared `@keyframes` rule, a top-level `keyframes{}` entry, or a built-in
/// utility animation. This is intentionally a warning: the renderer skips an
/// unknown animation rather than failing the whole project.
pub(crate) fn append_animation_name_warnings(report: &mut ValidationReport, raw: &serde_json::Value) {
    let fps = report.summary.fps as f32;
    let mut known: BTreeSet<String> = BTreeSet::new();

    for name in j2v_css::get_builtin_animation_sheet().keyframes.keys() {
        known.insert(name.clone());
    }
    if let Some(map) = raw.get("keyframes").and_then(|v| v.as_object()) {
        known.extend(map.keys().cloned());
        validate_raw_keyframes(report, map);
    }

    let styles: Vec<String> = raw
        .get("styles")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let compile_ctx = j2v_css::CompileContext::from_meta_value(raw.get("meta"));
    let sheet = j2v_css::compile_stylesheets_with_context(&styles, &compile_ctx);
    known.extend(sheet.keyframes.keys().cloned());

    // Stylesheet rules may define animations on classes. Check them even if a
    // particular selector is not currently used; a typo here is still a bug.
    for rule in &sheet.rules {
        let selector = rule
            .selectors
            .first()
            .map(|s| s.raw.as_str())
            .unwrap_or("stylesheet rule");
        let specs = j2v_animation::parse_animation_specs(&rule.style, fps);
        for spec in specs {
            if !is_ignorable_animation_name(&spec.name) && !known.contains(&spec.name) {
                report.warnings.push(animation_name_warning(
                    "/styles",
                    &spec.name,
                    Some(selector),
                    None,
                    None,
                    None,
                    None,
                    &known,
                ));
            }
        }
        validate_animation_values(
            &rule.style,
            "/styles",
            Some(selector),
            None,
            None,
            None,
            None,
            report,
        );
    }

    // Per-stop easing is declared inside @keyframes and is not part of the
    // rule style, so validate it separately.
    for (name, rule) in &sheet.keyframes {
        let selector = format!("@keyframes {name}");
        for stop in &rule.stops {
            let st = &stop.style;
            let layout_props: [(&str, bool); 9] = [
                ("width", st.width.is_some()),
                ("height", st.height.is_some()),
                ("padding", st.padding.is_some()),
                ("margin", st.margin.is_some()),
                ("gap", st.gap.is_some()),
                ("top", st.top.is_some()),
                ("left", st.left.is_some()),
                ("right", st.right.is_some()),
                ("bottom", st.bottom.is_some()),
            ];
            for (prop, set) in layout_props {
                // `width: calc(...)`/`var(...)` lands in raw_css_decls, not typed fields.
                let set = set
                    || st.raw_css_decls.keys().any(|k| {
                        k.trim()
                            .to_ascii_lowercase()
                            .replace(['-', '_'], "")
                            .eq_ignore_ascii_case(prop)
                    });
                if set {
                    report.warnings.push(ValidationError {
                        path: "/styles".to_string(),
                        message: format!(
                            "CSS @keyframes stop in '@keyframes {name}' sets layout property '{prop}', which is not animated by CSS keyframes in J2V; use transform: scale()/translate() or node-level PropertyAnimation ('animations') instead."
                        ),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some(
                            "Animate transform/opacity in @keyframes, or use node-level PropertyAnimation ('animations') for layout properties."
                                .to_string(),
                        ),
                        scene: None,
                        scene_index: None,
                        node_id: None,
                        node_tag: None,
                        file: None,
                    });
                }
            }
            if let Some(easing) = stop.easing.as_deref() {
                if !j2v_types::EasingSpec::parse(easing)
                    .map(|spec| spec.is_known())
                    .unwrap_or(false)
                {
                    report.warnings.push(animation_value_warning(
                        "/styles",
                        format!("{selector}: invalid keyframe easing '{easing}'"),
                        Some(&selector),
                        None,
                        None,
                        None,
                        None,
                    ));
                }
            }
        }
    }

    if let Some(scenes) = raw.get("scenes").and_then(|v| v.as_array()) {
        for (scene_idx, scene) in scenes.iter().enumerate() {
            let scene_id = scene.get("id").and_then(|v| v.as_str());
            if let Some(nodes) = scene.get("nodes") {
                collect_animation_name_warnings(
                    nodes,
                    &format!("/scenes/{scene_idx}/nodes"),
                    scene_id,
                    Some(scene_idx),
                    fps,
                    &known,
                    report,
                );
            }
        }
    }
    if let Some(overlays) = raw.get("overlays") {
        collect_animation_name_warnings(
            overlays,
            "/overlays",
            None,
            None,
            fps,
            &known,
            report,
        );
    }
}

fn collect_animation_name_warnings(
    nodes: &serde_json::Value,
    base_path: &str,
    scene: Option<&str>,
    scene_index: Option<usize>,
    fps: f32,
    known: &BTreeSet<String>,
    report: &mut ValidationReport,
) {
    let Some(items) = nodes.as_array() else {
        return;
    };
    for (index, node) in items.iter().enumerate() {
        let node_path = format!("{base_path}/{index}");
        let style = match node.get("style") {
            Some(serde_json::Value::Object(_)) => {
                serde_json::from_value::<j2v_types::style::Style>(
                    node.get("style").cloned().unwrap_or_default(),
                )
                .ok()
            }
            Some(serde_json::Value::String(source)) => {
                let (style, _) = j2v_css::style_from_declaration_str(source);
                Some(style)
            }
            _ => None,
        };

        if let Some(style) = style {
            let tag = node.get("tag").and_then(|v| v.as_str());
            let node_id = node.get("id").and_then(|v| v.as_str());
            let style_path = format!("{node_path}/style");
            for spec in j2v_animation::parse_animation_specs(&style, fps) {
                if !is_ignorable_animation_name(&spec.name) && !known.contains(&spec.name) {
                    report.warnings.push(animation_name_warning(
                        &style_path,
                        &spec.name,
                        None,
                        scene,
                        scene_index,
                        node_id,
                        tag,
                        known,
                    ));
                }
            }
            validate_animation_values(
                &style,
                &style_path,
                None,
                scene,
                scene_index,
                node_id,
                tag,
                report,
            );
        }

        if let Some(children) = node.get("children") {
            collect_animation_name_warnings(
                children,
                &format!("{node_path}/children"),
                scene,
                scene_index,
                fps,
                known,
                report,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_animation_values(
    style: &j2v_types::style::Style,
    path: &str,
    selector: Option<&str>,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    report: &mut ValidationReport,
) {
    let mut issues: Vec<String> = Vec::new();

    for (field, value) in [
        ("animationDuration", style.animation_duration.as_deref()),
        ("animationDelay", style.animation_delay.as_deref()),
    ] {
        if let Some(value) = value {
            for item in split_css_list(value) {
                if !is_valid_time_value(&item) {
                    issues.push(format!("{field} has invalid time value '{item}'"));
                }
            }
        }
    }

    if let Some(value) = style.animation_iteration_count.as_deref() {
        for item in split_css_list(value) {
            if item.eq_ignore_ascii_case("infinite") {
                continue;
            }
            match item.parse::<f32>() {
                Ok(count) if count >= 0.0 => {}
                _ => issues.push(format!(
                    "animationIterationCount has invalid value '{item}'"
                )),
            }
        }
    }

    if let Some(value) = style.animation_timing_function.as_deref() {
        for item in split_css_list(value) {
            if !j2v_types::EasingSpec::parse(&item)
                .map(|spec| spec.is_known())
                .unwrap_or(false)
            {
                issues.push(format!(
                    "animationTimingFunction has invalid easing '{item}'"
                ));
            }
        }
    }

    if let Some(value) = style.animation_direction.as_deref() {
        for item in split_css_list(value) {
            if !matches!(
                item.to_ascii_lowercase().as_str(),
                "normal" | "reverse" | "alternate" | "alternate-reverse"
            ) {
                issues.push(format!("animationDirection has invalid value '{item}'"));
            }
        }
    }

    if let Some(value) = style.animation_fill_mode.as_deref() {
        for item in split_css_list(value) {
            if !matches!(
                item.to_ascii_lowercase().as_str(),
                "none" | "forwards" | "backwards" | "both"
            ) {
                issues.push(format!("animationFillMode has invalid value '{item}'"));
            }
        }
    }

    if let Some(value) = style.animation_play_state.as_deref() {
        for item in split_css_list(value) {
            if !matches!(
                item.to_ascii_lowercase().as_str(),
                "running" | "paused"
            ) {
                issues.push(format!("animationPlayState has invalid value '{item}'"));
            }
        }
    }

    for message in issues {
        report.warnings.push(animation_value_warning(
            path,
            message,
            selector,
            scene,
            scene_index,
            node_id,
            node_tag,
        ));
    }
}

fn split_css_list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut single = false;
    let mut double = false;
    for ch in value.chars() {
        if ch == '\'' && !double {
            single = !single;
            current.push(ch);
        } else if ch == '"' && !single {
            double = !double;
            current.push(ch);
        } else if !single && !double {
            if ch == '(' {
                depth += 1;
                current.push(ch);
            } else if ch == ')' && depth > 0 {
                depth -= 1;
                current.push(ch);
            } else if ch == ',' && depth == 0 {
                let item = current.trim();
                if !item.is_empty() {
                    items.push(item.to_string());
                }
                current.clear();
            } else {
                current.push(ch);
            }
        } else {
            current.push(ch);
        }
    }
    let item = current.trim();
    if !item.is_empty() {
        items.push(item.to_string());
    }
    items
}

fn is_valid_time_value(value: &str) -> bool {
    let value = value.trim();
    if let Some(rest) = value.strip_suffix("ms") {
        rest.trim().parse::<f32>().is_ok()
    } else if let Some(rest) = value.strip_suffix('s') {
        rest.trim().parse::<f32>().is_ok()
    } else if let Some(rest) = value.strip_suffix('f') {
        rest.trim().parse::<f32>().is_ok()
    } else {
        value.parse::<f32>().is_ok()
    }
}

#[allow(clippy::too_many_arguments)]
fn animation_value_warning(
    path: &str,
    message: String,
    selector: Option<&str>,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
) -> ValidationError {
    let where_ = selector
        .map(|s| format!(" in '{s}'"))
        .unwrap_or_default();
    ValidationError {
        path: path.to_string(),
        message: format!("{message}{where_}"),
        severity: ValidationSeverity::Warning,
        suggestion: Some(
            "Use a valid CSS animation value (time with s/ms/f, an accepted easing, a supported keyword, or a non-negative iteration count)."
                .to_string(),
        ),
        scene: scene.map(str::to_string),
        scene_index,
        node_id: node_id.map(str::to_string),
        node_tag: node_tag.map(str::to_string),
        file: None,
    }
}

fn validate_raw_keyframes(
    report: &mut ValidationReport,
    map: &serde_json::Map<String, serde_json::Value>,
) {
    for (key, rule) in map {
        let path = format!("/keyframes/{key}");
        if let Some(name) = rule.get("name").and_then(|v| v.as_str()) {
            if name != key {
                report.warnings.push(animation_value_warning(
                    &path,
                    format!("keyframes entry '{key}' declares mismatched name '{name}'"),
                    None,
                    None,
                    None,
                    None,
                    None,
                ));
            }
        }
        let Some(stops) = rule.get("stops").and_then(|v| v.as_array()) else {
            report.warnings.push(animation_value_warning(
                &path,
                "keyframes entry has no 'stops' array".to_string(),
                None,
                None,
                None,
                None,
                None,
            ));
            continue;
        };
        if stops.is_empty() {
            report.warnings.push(animation_value_warning(
                &path,
                "keyframes entry has an empty 'stops' array".to_string(),
                None,
                None,
                None,
                None,
                None,
            ));
        }
        for (index, stop) in stops.iter().enumerate() {
            let offset = stop.get("offset").and_then(|v| v.as_f64());
            if let Some(offset) = offset {
                if !(0.0..=1.0).contains(&offset) {
                    report.warnings.push(animation_value_warning(
                        &format!("{path}/stops/{index}"),
                        format!("keyframe offset {offset} is outside 0.0..=1.0"),
                        None,
                        None,
                        None,
                        None,
                        None,
                    ));
                }
            }
            if let Some(easing) = stop.get("easing").and_then(|v| v.as_str()) {
                if !j2v_types::EasingSpec::parse(easing)
                    .map(|spec| spec.is_known())
                    .unwrap_or(false)
                {
                    report.warnings.push(animation_value_warning(
                        &format!("{path}/stops/{index}"),
                        format!("invalid keyframe easing '{easing}'"),
                        None,
                        None,
                        None,
                        None,
                        None,
                    ));
                }
            }
        }
    }
}

fn is_ignorable_animation_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.contains("${")
        || matches!(
            lower.as_str(),
            "none" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
        )
}

#[allow(clippy::too_many_arguments)]
fn animation_name_warning(
    path: &str,
    name: &str,
    selector: Option<&str>,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    known: &BTreeSet<String>,
) -> ValidationError {
    let where_ = selector
        .map(|s| format!(" in selector '{s}'"))
        .unwrap_or_default();
    let candidates: Vec<&str> = known.iter().map(String::as_str).collect();
    let suggestion = match j2v_types::validator::fuzzy::find_best_match(name, &candidates, 3) {
        Some(best) => format!(
            "Did you mean '{best}'? Define a matching @keyframes rule, add it to keyframes{{}}, or use a built-in .animate-* class."
        ),
        None => "Define a matching @keyframes rule, add it to the top-level keyframes{} map, or use a built-in .animate-* class."
            .to_string(),
    };
    ValidationError {
        path: path.to_string(),
        message: format!(
            "animation name '{name}'{where_} does not match any @keyframes rule or built-in animation"
        ),
        severity: ValidationSeverity::Warning,
        suggestion: Some(suggestion),
        scene: scene.map(str::to_string),
        scene_index,
        node_id: node_id.map(str::to_string),
        node_tag: node_tag.map(str::to_string),
        file: None,
    }
}
