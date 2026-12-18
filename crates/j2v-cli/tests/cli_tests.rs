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
fn test_cli_validate_align_mode_and_scenes_filter() {
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let scenes_dir = tmp_dir.path().join("scenes");
    fs::create_dir_all(&scenes_dir).unwrap();
    fs::write(
        scenes_dir.join("01-bad.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "id": "s-bad",
            "duration": "1s",
            "nodes": [{ "id": "b1", "tag": "unknown-bogus-tag" }]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        scenes_dir.join("02-word.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "id": "s-word",
            "nodes": [
                { "id": "vo", "tag": "narrator", "attrs": { "text": "Hello world test" } },
                { "id": "card", "tag": "text", "start": "vo@word:world", "attrs": { "text": "Hi" } }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let proj_path = tmp_dir.path().join("project.json");
    fs::write(
        &proj_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": "1.0",
            "meta": { "title": "subset", "width": 640, "height": 360, "fps": 30 },
            "scenes": [
                { "$ref": "scenes/01-bad.json" },
                { "$ref": "scenes/02-word.json" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // Validate only scene index 1 with align_mode=estimate -> no aligner required, skips scene 0 warnings
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "validate",
            proj_path.to_str().unwrap(),
            "--align-mode",
            "estimate",
            "--scenes",
            "1",
            "--json",
        ])
        .output()
        .expect("run j2v validate");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["summary"]["scenes"], 1);
    let warn_strs: Vec<_> = val["warnings"]
        .as_array()
        .map(|a| a.iter().filter_map(|w| w["message"].as_str()).collect())
        .unwrap_or_default();
    assert!(!warn_strs.iter().any(|m| m.contains("unknown-bogus-tag")));

    // Permutation filter (--scenes 1,0): error on original scene 0 must still map to /scenes/0/ and sceneIndex 0
    let perm_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "validate",
            proj_path.to_str().unwrap(),
            "--align-mode",
            "estimate",
            "--scenes",
            "1,0",
            "--json",
        ])
        .output()
        .expect("run j2v validate with permutation");
    assert!(perm_out.status.success(), "stderr: {}", String::from_utf8_lossy(&perm_out.stderr));
    let perm_val: serde_json::Value = serde_json::from_slice(&perm_out.stdout).unwrap();
    let bogus_warn = perm_val["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["message"].as_str().unwrap_or("").contains("unknown-bogus-tag"))
        .expect("expected warning from original scene 0");
    assert_eq!(bogus_warn["sceneIndex"], 0, "double remap would corrupt 0 -> 1");
    assert_eq!(bogus_warn["path"], "/scenes/0/nodes/0/tag");
}

#[test]
fn test_cli_strip_batched_paginated() {
    let tmp_dir = tempfile::tempdir().expect("create temp dir");
    let proj_path = tmp_dir.path().join("multi.json");
    fs::write(
        &proj_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": "1.0",
            "meta": { "title": "batched-cli", "width": 320, "height": 180, "fps": 30 },
            "scenes": [
                { "id": "s1", "duration": "1s", "background": "#112233", "nodes": [] },
                { "id": "s2", "duration": "1s", "background": "#223344", "nodes": [] },
                { "id": "s3", "duration": "1s", "background": "#334455", "nodes": [] }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let out_base = tmp_dir.path().join("qa.png");

    let output = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "strip",
            proj_path.to_str().unwrap(),
            "--scenes",
            "0..2",
            "--frames-per-scene",
            "2",
            "--scenes-per-sheet",
            "2",
            "--thumb-width",
            "180",
            "-o",
            out_base.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("failed to execute batched j2v strip");

    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse strip json");
    assert_eq!(v["batched"], true);
    assert_eq!(v["sheetCount"], 2);
    assert_eq!(v["sceneCount"], 3);
    assert_eq!(v["totalFrames"], 6);
    assert!(tmp_dir.path().join("qa-01.png").exists());
    assert!(tmp_dir.path().join("qa-02.png").exists());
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
    assert_eq!(v["count"].as_u64(), Some(19));
    let names: Vec<&str> = v["effects"].as_array().unwrap().iter().filter_map(|e| e["name"].as_str()).collect();
    for n in ["click", "typing", "whoosh", "chime", "success", "error", "thud", "shutter", "swoosh", "ding", "riser", "notification", "keypress", "soft_pop", "soft_click", "pen_scratch", "subtle_whoosh"] {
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

#[test]
fn test_cli_voices_audio_tags_and_validate_warnings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let proj_path = dir.path().join("tags-validate.json");
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "audio-tags-cli", "width": 640, "height": 360, "fps": 30 },
        "tts": {
            "services": {
                "eleven": {
                    "kind": "elevenlabs",
                    "models": [{
                        "name": "eleven_v3",
                        "defaultVoice": "rachel",
                        "languages": ["en"],
                        "voices": [{ "id": "rachel", "name": "Rachel", "gender": "female", "languages": ["en"] }],
                        "audioTags": ["laugh", "sigh", "whisper"]
                    }]
                }
            }
        },
        "scenes": [{
            "id": "s1",
            "duration": "4s",
            "nodes": [
                {
                    "id": "vo_plain",
                    "tag": "narrator",
                    "attrs": {
                        "text": "[laugh] Hello world",
                        "model": "supertonic-local:supertonic-3",
                        "voice": "M1"
                    }
                },
                {
                    "id": "vo_typo",
                    "tag": "narrator",
                    "start": "vo_plain@end",
                    "attrs": {
                        "text": "[luagh] Hello again",
                        "model": "eleven:eleven_v3",
                        "voice": "rachel"
                    }
                }
            ]
        }]
    });
    fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    // 1. j2v voices --audio-tags --project <file> --json
    let voices_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "voices",
            "--audio-tags",
            "--project",
            proj_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("failed to execute j2v voices --audio-tags");
    assert!(
        voices_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&voices_out.stderr)
    );
    let voices_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&voices_out.stdout)).expect("valid JSON");
    let models = voices_json["models"].as_array().expect("models array");
    assert!(models.iter().any(|m| {
        m["service"] == "eleven"
            && m["model"] == "eleven_v3"
            && m["supportsAudioTags"] == true
            && m["audioTagCount"] == 3
    }));
    assert!(models.iter().any(|m| {
        m["service"] == "supertonic-local" && m["supportsAudioTags"] == false
    }));

    // 2. j2v validate warns on unsupported model tag and fuzzy-suggests typo on supporting model
    let val_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", proj_path.to_str().unwrap(), "--json"])
        .output()
        .expect("failed to execute j2v validate");
    assert!(
        val_out.status.success(),
        "warnings should not fail validation: {}",
        String::from_utf8_lossy(&val_out.stderr)
    );
    let val_json: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&val_out.stdout)).expect("valid JSON");
    let warnings = val_json["warnings"].as_array().expect("warnings array");
    assert!(
        warnings.iter().any(|w| {
            w["message"]
                .as_str()
                .is_some_and(|m| m.contains("does not declare audioTags support"))
        }),
        "expected unsupported audioTags warning, got {warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| {
            w["message"]
                .as_str()
                .is_some_and(|m| m.contains("[luagh]"))
                && w["suggestion"]
                    .as_str()
                    .is_some_and(|s| s.contains("[laugh]"))
        }),
        "expected fuzzy tag typo suggestion, got {warnings:?}"
    );
}

