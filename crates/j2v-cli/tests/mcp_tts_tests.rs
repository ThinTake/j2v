use j2v_cli::mcp::handlers::handle_render_video;
use j2v_cli::mcp::types::RenderVideoParams;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Mutex;

static PROCESS_STATE_LOCK: Mutex<()> = Mutex::new(());

struct CwdGuard {
    original: PathBuf,
}

impl CwdGuard {
    fn enter(dir: &std::path::Path) -> Self {
        let original = std::env::current_dir().expect("read current_dir");
        std::env::set_current_dir(dir).expect("set current_dir");
        Self { original }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
    }
}

struct EnvVarGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
}

impl EnvVarGuard {
    fn set(key: &'static str, value: &std::path::Path) -> Self {
        let previous = std::env::var_os(key);
        // SAFETY: serialized via PROCESS_STATE_LOCK across tests in this integration binary.
        unsafe {
            std::env::set_var(key, value);
        }
        Self { key, previous }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        // SAFETY: serialized via PROCESS_STATE_LOCK across tests in this integration binary.
        unsafe {
            match &self.previous {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

#[tokio::test]
async fn test_mcp_inline_render_video_preserves_cwd_tts_cache() {
    let _lock = PROCESS_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let cwd_tts = dir.path().join("assets").join("tts");
    std::fs::create_dir_all(&cwd_tts).unwrap();
    let pre_existing = cwd_tts.join("other-hash_0123456789abcdef.wav");
    std::fs::write(&pre_existing, b"RIFFdummy").unwrap();

    let out_mp4 = dir.path().join("inline.mp4");
    let proj = json!({
        "version": "1.0",
        "meta": {
            "title": "Inline P0-3 Test",
            "width": 160,
            "height": 120,
            "fps": 10
        },
        "scenes": [{
            "id": "s1",
            "duration": "0.5s",
            "background": "#102030",
            "nodes": []
        }]
    });

    let _cwd = CwdGuard::enter(dir.path());
    let res = handle_render_video(RenderVideoParams {
        project: Some(proj),
        project_path: None,
        output_path: Some(out_mp4.to_string_lossy().to_string()),
        alpha: Some(false),
        fps: Some(10),
        no_audio: Some(true),
        audio_codec: None,
        audio_bitrate: None,
        audio_rate: None,
        threads: Some(2),
        preset: Some("ultrafast".to_string()),
        crf: Some(23),
        bitrate: None,
        encoder: Some("software".to_string()),
        encoder_preset: None,
        hwaccel: Some("none".to_string()),
    });

    assert_eq!(res.is_error, Some(false), "render failed: {:?}", res.content);
    assert!(out_mp4.exists());
    assert!(
        pre_existing.exists(),
        "inline handle_render_video (project_path: None) must not prune <cwd>/assets/tts/"
    );
}

#[tokio::test]
async fn test_mcp_render_video_pruning_honors_j2v_config_over_local_config() {
    let _lock = PROCESS_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let proj_dir = dir.path().join("proj");
    let local_cfg_dir = proj_dir.join(".j2v");
    std::fs::create_dir_all(&local_cfg_dir).unwrap();

    // Local `.j2v/config.json` points `tts.cacheDir` at `local-tts`, while
    // `J2V_CONFIG` overrides it to `override-tts` (both inside `proj_dir`).
    let local_tts = proj_dir.join("local-tts");
    let override_tts = proj_dir.join("override-tts");
    std::fs::create_dir_all(&local_tts).unwrap();
    std::fs::create_dir_all(&override_tts).unwrap();

    let local_stale = local_tts.join("stale-hash_1111111111111111.wav");
    let override_stale = override_tts.join("stale-hash_2222222222222222.wav");
    std::fs::write(&local_stale, b"RIFFlocal").unwrap();
    std::fs::write(&override_stale, b"RIFFoverride").unwrap();

    std::fs::write(
        local_cfg_dir.join("config.json"),
        serde_json::to_string_pretty(&json!({
            "tts": { "cacheDir": "local-tts" }
        }))
        .unwrap(),
    )
    .unwrap();
    let explicit_cfg = dir.path().join("explicit-config.json");
    std::fs::write(
        &explicit_cfg,
        serde_json::to_string_pretty(&json!({
            "tts": { "cacheDir": "override-tts" }
        }))
        .unwrap(),
    )
    .unwrap();

    let proj_path = proj_dir.join("project.json");
    let proj = json!({
        "version": "1.0",
        "meta": {
            "title": "Config Precedence Prune Test",
            "width": 160,
            "height": 120,
            "fps": 10
        },
        "scenes": [{
            "id": "s1",
            "duration": "0.5s",
            "background": "#102030",
            "nodes": []
        }]
    });
    std::fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let out_mp4 = dir.path().join("out.mp4");
    let _env = EnvVarGuard::set("J2V_CONFIG", &explicit_cfg);
    let res = handle_render_video(RenderVideoParams {
        project: None,
        project_path: Some(proj_path.to_string_lossy().to_string()),
        output_path: Some(out_mp4.to_string_lossy().to_string()),
        alpha: Some(false),
        fps: Some(10),
        no_audio: Some(true),
        audio_codec: None,
        audio_bitrate: None,
        audio_rate: None,
        threads: Some(2),
        preset: Some("ultrafast".to_string()),
        crf: Some(23),
        bitrate: None,
        encoder: Some("software".to_string()),
        encoder_preset: None,
        hwaccel: Some("none".to_string()),
    });

    assert_eq!(res.is_error, Some(false), "render failed: {:?}", res.content);
    assert!(
        !override_stale.exists(),
        "J2V_CONFIG override cacheDir should be pruned with the same precedence as synthesis"
    );
    assert!(
        local_stale.exists(),
        "overridden local-tts cacheDir must not be pruned when J2V_CONFIG wins"
    );
}
