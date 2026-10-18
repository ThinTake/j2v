use std::fs;
use std::path::Path;
use std::process::Command;

fn get_example_path(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(rel)
}

#[test]
fn test_cli_validate_valid_project() {
    let example = get_example_path("examples/3d-demo.json");
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", example.to_str().unwrap(), "--json"])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "Exit code should be 0 when no errors");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("Output should be valid JSON");
    assert_eq!(v["success"].as_bool(), Some(true));
    assert!(v.get("errors").is_none() || v["errors"].as_array().unwrap().is_empty());
}

#[test]
fn test_cli_patch_dry_run() {
    let example = get_example_path("examples/3d-demo.json");
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "patch",
            example.to_str().unwrap(),
            "-p",
            r#"[{"op":"replace","path":"/meta/title","value":"Test Title"}]"#,
            "--dry-run",
            "--json",
        ])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "Exit code should be 0 on valid patch");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("Output should be valid JSON");
    assert_eq!(v["success"].as_bool(), Some(true));
    assert_eq!(v["dryRun"].as_bool(), Some(true));
    assert_eq!(v["operationsApplied"].as_u64(), Some(1));
}

#[test]
fn test_cli_patch_invalid_path() {
    let example = get_example_path("examples/3d-demo.json");
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "patch",
            example.to_str().unwrap(),
            "-p",
            r#"[{"op":"replace","path":"/nonexistent/field","value":"test"}]"#,
            "--dry-run",
            "--json",
        ])
        .output()
        .expect("failed to execute j2v binary");

    assert!(!output.status.success(), "Exit code should be non-zero on failed patch");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("Output should be valid JSON");
    assert_eq!(v["success"].as_bool(), Some(false));
    assert!(v["error"].as_str().is_some());
}

#[test]
fn test_cli_patch_to_output_file() {
    let example = get_example_path("examples/3d-demo.json");
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let out_file = tmp_dir.path().join("patched.json");

    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "patch",
            example.to_str().unwrap(),
            "-p",
            r#"[{"op":"replace","path":"/meta/title","value":"Output Patched"}]"#,
            "-o",
            out_file.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success());
    assert!(out_file.exists());
    let content = fs::read_to_string(&out_file).expect("read patched file");
    let val: serde_json::Value = serde_json::from_str(&content).expect("parse patched json");
    assert_eq!(val["meta"]["title"].as_str(), Some("Output Patched"));
}
