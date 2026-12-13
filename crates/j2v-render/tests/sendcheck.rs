//! The render workers share these caches between threads, so every one of
//! them has to be `Send + Sync`. This test fails at compile time when a
//! cache gains a non-shareable field.

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn shared_caches_are_send_and_sync() {
    assert_send_sync::<j2v_render::assets::ImageCache>();
    assert_send_sync::<j2v_render::fonts::SharedFontRegistry>();
    assert_send_sync::<j2v_render::video::VideoCache>();
    assert_send_sync::<j2v_render::lottie_node::LottieCache>();
    assert_send_sync::<j2v_render::svg::SvgCache>();
    assert_send_sync::<j2v_render::qrcode_node::QrMatrixCache>();
    assert_send_sync::<j2v_render::math_node::MathCache>();
    assert_send_sync::<j2v_render::ShaderCache>();
    assert_send_sync::<j2v_render::background::BackgroundCache>();
    assert_send_sync::<j2v_render::layout_bridge::SceneLayoutCache>();
    // Phase 9B: IFC run data lives on the cached layout — it must stay free
    // of `!Send` Skia handles.
    assert_send_sync::<j2v_render::layout_bridge::ComputedSceneLayout>();
    assert_send_sync::<j2v_render::text::ParagraphCache>();
    assert_send_sync::<j2v_audio::AudioCache>();
    assert_send_sync::<j2v_timeline::types::ResolvedProject>();
}
