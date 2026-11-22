//! End-to-end CSS animation rendering checks: position changes over time and
//! relative-unit resolution in keyframe transforms.

use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::resolve_project;
use j2v_types::parse_project_json;

fn render_ink_min_x(json: &str, time: f64) -> i32 {
    let project = parse_project_json(json).expect("parse project");
    let resolved = resolve_project(&project).expect("resolve project");
    let mut ctx = RenderContext::new(200, 100).expect("render context");

    let fonts = FontRegistry::new();
    let images = ImageCache::new();
    let videos = VideoCache::new();
    let lotties = LottieCache::new();
    let svgs = SvgCache::new();
    let qrs = QrMatrixCache::new();
    let maths = MathCache::new();
    let audios = j2v_audio::AudioCache::new();

    render_project_frame(
        &resolved,
        time,
        &mut ctx,
        &fonts,
        &images,
        &videos,
        &lotties,
        &svgs,
        &qrs,
        &audios,
        &maths,
    );

    let info = skia_safe::ImageInfo::new(
        (200, 100),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        None,
    );
    let mut buffer = vec![0u8; 200 * 100 * 4];
    assert!(ctx
        .surface
        .read_pixels(&info, &mut buffer, 200 * 4, (0, 0)));

    let mut min_x = i32::MAX;
    for y in 0..100 {
        for x in 0..200 {
            let offset = ((y * 200 + x) * 4) as usize;
            if buffer[offset] > 180 && buffer[offset + 1] > 180 && buffer[offset + 2] > 180 {
                min_x = min_x.min(x);
            }
        }
    }
    assert!(min_x != i32::MAX, "expected a visible white block at t={time}");
    min_x
}

#[test]
fn css_animation_translates_over_time() {
    let json = r##"{
        "version": "1.0",
        "meta": {"title": "css animation render", "width": 200, "height": 100, "fps": 30, "background": "#000000"},
        "styles": [
            "@keyframes slide { 0% { transform: translateX(0px); } 100% { transform: translateX(100px); } }",
            ".slide { animation: slide 2s linear both; }"
        ],
        "scenes": [{
            "id": "s1",
            "duration": "3s",
            "nodes": [{
                "tag": "div",
                "id": "block",
                "attrs": {"class": "slide"},
                "style": {"position": "absolute", "left": 20, "top": 30, "width": 40, "height": 40, "backgroundColor": "#ffffff"}
            }]
        }]
    }"##;

    let at_quarter = render_ink_min_x(json, 0.5);
    let at_half = render_ink_min_x(json, 1.0);
    assert!(
        (at_quarter - 45).abs() <= 2,
        "expected x≈45 at 25%, got {at_quarter}"
    );
    assert!(
        (at_half - 70).abs() <= 2,
        "expected x≈70 at 50%, got {at_half}"
    );
}

#[test]
fn css_keyframe_transform_relative_units_resolve() {
    let json = r##"{
        "version": "1.0",
        "meta": {"title": "relative keyframe units", "width": 200, "height": 100, "fps": 30, "background": "#000000", "rootFontSize": 20},
        "styles": [
            "@keyframes slide { 0% { transform: translateX(0); } 100% { transform: translateX(2rem); } }",
            ".slide { animation: slide 2s linear both; }"
        ],
        "scenes": [{
            "id": "s1",
            "duration": "3s",
            "nodes": [{
                "tag": "div",
                "id": "block",
                "attrs": {"class": "slide"},
                "style": {"position": "absolute", "left": 20, "top": 30, "width": 40, "height": 40, "backgroundColor": "#ffffff"}
            }]
        }]
    }"##;

    // 2rem = 40px at the 20px root; 50% = 20px offset.
    let at_half = render_ink_min_x(json, 1.0);
    assert!(
        (at_half - 40).abs() <= 2,
        "expected relative-unit shift x≈40 at 50%, got {at_half}"
    );
}
