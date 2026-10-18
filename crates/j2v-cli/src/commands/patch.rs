use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use j2v_types::validate_project_value;
use json_patch::{patch, Patch};

pub fn run_patch_command(
    project_path: &Path,
    patch_file: Option<&PathBuf>,
    patch_inline: Option<&String>,
    output_path: Option<&PathBuf>,
    dry_run: bool,
    json: bool,
) {
    if !project_path.exists() {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "success": false,
                    "error": format!("Project file not found: {:?}", project_path)
                })
            );
        } else {
            eprintln!("\n\x1b[1;31m✕ Project file not found: {:?}\x1b[0m\n", project_path);
        }
        std::process::exit(1);
    }

    let project_raw = match fs::read_to_string(project_path) {
        Ok(s) => s,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({ "success": false, "error": format!("Failed to read project file: {}", e) }));
            } else {
                eprintln!("\n\x1b[1;31m✕ Failed to read project file: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    let mut project_val: serde_json::Value = match serde_json::from_str(&project_raw) {
        Ok(v) => v,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({ "success": false, "error": format!("Invalid project JSON: {}", e) }));
            } else {
                eprintln!("\n\x1b[1;31m✕ Invalid project JSON: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    // Obtain patch content
    let raw_patch = if let Some(p) = patch_inline {
        p.clone()
    } else if let Some(pfile) = patch_file {
        match fs::read_to_string(pfile) {
            Ok(s) => s,
            Err(e) => {
                if json {
                    println!("{}", serde_json::json!({ "success": false, "error": format!("Failed to read patch file {:?}: {}", pfile, e) }));
                } else {
                    eprintln!("\n\x1b[1;31m✕ Failed to read patch file {:?}: {}\x1b[0m\n", pfile, e);
                }
                std::process::exit(1);
            }
        }
    } else if !io::stdin().is_terminal() {
        let mut buffer = String::new();
        if io::stdin().read_to_string(&mut buffer).is_ok() && !buffer.trim().is_empty() {
            buffer
        } else {
            fail_no_patch(json);
            return;
        }
    } else {
        fail_no_patch(json);
        return;
    };

    let patch_ops: Patch = match serde_json::from_str(&raw_patch) {
        Ok(p) => p,
        Err(e) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "success": false,
                        "error": format!("Invalid RFC 6902 patch JSON: {}", e)
                    })
                );
            } else {
                eprintln!("\n\x1b[1;31m✕ Invalid RFC 6902 patch JSON: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    let op_count = patch_ops.len();

    // Apply patch
    if let Err(e) = patch(&mut project_val, &patch_ops) {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "success": false,
                    "error": format!("Failed to apply RFC 6902 patch: {}", e)
                })
            );
        } else {
            eprintln!("\n\x1b[1;31m✕ Failed to apply RFC 6902 patch: {}\x1b[0m\n", e);
        }
        std::process::exit(1);
    }

    // Post-patch validation
    let validation = validate_project_value(&project_val);

    let destination_file = output_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| project_path.to_path_buf());

    if dry_run {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "success": validation.success,
                    "dryRun": true,
                    "operationsApplied": op_count,
                    "errors": validation.errors,
                    "warnings": validation.warnings,
                    "project": project_val
                })
            );
        } else {
            println!("\n\x1b[1mJ2V Project Patch (Dry Run):\x1b[0m");
            if validation.success {
                println!(
                    "\x1b[1;32m✓ Patch applies cleanly! Resulting project is valid.\x1b[0m"
                );
                println!("\x1b[90m  Operations tested: {}\x1b[0m\n", op_count);
            } else {
                eprintln!(
                    "\x1b[1;33m! Patch applied, but resulting project has validation issues ({} issue{}):\x1b[0m",
                    validation.total_issues(),
                    if validation.total_issues() == 1 { "" } else { "s" }
                );
                for err in &validation.errors {
                    eprintln!("  \x1b[31m•\x1b[0m [\x1b[33m{}\x1b[0m] {}", err.path, err.message);
                }
                println!();
                std::process::exit(1);
            }
        }
        return;
    }

    // Save changes to disk
    let formatted_json = match serde_json::to_string_pretty(&project_val) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to serialize patched JSON: {}", e);
            std::process::exit(1);
        }
    };

    if let Err(e) = fs::write(&destination_file, formatted_json) {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "success": false,
                    "error": format!("Failed to write output file {:?}: {}", destination_file, e)
                })
            );
        } else {
            eprintln!(
                "\n\x1b[1;31m✕ Failed to write output file {:?}: {}\x1b[0m\n",
                destination_file, e
            );
        }
        std::process::exit(1);
    }

    if json {
        println!(
            "{}",
            serde_json::json!({
                "success": validation.success,
                "savedTo": destination_file,
                "operationsApplied": op_count,
                "errors": validation.errors,
                "warnings": validation.warnings,
                "project": project_val
            })
        );
        if !validation.success {
            std::process::exit(1);
        }
        return;
    }

    println!("\n\x1b[1mJ2V Project Patch:\x1b[0m");
    println!(
        "\x1b[1;32m✓ Successfully applied {} patch operation{}.\x1b[0m",
        op_count,
        if op_count == 1 { "" } else { "s" }
    );
    println!("\x1b[36m  Saved to: {:?}\x1b[0m", destination_file);

    if !validation.success {
        eprintln!(
            "\n\x1b[1;33m! Warning: The patched project has validation errors:\x1b[0m"
        );
        for err in &validation.errors {
            eprintln!("  \x1b[31m•\x1b[0m [\x1b[33m{}\x1b[0m] {}", err.path, err.message);
        }
        println!();
        std::process::exit(1);
    } else {
        println!("\x1b[32m  Validation: All checks passed.\x1b[0m\n");
    }
}

fn fail_no_patch(json: bool) {
    if json {
        println!(
            "{}",
            serde_json::json!({
                "success": false,
                "error": "No patch provided. Specify a patch file argument, pass -p <json>, or pipe via stdin."
            })
        );
    } else {
        eprintln!("\n\x1b[1;31m✕ No patch provided. Specify a patch file, pass -p \"<json>\", or pipe via stdin.\x1b[0m\n");
    }
    std::process::exit(1);
}
