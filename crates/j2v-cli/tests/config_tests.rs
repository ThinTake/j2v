use std::process::Command;
use tempfile::tempdir;

#[test]
fn test_cli_config_set_get_unset_roundtrip() {
    let dir = tempdir().expect("tempdir");
    let config_file = dir.path().join("config.json");

    // 1. Set values using canonical keys
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "tts.services.sarvam.apiKey",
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
            "tts.services.supertonic-local.baseUrl",
            "http://127.0.0.1:9999",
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
            "tts.services.sarvam.apiKey",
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
            "tts.services.sarvam.apiKey",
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
        val["tts"]["services"]["supertonic-local"]["baseUrl"].as_str(),
        Some("http://127.0.0.1:9999")
    );
    assert_eq!(
        val["align"]["endpoint"].as_str(),
        Some("http://127.0.0.1:8888/align")
    );
    // Secret is masked in list without --reveal
    assert_eq!(
        val["tts"]["services"]["sarvam"]["apiKey"].as_str(),
        Some("sk_l****cdef")
    );

    // 5. Unset a key
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "unset",
            "tts.services.sarvam.apiKey",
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
            "tts.services.sarvam.apiKey",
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
    assert_eq!(val["tts"]["defaultModel"].as_str(), Some("supertonic-local:supertonic-3"));
    assert_eq!(val["align"]["mode"].as_str(), Some("auto"));
}

#[test]
fn test_cli_voices_respects_custom_config() {
    let dir = tempdir().expect("tempdir");
    let config_file = dir.path().join("config.json");

    // Configure default model to sarvam
    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&[
            "config",
            "set",
            "tts.defaultModel",
            "sarvam:bulbul:v4-flash",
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
    assert_eq!(val["defaultModel"].as_str(), Some("sarvam:bulbul:v4-flash"));
}

// Voices catalog golden test: service/model/kind/enabled shape of --json output.
// Isolated from ambient config (`J2V_CONFIG` may disable sarvam on dev
// machines): point global config at a nonexistent temp file so defaults apply.
#[test]
fn test_cli_voices_json_catalog_shape() {
    use std::collections::HashSet;

    let dir = tempdir().expect("tempdir");
    let empty_config = dir.path().join("empty-config.json");

    let out = Command::new(env!("CARGO_BIN_EXE_j2v"))
        .args(&["voices", "--service", "sarvam", "--json"])
        .env("J2V_CONFIG", &empty_config)
        .current_dir(dir.path())
        .output()
        .expect("j2v voices --json");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");

    let voices = val["voices"].as_array().expect("voices array");
    assert!(!voices.is_empty(), "sarvam catalog must not be empty");
    let mut models = HashSet::new();
    for v in voices {
        assert_eq!(v["service"].as_str(), Some("sarvam"));
        assert_eq!(v["kind"].as_str(), Some("sarvam"));
        assert_eq!(v["enabled"].as_bool(), Some(true));
        assert!(!v["model"].as_str().unwrap_or_default().is_empty());
        assert!(!v["id"].as_str().unwrap_or_default().is_empty());
        models.insert(v["model"].as_str().unwrap().to_string());
    }
    assert!(models.contains("bulbul:v4-flash"), "v4 model present: {:?}", models);
    assert!(models.contains("bulbul:v3"), "v3 model present: {:?}", models);

    let services = val["services"].as_array().expect("services array");
    let sarvam = services.iter().find(|s| s["id"] == "sarvam").expect("sarvam service entry");
    assert_eq!(sarvam["kind"].as_str(), Some("sarvam"));
    assert_eq!(sarvam["enabled"].as_bool(), Some(true));
    assert!(!sarvam["name"].as_str().unwrap_or_default().is_empty());
}
