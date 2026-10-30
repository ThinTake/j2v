use std::process::Command;
use tempfile::tempdir;

#[test]
fn test_cli_config_set_get_unset_roundtrip() {
    let dir = tempdir().expect("tempdir");
    let config_file = dir.path().join("config.json");

    // 1. Set values using aliases and canonical keys
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "sarvam.key",
            "sk_live_1234567890abcdef",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config set");
    assert!(out.status.success());

    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "supertonic.endpoint",
            "http://127.0.0.1:9999/tts",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config set");
    assert!(out.status.success());

    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "align.endpoint",
            "http://127.0.0.1:8888/align",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config set");
    assert!(out.status.success());

    // 2. Get masked secret
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "get",
            "sarvam.key",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config get");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.trim(), "sk_l****cdef");

    // 3. Get revealed secret
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "get",
            "sarvam.key",
            "-r",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config get --reveal");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.trim(), "sk_live_1234567890abcdef");

    // 4. List config as JSON
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "list",
            "--json",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config list --json");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(
        val["tts"]["supertonic"]["endpoint"].as_str(),
        Some("http://127.0.0.1:9999/tts")
    );
    assert_eq!(
        val["align"]["endpoint"].as_str(),
        Some("http://127.0.0.1:8888/align")
    );
    // Secret is masked in list without --reveal
    assert_eq!(
        val["tts"]["sarvam"]["apiKey"].as_str(),
        Some("sk_l****cdef")
    );

    // 5. Unset a key
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "unset",
            "sarvam.key",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config unset");
    assert!(out.status.success());

    // 6. Verify key is unset
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "get",
            "sarvam.key",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config get unset");
    assert!(!out.status.success(), "Exit code should be non-zero for unset key");
}

#[test]
fn test_cli_config_init() {
    let dir = tempdir().expect("tempdir");
    let config_file = dir.path().join("sub").join("config.json");

    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "init",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config init");
    assert!(out.status.success());
    assert!(config_file.exists());

    let content = std::fs::read_to_string(&config_file).expect("read initialized config");
    let val: serde_json::Value = serde_json::from_str(&content).expect("valid json");
    assert_eq!(val["tts"]["defaultService"].as_str(), Some("sarvam"));
    assert_eq!(val["align"]["mode"].as_str(), Some("auto"));
}

#[test]
fn test_cli_voices_respects_custom_config() {
    let dir = tempdir().expect("tempdir");
    let config_file = dir.path().join("config.json");

    // Configure default service to sarvam
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "tts.defaultService",
            "sarvam",
            "-f",
            config_file.to_str().unwrap(),
        ])
        .output()
        .expect("j2v config set");
    assert!(out.status.success());

    // Query voices with --config
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "--config",
            config_file.to_str().unwrap(),
            "voices",
            "--list-languages",
            "--json",
        ])
        .output()
        .expect("j2v voices --config");
    assert!(out.status.success());

    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(val["defaultService"].as_str(), Some("sarvam"));
}