#[test]
fn test_cli_validate_relative_ref_and_custom_tts_voice() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scenes_dir = dir.path().join("scenes");
    fs::create_dir_all(&scenes_dir).unwrap();

    let scene1 = serde_json::json!({
        "id": "01-braces",
        "nodes": [
            {
                "id": "vo1",
                "tag": "narrator",
                "attrs": {
                    "text": "Hello from Sabrina.",
                    "model": "heygen:v1",
                    "voice": "sabrina"
                }
            }
        ]
    });
    fs::write(
        scenes_dir.join("01-braces.json"),
        serde_json::to_string_pretty(&scene1).unwrap(),
    )
    .unwrap();

    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "rel-ref", "width": 640, "height": 360, "fps": 30 },
        "tts": {
            "defaultModel": "heygen:v1",
            "defaultVoice": "sabrina",
            "services": {
                "heygen": {
                    "kind": "openaiCompatible",
                    "models": [{
                        "name": "v1",
                        "defaultVoice": "nadine",
                        "languages": ["en"],
                        "voices": [
                            { "id": "nadine", "name": "Nadine", "languages": ["en"] },
                            { "id": "sabrina", "name": "Sabrina", "languages": ["en"] }
                        ]
                    }]
                }
            }
        },
        "scenes": [
            { "$ref": "scenes/01-braces.json" }
        ]
    });
    fs::write(
        dir.path().join("project.json"),
        serde_json::to_string_pretty(&proj).unwrap(),
    )
    .unwrap();

    // Run `j2v validate project.json` with CWD = project dir (relative bare path).
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .current_dir(dir.path())
        .args(&["validate", "project.json", "--json"])
        .output()
        .expect("execute j2v validate");
    assert!(
        out.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid json");
    let warnings = report["warnings"].as_array().expect("warnings array");
    assert!(
        !warnings.iter().any(|w| {
            w["message"]
                .as_str()
                .is_some_and(|m| m.contains("is not listed in the"))
        }),
        "valid HeyGen voice 'sabrina' should not warn: {warnings:?}"
    );
}

