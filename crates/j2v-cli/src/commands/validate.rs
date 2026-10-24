use std::fs;
use std::path::Path;
use j2v_types::validate_project_value;

pub fn run_validate_command(project_path: &Path, json: bool) {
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
    let (target_val, bundle_err) = match j2v_types::bundle_project_value(&val, base_dir) {
        Ok(b) => (b, None),
        Err(e) => (val.clone(), Some(e)),
    };

    // ---- template-aware checks (usage + expansion) ----
    let mut template_issues: Vec<j2v_types::ValidationError> = Vec::new();
    let mut expanded_val: Option<serde_json::Value> = None;
    let registry;
    let registry_ok;
    {
        let engine = j2v_template::create_engine();
        let explicit: std::collections::HashMap<String, j2v_types::TemplateSource> =
            match target_val.get("templates") {
                None => Default::default(),
                Some(t) => match serde_json::from_value::<
                    std::collections::HashMap<String, j2v_types::TemplateSource>,
                >(t.clone())
                {
                    Ok(m) => m,
                    Err(e) => {
                        template_issues.push(j2v_types::ValidationError {
                            path: "/templates".to_string(),
                            message: format!("Invalid 'templates' map: {}", e),
                            severity: j2v_types::ValidationSeverity::Error,
                            suggestion: Some(
                                "Use \"tag\": \"path/to/template.json\" or \"tag\": {\"src\": ..., \"script\": ...}."
                                    .to_string(),
                            ),
                            scene: None,
                            scene_index: None,
                            node_id: None,
                            node_tag: None,
                        });
                        Default::default()
                    }
                },
            };
        (registry, registry_ok) = match j2v_template::TemplateRegistry::load(&engine, &explicit, base_dir) {
            Ok(r) => (r, true),
            Err(e) => {
                template_issues.push(e.to_validation_error());
                (j2v_template::TemplateRegistry::default(), false)
            }
        };

        // Usage checks against the raw (bundled, unexpanded) tree.
        // Skipped when the registry itself failed to load (the load error
        // already explains the cause; anything else would be noise).
        if registry_ok {
            template_issues.extend(j2v_template::check_template_usage(&target_val, &registry));
        }

        // Always expand (even with zero templates): `={{ }}` / `onFrame`
        // hoisting must run so typed fields keep parsing. Custom tags with
        // an empty registry produce actionable template errors here.
        // Skipped when the registry failed to load (error already reported).
        if registry_ok {
            let mut to_expand = target_val.clone();
            match j2v_template::expander::expand_project_value(
                &mut to_expand,
                &registry,
                &engine,
                &Default::default(),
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
                    // Prop/slot usage errors are already reported with better
                    // paths by the usage check above — only surface expansion
                    // problems it cannot see (Rhai syntax, recursion, ...).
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
    }

    // Validate the expanded tree when available (custom tags are gone, so
    // core validation sees pure primitives); otherwise validate raw.
    let mut report = validate_project_value(expanded_val.as_ref().unwrap_or(&target_val));
    if expanded_val.is_none() && registry_ok && !registry.is_empty() {
        // Expansion failed: the raw tree still carries custom tags. Core
        // validation would misleadingly flag registered templates as unknown
        // tags, so drop exactly those warnings (genuinely unknown tags like
        // typos are still reported, with template suggestions).
        report.warnings.retain(|w| {
            if !w.message.starts_with("Unknown node tag") {
                return true;
            }
            match &w.node_tag {
                Some(t) => registry.get(t).is_none(),
                None => true,
            }
        });
    }
    if let Some(e) = bundle_err {
        report.errors.push(j2v_types::ValidationError {
            path: "/scenes".to_string(),
            message: format!("Modular scene reference error: {}", e),
            severity: j2v_types::ValidationSeverity::Error,
            suggestion: Some("Ensure all referenced scene files exist and contain valid JSON.".to_string()),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
        });
        report.success = false;
    }
    // Merge template issues (usage + expansion) into the report.
    for issue in template_issues {
        match issue.severity {
            j2v_types::ValidationSeverity::Error => {
                report.errors.push(issue);
                report.success = false;
            }
            j2v_types::ValidationSeverity::Warning => report.warnings.push(issue),
        }
    }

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
                println!("  \x1b[33m•\x1b[0m [\x1b[33m{}\x1b[0m] {}", w.path, w.message);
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
            println!("  \x1b[31m•\x1b[0m [\x1b[33m{}\x1b[0m] {}", err.path, err.message);
            print_issue_details(err);
        }

        for w in &report.warnings {
            println!("  \x1b[33m•\x1b[0m [\x1b[33m{}\x1b[0m] (warning) {}", w.path, w.message);
            print_issue_details(w);
        }

        println!();
        std::process::exit(1);
    }
}

fn print_issue_details(issue: &j2v_types::ValidationError) {
    let mut loc_parts = Vec::new();
    if let Some(s_idx) = issue.scene_index {
        if let Some(s_name) = &issue.scene {
            loc_parts.push(format!("scene[{}]: {}", s_idx, s_name));
        } else {
            loc_parts.push(format!("scene[{}]", s_idx));
        }
    }
    if let Some(tag) = &issue.node_tag {
        if let Some(id) = &issue.node_id {
            loc_parts.push(format!("<{}>#{}", tag, id));
        } else {
            loc_parts.push(format!("<{}>", tag));
        }
    }

    if !loc_parts.is_empty() {
        println!("    \x1b[90mLocation: {}\x1b[0m", loc_parts.join(" > "));
    }

    if let Some(suggestion) = &issue.suggestion {
        println!("    \x1b[1;36mFix: {}\x1b[0m", suggestion);
    }
}
