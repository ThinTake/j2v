//! Frame-parallel rendering must produce exactly the same frames as the
//! sequential renderer: a video frame is a pure function of its timestamp,
//! so the workers may only change *when* a frame is drawn, never what it
//! contains.

use j2v_render::{
    render_frames_parallel, FramePixelFormat, FontRegistry, ImageCache, LottieCache, MathCache,
    ParallelRenderOptions, QrMatrixCache, RenderContext, RenderResources, SharedFontRegistry,
    SvgCache, VideoCache,
};
use j2v_timeline::resolve_project;
use j2v_types::parse_project_json;

fn project_json() -> String {
    r##"{
        "version": "1.0",
        "meta": {"title": "parallel", "width": 160, "height": 90, "fps": 30, "background": "#101010"},
        "scenes": [
            {"id": "a", "duration": "1s", "background": "linear-gradient(90deg, #ff0000, #0000ff)",
             "nodes": [{"tag": "h1", "content": "AAA", "style": {"color": "#ffffff", "fontSize": "24px"}}]},
            {"id": "b", "duration": "1s", "background": "#204060",
             "nodes": [{"tag": "div", "style": {"width": "40px", "height": "40px", "background": "#00ff00"}}]}
        ]
    }"##
    .to_string()
}

struct Fixture {
    resolved: j2v_timeline::types::ResolvedProject,
    fonts: SharedFontRegistry,
    images: ImageCache,
    videos: VideoCache,
    lotties: LottieCache,
    svgs: SvgCache,
    qrs: QrMatrixCache,
    maths: MathCache,
    audios: j2v_audio::AudioCache,
}

fn fixture() -> Fixture {
    let proj = parse_project_json(&project_json()).expect("parse");
    let resolved = resolve_project(&proj).expect("resolve");
    Fixture {
        resolved,
        fonts: SharedFontRegistry::new(FontRegistry::new()),
        images: ImageCache::new(),
        videos: VideoCache::new(),
        lotties: LottieCache::new(),
        svgs: SvgCache::new(),
        qrs: QrMatrixCache::new(),
        maths: MathCache::new(),
        audios: j2v_audio::AudioCache::new(),
    }
}

fn resources<'a>(f: &'a Fixture) -> RenderResources<'a> {
    RenderResources {
        fonts: &f.fonts,
        images: &f.images,
        videos: &f.videos,
        lotties: &f.lotties,
        svgs: &f.svgs,
        qrs: &f.qrs,
        audios: &f.audios,
        maths: &f.maths,
    }
}

fn render(
    f: &Fixture,
    threads: usize,
    format: FramePixelFormat,
    frame_times: &[f64],
) -> Vec<(usize, Vec<u8>)> {
    let ctx = RenderContext::new(160, 90).expect("context");
    let options = ParallelRenderOptions {
        threads,
        pixel_format: format,
        ..Default::default()
    };
    let res = resources(f);
    let mut frames: Vec<(usize, Vec<u8>)> = Vec::new();
    render_frames_parallel(
        &f.resolved,
        frame_times,
        &res,
        160,
        90,
        &ctx.layout_cache,
        &ctx.paragraph_cache,
        &ctx.background_cache,
        &options,
        |index, pixels| {
            frames.push((index, pixels.to_vec()));
            Ok(())
        },
    )
    .expect("render");
    frames
}

#[test]
fn parallel_render_matches_sequential_render() {
    let f = fixture();
    let times: Vec<f64> = (0..12).map(|i| i as f64 / 30.0).collect();

    let sequential = render(&f, 1, FramePixelFormat::Rgba8888, &times);
    let parallel = render(&f, 4, FramePixelFormat::Rgba8888, &times);

    assert_eq!(sequential.len(), times.len());
    assert_eq!(parallel.len(), times.len());
    for (i, (seq, par)) in sequential.iter().zip(parallel.iter()).enumerate() {
        assert_eq!(seq.0, i, "frames must arrive in timeline order");
        assert_eq!(seq.1, par.1, "frame {} differs between 1 and 4 threads", i);
    }
}

#[test]
fn parallel_render_is_deterministic() {
    let f = fixture();
    let times: Vec<f64> = (0..8).map(|i| i as f64 / 30.0).collect();
    let first = render(&f, 4, FramePixelFormat::Rgba8888, &times);
    let second = render(&f, 4, FramePixelFormat::Rgba8888, &times);
    for (a, b) in first.iter().zip(second.iter()) {
        assert_eq!(a.1, b.1, "parallel rendering must be deterministic");
    }
}

#[test]
fn yuv_frames_have_the_expected_size() {
    let f = fixture();
    let times = vec![0.0, 0.5];
    let rgba = render(&f, 2, FramePixelFormat::Rgba8888, &times);
    let yuv = render(&f, 2, FramePixelFormat::Yuv420p, &times);
    assert_eq!(rgba[0].1.len(), 160 * 90 * 4);
    assert_eq!(yuv[0].1.len(), 160 * 90 * 3 / 2);
}

#[test]
fn yuva_frames_have_the_expected_size() {
    let f = fixture();
    let times = vec![0.0, 0.5];
    let yuva = render(&f, 2, FramePixelFormat::Yuva420p, &times);
    assert_eq!(yuva[0].1.len(), 160 * 90 * 5 / 2);
}

#[test]
fn yuva_frames_match_between_thread_counts_and_are_deterministic() {
    let f = fixture();
    let times: Vec<f64> = (0..6).map(|i| i as f64 / 30.0).collect();
    let one = render(&f, 1, FramePixelFormat::Yuva420p, &times);
    let four = render(&f, 4, FramePixelFormat::Yuva420p, &times);
    let again = render(&f, 4, FramePixelFormat::Yuva420p, &times);
    for ((a, b), c) in one.iter().zip(four.iter()).zip(again.iter()) {
        assert_eq!(a.1, b.1, "YUVA frame {} differs between 1 and 4 threads", a.0);
        assert_eq!(b.1, c.1, "YUVA frame {} is not deterministic", b.0);
    }
}

/// The alpha plane must be a straight copy of the RGBA alpha channel: no
/// premultiplication round-trip, no colour conversion. This is what keeps
/// translucent edges exact in the WebM output.
#[test]
fn yuva_alpha_plane_matches_rgba_alpha() {
    let f = fixture();
    let times = vec![0.0, 0.5, 1.5];
    let rgba = render(&f, 2, FramePixelFormat::Rgba8888, &times);
    let yuva = render(&f, 2, FramePixelFormat::Yuva420p, &times);

    for ((_, rgba_frame), (_, yuva_frame)) in rgba.iter().zip(yuva.iter()) {
        let color_len = 160 * 90 * 3 / 2;
        let alpha = &yuva_frame[color_len..];
        assert_eq!(alpha.len(), 160 * 90);
        for (i, a) in alpha.iter().enumerate() {
            assert_eq!(*a, rgba_frame[i * 4 + 3], "alpha mismatch at pixel {}", i);
        }
    }
}
