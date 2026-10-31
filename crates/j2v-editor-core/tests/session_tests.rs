use std::path::Path;
use j2v_editor_core::EditorSession;

#[test]
fn test_session_open_and_metadata() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let session = EditorSession::open(demo_path).expect("Failed to open session");
    let meta = session.get_metadata();
    assert!(meta.width > 0);
    assert!(meta.height > 0);
    assert!(meta.duration > 0.0);
    assert!(!meta.scenes.is_empty());
}

#[test]
fn test_session_render_frame() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open session");
    let meta = session.get_metadata();
    let buffer_size = (meta.width * meta.height * 4) as usize;
    let mut buffer = vec![0u8; buffer_size];

    let render_ms = session
        .render_frame_rgba(0.5, &mut buffer)
        .expect("Render frame failed");
    println!("Frame rendered in {:.2}ms", render_ms);

    // Verify buffer is not all zeros
    let has_non_zero = buffer.iter().any(|&b| b != 0);
    assert!(has_non_zero, "Rendered frame should not be completely blank");
}
