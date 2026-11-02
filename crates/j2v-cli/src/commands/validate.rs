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
    let bundle_err = match j2v_types::bundle_project_value(&val, base_dir) {
        Ok(_) => None,
        Err(e) => Some(e),
    };

    // ---- template-aware checks (usage + expansion) ----
    // `prepare_validation_tree_from_value` bundles, checks template usage,
    // and expands; core validation then runs on the expanded tree (custom
    // tags gone, pure primitives), with template diagnostics merged in.
    let tree = crate::project_load::prepare_validation_tree_from_value(&val, base_dir);
    let mut report = validate_project_value(&tree.target);
    report = crate::project_load::merge_validation_report(
        report,
        &tree,
        base_dir,
        &j2v_audio::AlignOverrides::from_env(),
    );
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