#[test]
fn test_cli_validate_narrator_overlap_uses_measured_wav_duration() {
    let dir = tempfile::tempdir().expect("temp dir");
    let audio_dir = dir.path().join("audio");
    fs::create_dir_all(&audio_dir).unwrap();

    let write_silent_wav = |path: &std::path::Path, secs: f64| {
        let sr = 48_000u32;
        let samples = (secs * sr as f64) as u32;
        let data_bytes = samples * 2;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&(sr * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        buf.resize(44 + data_bytes as usize, 0);
        fs::write(path, buf).unwrap();
    };

    // Real WAVs are 0.5s, while text has 10 words (~4.6s estimated!).
    // Placed at 0.0s and 0.8s (0.3s gap) -> no overlap in reality!
    write_silent_wav(&audio_dir.join("n1.wav"), 0.5);
    write_silent_wav(&audio_dir.join("n2.wav"), 0.5);

    let proj_path = dir.path().join("project.json");
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "overlap-real", "width": 640, "height": 360, "fps": 30 },
        "scenes": [{
            "id": "s1",
            "duration": "3s",
            "nodes": [
                {
                    "id": "vo1",
                    "tag": "narrator",
                    "start": "0s",
                    "attrs": {
                        "src": "audio/n1.wav",
                        "text": "one two three four five six seven eight nine ten"
                    }
                },
                {
                    "id": "vo2",
                    "tag": "narrator",
                    "start": "0.8s",
                    "attrs": {
                        "src": "audio/n2.wav",
                        "text": "one two three four five six seven eight nine ten"
                    }
                }
            ]
        }]
    });
    fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    // Invoke from outside the project dir so base_dir resolution of `src` is also tested.
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", proj_path.to_str().unwrap(), "--json"])
        .output()
        .expect("execute j2v validate");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let report: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid json");
    let warnings = report["warnings"].as_array().expect("warnings array");
    assert!(
        !warnings.iter().any(|w| {
            w["message"]
                .as_str()
                .is_some_and(|m| m.contains("Overlapping narrator nodes"))
        }),
        "sequential narrators with 0.3s real gap must not falsely warn: {warnings:?}"
    );
}

#[test]
fn test_cli_bad_shader_fails_validate_and_frame() {
    let dir = tempfile::tempdir().expect("temp dir");
    let proj_path = dir.path().join("bad-shader.json");
    let out_png = dir.path().join("frame.png");
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bad-shader", "width": 320, "height": 180, "fps": 30 },
        "scenes": [{
            "id": "s1",
            "duration": "2s",
            "nodes": [{
                "id": "bg-shader",
                "tag": "shader",
                "attrs": {
                    "glsl": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }"
                }
            }]
        }]
    });
    fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let val_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", proj_path.to_str().unwrap(), "--json"])
        .output()
        .expect("execute j2v validate");
    assert!(!val_out.status.success(), "bad shader must fail validate");

    let frame_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "frame",
            proj_path.to_str().unwrap(),
            "-t",
            "0.5s",
            "--no-validate",
            "-o",
            out_png.to_str().unwrap(),
        ])
        .output()
        .expect("execute j2v frame");
    assert!(!frame_out.status.success(), "bad shader must fail frame render even with --no-validate");
    assert!(!out_png.exists(), "failed shader render must not leave output frame");
}

