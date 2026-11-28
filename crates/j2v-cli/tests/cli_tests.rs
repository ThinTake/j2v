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

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "Exit code should be 0 when no errors: {}", String::from_utf8_lossy(&output.stderr));
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("Output should be valid JSON");
    assert_eq!(v["success"].as_bool(), Some(true));
    assert!(v.get("errors").is_none() || v["errors"].as_array().unwrap().is_empty());
}

#[test]
fn test_cli_validate_warns_on_unknown_animation_name() {
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let project = tmp_dir.path().join("unknown-animation.json");
    let json = serde_json::json!({
        "version": "1.0",
        "meta": {
            "title": "unknown animation",
            "width": 320,
            "height": 180,
            "fps": 30,
            "background": "#000000"
        },
        "scenes": [{
            "id": "s1",
            "duration": "2s",
            "nodes": [{
                "tag": "div",
                "id": "badge",
                "style": {
                    "width": 100,
                    "height": 60,
                    "animationName": "typo-spin",
                    "animationDuration": "1s"
                }
            }]
        }]
    });
    fs::write(&project, serde_json::to_string_pretty(&json).unwrap()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", project.to_str().unwrap(), "--json"])
        .output()
        .expect("failed to execute j2v binary");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(&stdout).expect("Output should be valid JSON");

    assert_eq!(value["success"].as_bool(), Some(true));
    let warnings = value["warnings"].as_array().expect("warnings array");
    assert!(
        warnings.iter().any(|warning| warning["message"]
            .as_str()
            .is_some_and(|message| message.contains("typo-spin"))),
        "expected unknown animation warning, got {warnings:?}"
    );
    assert_eq!(
        warnings[0]["path"].as_str(),
        Some("/scenes/0/nodes/0/style")
    );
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

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "Exit code should be 0 on valid patch: {}", String::from_utf8_lossy(&output.stderr));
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

#[test]
fn test_cli_inspect_json_skips_unset_properties() {
    let example = get_example_path("examples/rich-code-demo.json");
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["inspect", example.to_str().unwrap(), "--json"])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "Inspect should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("null"), "inspect --json should not contain nulls: {}", stdout);
    assert!(!stdout.contains("\"display\":"), "inspect --json should not contain unset display style");
    assert!(!stdout.contains("\"flexDirection\":"), "inspect --json should not contain unset flexDirection style");

    let val: serde_json::Value = serde_json::from_str(&stdout).expect("Output should be valid JSON");
    assert!(val.get("scenes").is_some());
    let scenes = val["scenes"].as_array().unwrap();
    assert!(!scenes.is_empty());
    let node0 = &scenes[0]["nodes"][0];
    assert!(node0.get("node").is_some());
    let inner_node = &node0["node"];
    assert_eq!(inner_node["tag"].as_str(), Some("h1"));
    assert!(inner_node.get("attrs").is_none(), "Empty attrs should be omitted");
    let style = inner_node.get("style").and_then(|s| s.as_object()).unwrap();
    assert!(style.contains_key("color"));
    assert!(!style.contains_key("padding"));
}

#[test]
fn test_cli_bundle_skips_unset_properties() {
    let example = get_example_path("examples/rich-code-demo.json");
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let out_file = tmp_dir.path().join("bundled.json");

    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["bundle", example.to_str().unwrap(), "-o", out_file.to_str().unwrap()])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "Bundle should succeed");
    assert!(out_file.exists(), "Bundled file should exist");
    let content = fs::read_to_string(&out_file).expect("read bundled file");
    assert!(!content.contains("null"), "Bundled output should not contain nulls: {}", content);
    assert!(!content.contains("\"display\":"), "Bundled output should not contain unset display style");
    assert!(!content.contains("\"variables\": {}"), "Bundled output should not contain phantom empty variables");

    let val: serde_json::Value = serde_json::from_str(&content).expect("parse bundled json");
    assert_eq!(val["meta"]["title"].as_str(), Some("Rich Code node demo - every feature & inline directives"));
    let scenes = val["scenes"].as_array().unwrap();
    assert_eq!(scenes.len(), 10);
}

#[test]
fn test_cli_split_and_bundle_roundtrip() {
    let example = get_example_path("examples/3d-demo.json");
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let split_file = tmp_dir.path().join("split_project.json");
    let scenes_dir = tmp_dir.path().join("scenes");

    let split_output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "split",
            example.to_str().unwrap(),
            "-d",
            scenes_dir.to_str().unwrap(),
            "-o",
            split_file.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute j2v split");

    assert!(split_output.status.success(), "Split should succeed");
    assert!(split_file.exists(), "Split root project should exist");

    let bundle_file = tmp_dir.path().join("rebundled.json");
    let bundle_output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "bundle",
            split_file.to_str().unwrap(),
            "-o",
            bundle_file.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute j2v bundle");

    assert!(bundle_output.status.success(), "Re-bundle should succeed");
    assert!(bundle_file.exists(), "Re-bundled project should exist");
}

#[test]
fn test_cli_split_relocates_scenes_with_output_in_different_dir() {
    let example = get_example_path("examples/3d-demo.json");
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let input_dir = tmp_dir.path().join("a");
    let output_dir = tmp_dir.path().join("b");
    std::fs::create_dir_all(&input_dir).unwrap();
    std::fs::create_dir_all(&output_dir).unwrap();

    let input_proj = input_dir.join("proj.json");
    std::fs::copy(&example, &input_proj).unwrap();
    let out_proj = output_dir.join("out.json");

    let split_output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "split",
            input_proj.to_str().unwrap(),
            "-d",
            "scenes",
            "-o",
            out_proj.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute j2v split");

    assert!(
        split_output.status.success(),
        "Split should succeed: {}",
        String::from_utf8_lossy(&split_output.stderr)
    );
    assert!(out_proj.exists(), "Output project should exist");
    assert!(
        output_dir.join("scenes").exists(),
        "Scenes directory should be created next to output project"
    );
    assert!(
        !input_dir.join("scenes").exists(),
        "Scenes directory should not be written next to input project when --output relocates"
    );

    let bundle_file = tmp_dir.path().join("rebundled_relocated.json");
    let bundle_output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "bundle",
            out_proj.to_str().unwrap(),
            "-o",
            bundle_file.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute j2v bundle");

    assert!(
        bundle_output.status.success(),
        "Re-bundle of relocated split project should succeed: {}",
        String::from_utf8_lossy(&bundle_output.stderr)
    );
}

#[test]
fn test_cli_sfx_list_json() {
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["sfx", "list", "--json"])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["count"].as_u64(), Some(15));
    let names: Vec<&str> = v["effects"].as_array().unwrap().iter().filter_map(|e| e["name"].as_str()).collect();
    for n in ["click", "typing", "whoosh", "chime", "success", "error", "thud", "shutter", "swoosh", "ding", "riser", "notification", "keypress"] {
        assert!(names.contains(&n), "{names:?}");
    }
}

#[test]
fn test_cli_sfx_preview_writes_wav() {
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("click.wav");
    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["sfx", "preview", "click", "-o", out.to_str().unwrap(), "--json"])
        .output()
        .expect("failed to execute j2v binary");

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert!(out.exists(), "preview WAV must exist");
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    assert_eq!(v["name"].as_str(), Some("click"));
}

