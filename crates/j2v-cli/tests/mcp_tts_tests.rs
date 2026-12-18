use j2v_cli::mcp::handlers::handle_render_video;
use j2v_cli::mcp::types::RenderVideoParams;
use serde_json::json;
use std::path::PathBuf;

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

#[tokio::test]
async fn test_mcp_inline_render_video_preserves_cwd_tts_cache() {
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