#[test]
fn test_cli_bad_shader_json_schema_normalized_across_frame_and_strip() {
    let dir = tempfile::tempdir().expect("temp dir");

    // 1. Pre-render shader validation schema via `j2v render --json`.
    let static_proj_path = dir.path().join("bad-static-shader.json");
    let out_mp4 = dir.path().join("out.mp4");
    let static_proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bad-shader-json", "width": 160, "height": 120, "fps": 10 },
        "scenes": [{
            "id": "s1",
            "duration": "1s",
            "nodes": [{
                "id": "bg-shader",
                "tag": "shader",
                "attrs": {
                    "glsl": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }"
                }
            }]
        }]
    });
    fs::write(
        &static_proj_path,
        serde_json::to_string_pretty(&static_proj).unwrap(),
    )
    .unwrap();

    let render_pre = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "render",
            static_proj_path.to_str().unwrap(),
            "-o",
            out_mp4.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("execute j2v render");
    assert!(!render_pre.status.success(), "bad static shader must fail render");
    let pre_val: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&render_pre.stdout).trim())
            .expect("render stdout must be valid JSON");
    assert_eq!(pre_val["success"], false);
    assert!(pre_val["error"].as_str().is_some());
    let pre_errs = pre_val["shaderErrors"].as_array().expect("shaderErrors array");
    assert!(!pre_errs.is_empty());
    assert_eq!(pre_errs[0]["path"], "/scenes/0/nodes/0/attrs/glsl");
    assert_eq!(pre_errs[0]["nodeId"], "bg-shader");
    assert_eq!(pre_errs[0]["scene"], "s1");
    assert!(pre_errs[0]["message"].as_str().is_some());

    // 2. Runtime shader error schema normalized across `render`, `frame`, and `strip`.
    // Using a frame-baked `={{ ... }}` GLSL expression bypasses static pre-validation and
    // triggers runtime SkSL compilation failure inside the render workers.
    let runtime_proj_path = dir.path().join("bad-runtime-shader.json");
    let out_png = dir.path().join("frame.png");
    let out_strip = dir.path().join("strip.png");
    let out_rt_mp4 = dir.path().join("rt.mp4");
    let runtime_proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bad-runtime-shader", "width": 160, "height": 120, "fps": 10 },
        "scenes": [{
            "id": "s1",
            "duration": "0.5s",
            "nodes": [{
                "id": "bg-shader",
                "tag": "shader",
                "content": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { fragColor = vec4(1.0); }",
                "attrs": {
                    "glsl": "={{ \"void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }\" }}"
                }
            }]
        }]
    });
    fs::write(
        &runtime_proj_path,
        serde_json::to_string_pretty(&runtime_proj).unwrap(),
    )
    .unwrap();

    for (args, artifact) in [
        (
            vec![
                "frame",
                runtime_proj_path.to_str().unwrap(),
                "-t",
                "0.2s",
                "--json",
                "-o",
                out_png.to_str().unwrap(),
            ],
            &out_png,
        ),
        (
            vec![
                "strip",
                runtime_proj_path.to_str().unwrap(),
                "--count",
                "2",
                "--json",
                "-o",
                out_strip.to_str().unwrap(),
            ],
            &out_strip,
        ),
        (
            vec![
                "render",
                runtime_proj_path.to_str().unwrap(),
                "--no-audio",
                "--preset",
                "ultrafast",
                "--encoder",
                "software",
                "--hwaccel",
                "none",
                "--json",
                "-o",
                out_rt_mp4.to_str().unwrap(),
            ],
            &out_rt_mp4,
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
            .args(&args)
            .output()
            .expect("execute j2v");
        assert!(!out.status.success(), "runtime bad shader must fail: {:?}", args);
        assert!(!artifact.exists(), "must not leave artifact on shader failure: {:?}", artifact);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let json_val: serde_json::Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("stdout must be valid JSON for {:?}: {e}\nstdout={stdout}\nstderr={}", args, String::from_utf8_lossy(&out.stderr)));
        assert_eq!(json_val["success"], false);
        assert!(json_val["error"].as_str().is_some());
        let shader_errors = json_val["shaderErrors"]
            .as_array()
            .expect("shaderErrors array must be present");
        assert!(!shader_errors.is_empty());
        assert!(shader_errors[0].is_object(), "shaderErrors elements must be normalized objects: {:?}", shader_errors[0]);
        assert!(shader_errors[0]["path"].is_string());
        assert!(shader_errors[0]["message"].as_str().is_some_and(|m| m.contains("Shader compilation failed")));
    }
}

#[test]
fn test_cli_images_rejects_bad_shader_in_validate_and_images() {
    let dir = tempfile::tempdir().expect("temp dir");
    let proj_path = dir.path().join("bad-image-shader.json");
    let out_dir = dir.path().join("out");
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bad-img-shader", "width": 160, "height": 120, "format": "png" },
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
    fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let val_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["validate", proj_path.to_str().unwrap(), "--json"])
        .output()
        .expect("execute j2v validate");
    assert!(!val_out.status.success(), "bad shader in images[] must fail validate");

    let img_out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "images",
            proj_path.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("execute j2v images");
    assert!(!img_out.status.success(), "bad shader in images[] must fail j2v images");
    assert!(!out_dir.join("card-1.png").exists());
}


