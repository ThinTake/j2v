use std::collections::HashMap;
use std::sync::Arc;
use std::thread;

use j2v_types::style::ObjectFit;
use skia_safe::{surfaces, Color, ImageInfo, Rect};

use super::timing::{parse_clock_value, sample_intervals, TimingSpec};
use super::{has_smil_markup, AnimatedSvg, CompiledSvg};
use crate::svg::{parse_svg_anim, render_usvg_tree, render_usvg_tree_in_box_anim, SvgCache};

fn render_compiled_rgba(compiled: &CompiledSvg, time_secs: f64, w: i32, h: i32) -> Vec<u8> {
    let tree = compiled.tree_at(time_secs, false).expect("tree_at");
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("surface");
    surface.canvas().clear(Color::TRANSPARENT);
    render_usvg_tree(
        surface.canvas(),
        &tree,
        Rect::from_wh(w as f32, h as f32),
        ObjectFit::Contain,
    );
    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    let info = ImageInfo::new_n32_premul((w, h), None);
    assert!(surface.read_pixels(&info, &mut pixels, (w as usize) * 4, (0, 0)));
    pixels
}

fn pixel_rgba(compiled: &CompiledSvg, time_secs: f64, w: i32, h: i32, x: i32, y: i32) -> Color {
    let tree = compiled.tree_at(time_secs, false).expect("tree_at");
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("surface");
    surface.canvas().clear(Color::TRANSPARENT);
    render_usvg_tree(
        surface.canvas(),
        &tree,
        Rect::from_wh(w as f32, h as f32),
        ObjectFit::Contain,
    );
    surface.peek_pixels().expect("pixels").get_color((x, y))
}

#[test]
fn test_w3c_clock_values() {
    let cases = [
        ("02:30:03", 9003.0),
        ("50:00:10.25", 180010.25),
        ("02:33", 153.0),
        ("00:10.5", 10.5),
        ("3.2h", 11520.0),
        ("45min", 2700.0),
        ("30s", 30.0),
        ("5ms", 0.005),
        ("12.467", 12.467),
        ("-1s", -1.0),
        ("+2.5s", 2.5),
    ];
    for (input, expected) in cases {
        let got = parse_clock_value(input).unwrap_or_else(|| panic!("failed to parse '{}'", input));
        assert!(
            (got - expected).abs() < 1e-6,
            "clock '{}' expected {}, got {}",
            input,
            expected,
            got
        );
    }
    assert!(parse_clock_value("01:60:00").is_none());
    assert!(parse_clock_value("indefinite").is_none());
    assert!(parse_clock_value("").is_none());
}

#[test]
fn test_w3c_value_modes_from_to_by_values() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <rect id="r1" x="0" y="0" width="10" height="10">
            <animate attributeName="width" values="40; 100; 40;" dur="10s" fill="freeze"/>
        </rect>
        <rect id="r2" x="0" y="20" width="10" height="10">
            <animate attributeName="width" from="50" to="100" dur="10s" fill="freeze"/>
        </rect>
        <rect id="r3" x="0" y="40" width="10" height="10">
            <animate attributeName="width" from="50" by="25" dur="10s" fill="freeze"/>
        </rect>
        <rect id="r4" x="0" y="60" width="40" height="10">
            <animate attributeName="width" by="30" dur="10s" fill="freeze"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile");
    let get_w = |t: f64, id: &str| -> f64 {
        let ov = anim.evaluate_overrides(t);
        let nid = anim.dom.id_map[id];
        ov[&nid]
            .attrs
            .iter()
            .find(|(k, _)| k == "width")
            .unwrap()
            .1
            .parse::<f64>()
            .unwrap()
    };

    // 1. values="40; 100; 40;" (trailing semicolon stripped)
    assert!((get_w(0.0, "r1") - 40.0).abs() < 1e-6);
    assert!((get_w(5.0, "r1") - 100.0).abs() < 1e-6);
    assert!((get_w(10.0, "r1") - 40.0).abs() < 1e-6);

    // 2. from="50" to="100"
    assert!((get_w(0.0, "r2") - 50.0).abs() < 1e-6);
    assert!((get_w(5.0, "r2") - 75.0).abs() < 1e-6);
    assert!((get_w(10.0, "r2") - 100.0).abs() < 1e-6);

    // 3. from="50" by="25"
    assert!((get_w(0.0, "r3") - 50.0).abs() < 1e-6);
    assert!((get_w(5.0, "r3") - 62.5).abs() < 1e-6);
    assert!((get_w(10.0, "r3") - 75.0).abs() < 1e-6);

    // 4. base width="40", by="30"
    assert!((get_w(0.0, "r4") - 40.0).abs() < 1e-6);
    assert!((get_w(5.0, "r4") - 55.0).abs() < 1e-6);
    assert!((get_w(10.0, "r4") - 70.0).abs() < 1e-6);
}

#[test]
fn test_w3c_discrete_string_font_style() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="80">
        <text id="txt" x="10" y="50" font-size="32" font-style="normal">Hello
            <animate attributeName="font-style" values="normal; italic" dur="10s" fill="freeze"/>
        </text>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile");
    let txt_id = anim.dom.id_map["txt"];

    let style_at = |t: f64| -> String {
        let ov = anim.evaluate_overrides(t);
        ov[&txt_id]
            .style_props
            .iter()
            .find(|(k, _)| k == "font-style")
            .unwrap()
            .1
            .clone()
    };

    assert_eq!(style_at(0.0), "normal");
    assert_eq!(style_at(4.99), "normal");
    assert_eq!(style_at(5.0), "italic");
    assert_eq!(style_at(9.99), "italic");
    assert_eq!(style_at(10.0), "italic");
}

#[test]
fn test_skia_animate_rect_geometry() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect x="0" y="0" width="20" height="100" fill="#ff0000">
            <animate attributeName="width" from="20" to="100" dur="4s" fill="freeze"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    assert!(!compiled.is_static());

    assert!(pixel_rgba(&compiled, 0.0, 100, 100, 10, 50).r() > 240);
    assert_eq!(pixel_rgba(&compiled, 0.0, 100, 100, 80, 50).a(), 0);

    // At t = 2s, width = 60
    assert!(pixel_rgba(&compiled, 2.0, 100, 100, 55, 50).r() > 240);
    assert_eq!(pixel_rgba(&compiled, 2.0, 100, 100, 80, 50).a(), 0);

    // At t = 4s & 8s (frozen), width = 100
    assert!(pixel_rgba(&compiled, 4.0, 100, 100, 90, 50).r() > 240);
    assert!(pixel_rgba(&compiled, 8.0, 100, 100, 90, 50).r() > 240);
}

#[test]
fn test_skia_set_visibility_and_fill_remove() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect x="10" y="10" width="80" height="80" fill="#00ff00" visibility="hidden">
            <set attributeName="visibility" to="visible" begin="2s" dur="3s"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    assert_eq!(pixel_rgba(&compiled, 1.0, 100, 100, 50, 50).a(), 0);
    assert!(pixel_rgba(&compiled, 3.0, 100, 100, 50, 50).g() > 240);
    // fill="remove" (default) reverts to hidden at t >= 5s
    assert_eq!(pixel_rgba(&compiled, 5.0, 100, 100, 50, 50).a(), 0);
}

#[test]
fn test_skia_animate_color_srgb() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" fill="#ff0000">
            <animateColor attributeName="fill" from="#ff0000" to="#0000ff" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    let start = pixel_rgba(&compiled, 0.0, 100, 100, 50, 50);
    assert!(start.r() > 240 && start.b() < 10);

    // Pure sRGB midpoint between (255,0,0) and (0,0,255) is ~(128,0,128).
    let mid = pixel_rgba(&compiled, 1.0, 100, 100, 50, 50);
    assert!(
        (mid.r() as i32 - 128).abs() <= 2 && mid.g() < 5 && (mid.b() as i32 - 128).abs() <= 2,
        "expected sRGB midpoint ~(128,0,128), got {:?}",
        mid
    );

    let end = pixel_rgba(&compiled, 4.0, 100, 100, 50, 50);
    assert!(end.b() > 240 && end.r() < 10);
}

#[test]
fn test_skia_animate_transform_forms() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <rect id="box" x="0" y="0" width="20" height="20" fill="#00ff00">
            <animateTransform attributeName="transform" type="translate" from="0 0" to="100 100" dur="2s" fill="freeze"/>
            <animateTransform attributeName="transform" type="scale" from="1" to="2" additive="sum" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    // At t = 0: translate(0,0) scale(1,1) -> rect covers [0..20, 0..20]
    assert!(pixel_rgba(&compiled, 0.0, 200, 200, 10, 10).g() > 240);
    assert_eq!(pixel_rgba(&compiled, 0.0, 200, 200, 120, 120).a(), 0);

    // At t = 2s (frozen): translate(100,100) scale(2,2) -> rect covers [100..140, 100..140]
    assert_eq!(pixel_rgba(&compiled, 2.0, 200, 200, 10, 10).a(), 0);
    assert!(pixel_rgba(&compiled, 2.0, 200, 200, 120, 120).g() > 240);
    assert!(pixel_rgba(&compiled, 2.0, 200, 200, 135, 135).g() > 240);
    assert_eq!(pixel_rgba(&compiled, 2.0, 200, 200, 145, 145).a(), 0);

    // Also verify rotate 3-arg & skewX formatting
    let rot_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="r" x="20" y="20" width="60" height="60" fill="#ff0000">
            <animateTransform attributeName="transform" type="rotate" from="0 50 50" to="90 50 50" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let rot_anim = AnimatedSvg::from_bytes(rot_svg.as_bytes()).expect("rot");
    let ov = rot_anim.evaluate_overrides(1.0);
    let rid = rot_anim.dom.id_map["r"];
    let tf = &ov[&rid].attrs.iter().find(|(k, _)| k == "transform").unwrap().1;
    assert_eq!(tf, "rotate(45, 50, 50)");
}

#[test]
fn test_inline_style_override_precedence() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" style="fill: #0000ff; opacity: 1">
            <animate attributeName="fill" to="#ff0000" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    let mid = pixel_rgba(&compiled, 1.0, 100, 100, 50, 50);
    assert!(mid.r() > 100 && mid.b() > 100, "expected purple mid, got {:?}", mid);

    let end = pixel_rgba(&compiled, 2.0, 100, 100, 50, 50);
    assert!(
        end.r() > 240 && end.b() < 10 && end.a() > 240,
        "animated fill must override static inline style fill while preserving opacity, got {:?}",
        end
    );
}

#[test]
fn test_xlink_href_external_target() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
        <rect id="targetRect" x="0" y="0" width="20" height="100" fill="#0000ff"/>
        <rect id="targetRect2" x="0" y="80" width="100" height="20" fill="#ff0000" visibility="hidden"/>
        <animate xlink:href="#targetRect" attributeName="width" from="20" to="100" dur="2s" fill="freeze"/>
        <set href="#targetRect2" attributeName="visibility" to="visible" begin="1s" dur="2s" fill="freeze"/>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    assert_eq!(pixel_rgba(&compiled, 0.0, 100, 100, 80, 30).a(), 0);
    assert!(pixel_rgba(&compiled, 2.0, 100, 100, 80, 30).b() > 240);
    assert!(pixel_rgba(&compiled, 2.0, 100, 100, 80, 90).r() > 240);
}

#[test]
fn test_negative_begin_and_fractional_repeat() {
    let mut attrs = HashMap::new();
    attrs.insert("begin".to_string(), "-1s".to_string());
    attrs.insert("dur".to_string(), "4s".to_string());
    attrs.insert("repeatCount".to_string(), "2.5".to_string());
    attrs.insert("fill".to_string(), "freeze".to_string());

    let intervals = TimingSpec::from_attrs(&attrs).compile_intervals();
    assert_eq!(intervals.len(), 1);
    assert!((intervals[0].active_end - 9.0).abs() < 1e-9);

    let s0 = sample_intervals(&intervals, 0.0);
    assert!(s0.active);
    assert_eq!(s0.iteration, 0);
    assert!((s0.simple_progress - 0.25).abs() < 1e-9);

    let sf = sample_intervals(&intervals, 12.0);
    assert!(!sf.active && sf.frozen);
    assert_eq!(sf.iteration, 2);
    assert!((sf.simple_progress - 0.5).abs() < 1e-9);

    // Exact-end fill="freeze" off-by-one check: dur=2s, repeatCount=3 -> ends at 6s with (2, 1.0)
    let mut exact_attrs = HashMap::new();
    exact_attrs.insert("dur".to_string(), "2s".to_string());
    exact_attrs.insert("repeatCount".to_string(), "3".to_string());
    exact_attrs.insert("fill".to_string(), "freeze".to_string());
    let exact_iv = TimingSpec::from_attrs(&exact_attrs).compile_intervals();

    for t in [6.0, 10.0] {
        let s = sample_intervals(&exact_iv, t);
        assert!(s.frozen);
        assert_eq!(s.iteration, 2, "at t={}", t);
        assert!((s.simple_progress - 1.0).abs() < 1e-9, "at t={}", t);
    }
}

#[test]
fn test_sandwich_priority_ordering() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" fill="#000000">
            <!-- Earlier begin, stays active 0..10s (green) -->
            <animate attributeName="fill" from="#00ff00" to="#00ff00" begin="0s" dur="10s"/>
            <!-- Later begin, active 2..5s with fill=remove (red) -->
            <animate attributeName="fill" from="#ff0000" to="#ff0000" begin="2s" dur="3s" fill="remove"/>
        </rect>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    assert!(pixel_rgba(&compiled, 1.0, 100, 100, 50, 50).g() > 240);
    assert!(pixel_rgba(&compiled, 3.0, 100, 100, 50, 50).r() > 240);
    // Once later animation ends (fill="remove"), earlier animation reclaims top of sandwich.
    assert!(pixel_rgba(&compiled, 6.0, 100, 100, 50, 50).g() > 240);

    // Equal begin: document order tie-break (values overrides earlier animation completely)
    let tie_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" fill="#000000">
            <animate attributeName="fill" values="#ff0000" begin="0s" dur="5s"/>
            <animate attributeName="fill" values="#0000ff" begin="0s" dur="5s"/>
        </rect>
    </svg>"##;
    let tie_compiled = CompiledSvg::from_bytes(tie_svg.as_bytes()).expect("compile");
    assert!(pixel_rgba(&tie_compiled, 2.5, 100, 100, 50, 50).b() > 240);
}

#[test]
fn test_static_svg_tier0_zero_overhead() {
    let static_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><g id="settings"><rect width="40" height="40" fill="#ff0000"/></g></svg>"##;
    assert!(!has_smil_markup(static_svg.as_bytes()));
    assert!(!has_smil_markup(b"<svg><settings/></svg>"));
    assert!(has_smil_markup(b"<svg><svg:animate attributeName='x' dur='1s'/></svg>"));
    assert!(has_smil_markup(b"<svg><svg:set attributeName='visibility' to='visible'/></svg>"));
    assert!(has_smil_markup(b"<svg><animateTransform type='rotate'/></svg>"));
    assert!(has_smil_markup(b"<svg><animateColor attributeName='fill'/></svg>"));
    assert!(has_smil_markup(b"<svg><animateMotion path='M0 0 L10 10'/></svg>"));

    let cache = SvgCache::new();
    let compiled = cache
        .get_or_parse_str_compiled("static", static_svg)
        .expect("compile static");
    assert!(compiled.is_static());

    let t0 = compiled.tree_at(0.0, false).expect("t0");
    let t5 = compiled.tree_at(5.0, false).expect("t5");
    assert!(Arc::ptr_eq(&t0, &t5), "Tier 0 static SVG must share exact Arc<usvg::Tree>");
}

#[test]
fn test_svg_anim_and_smil_composition() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <rect id="a" x="0" y="0" width="20" height="20" fill="#38bdf8">
            <animateTransform attributeName="transform" type="translate" from="0 0" to="60 0" dur="2s" fill="freeze"/>
        </rect>
        <path id="line" d="M 0 40 L 100 40" stroke="#22c55e" stroke-width="6" fill="none"/>
        <rect id="b" x="0" y="60" width="20" height="20" fill="#f43f5e"/>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile");
    let (tree, smil_overrides) = compiled
        .resolve_render(Some(2.0), false)
        .expect("render at 2s");

    let attrs: HashMap<String, serde_json::Value> = serde_json::from_value(serde_json::json!({
        "draw": 0.5,
        "drawIds": ["line"],
        "highlightIds": ["a", "line"],
        "dimOpacity": 0.2
    }))
    .unwrap();
    let anim = parse_svg_anim(&attrs);

    let mut surface = surfaces::raster_n32_premul((100, 100)).expect("surface");
    surface.canvas().clear(Color::TRANSPARENT);
    render_usvg_tree_in_box_anim(
        surface.canvas(),
        &tree,
        Rect::from_wh(100.0, 100.0),
        ObjectFit::Contain,
        None,
        anim.as_ref(),
        smil_overrides.as_ref(),
    );

    let pixels = surface.peek_pixels().expect("pixels");
    // Shape "a" translated to x=60..80 and kept at full alpha
    let a_px = pixels.get_color((70, 10));
    assert!(a_px.a() > 240 && a_px.b() > 200, "highlighted translated shape a must be opaque, got {:?}", a_px);
    // Stroke "line" drawn 50%: visible at x=25, absent at x=80
    assert!(pixels.get_color((25, 40)).g() > 180, "first half of drawIds=line must be drawn");
    assert_eq!(pixels.get_color((80, 40)).a(), 0, "second half of drawIds=line must not be drawn at draw=0.5");
    // Shape "b" dimmed to ~0.2 alpha (~51)
    let b_px = pixels.get_color((10, 70));
    assert!(b_px.a() > 20 && b_px.a() < 90, "non-highlighted shape b must be dimmed, got {:?}", b_px);
}

#[test]
fn test_parallel_render_determinism() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120">
        <rect x="10" y="10" width="40" height="40" fill="#ff0000">
            <animate attributeName="x" from="10" to="70" dur="6s" fill="freeze"/>
            <animateColor attributeName="fill" from="#ff0000" to="#00ff00" dur="6s" fill="freeze"/>
            <animateTransform attributeName="transform" type="rotate" from="0 30 30" to="90 30 30" dur="6s" fill="freeze"/>
        </rect>
    </svg>"##;

    let compiled = Arc::new(CompiledSvg::from_bytes(svg.as_bytes()).expect("compile"));
    let timestamps = [0.0, 1.5, 3.0, 4.5, 6.0];
    let sequential: Vec<Vec<u8>> = timestamps
        .iter()
        .map(|&t| render_compiled_rgba(&compiled, t, 120, 120))
        .collect();

    let handles: Vec<_> = (0..8)
        .map(|tid| {
            let c = compiled.clone();
            let seq = sequential.clone();
            thread::spawn(move || {
                for idx in (0..timestamps.len()).rev() {
                    let t = timestamps[(idx + tid) % timestamps.len()];
                    let expected = &seq[(idx + tid) % timestamps.len()];
                    let got = render_compiled_rgba(&c, t, 120, 120);
                    assert_eq!(&got, expected, "thread {} mismatch at t={}", tid, t);
                }
            })
        })
        .collect();

    for h in handles {
        h.join().expect("worker join");
    }
}

#[test]
fn test_length_units_and_painter_integration() {
    use crate::assets::ImageCache;
    use crate::fonts::FontRegistry;
    use crate::lottie_node::LottieCache;
    use crate::painter::paint_node;
    use crate::qrcode_node::QrMatrixCache;
    use crate::video::VideoCache;
    use j2v_timeline::query::ActiveNodeState;
    use kurbo::Rect as KurboRect;

    // 1. Length unit preservation (%) and mixed absolute unit px normalization (in + px)
    let len_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="pct" width="10%" height="10">
            <animate attributeName="width" from="10%" to="50%" dur="2s" fill="freeze"/>
        </rect>
        <rect id="abs" width="1in" height="10">
            <animate attributeName="width" from="1in" to="192px" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(len_svg.as_bytes()).expect("len");
    let ov = anim.evaluate_overrides(1.0);
    let pct_w = &ov[&anim.dom.id_map["pct"]]
        .attrs
        .iter()
        .find(|(k, _)| k == "width")
        .unwrap()
        .1;
    assert_eq!(pct_w, "30%");
    let abs_w = &ov[&anim.dom.id_map["abs"]]
        .attrs
        .iter()
        .find(|(k, _)| k == "width")
        .unwrap()
        .1;
    assert_eq!(abs_w, "144px");

    // 2. End-to-end painter.rs wiring for both "svg" and "img" nodes driven by local_time
    let smil_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" fill="#ff0000">
            <animateColor attributeName="fill" from="#ff0000" to="#0000ff" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;

    let font_reg = FontRegistry::new();
    let image_cache = ImageCache::new();
    let video_cache = VideoCache::new();
    let lottie_cache = LottieCache::new();
    let svg_cache = SvgCache::new();
    let qr_cache = QrMatrixCache::new();
    let audio_cache = j2v_audio::AudioCache::new();
    let math_cache = crate::math_node::MathCache::new();

    for (tag, id) in [("svg", "svg-n"), ("img", "img-n")] {
        let mut node = j2v_types::Node {
            tag: tag.to_string(),
            content: Some(smil_svg.to_string()),
            ..Default::default()
        };
        if tag == "img" {
            node.attrs
                .insert("src".to_string(), serde_json::Value::String(smil_svg.to_string()));
        }
        let resolved = j2v_timeline::types::ResolvedNode {
            id: Some(id.to_string()),
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let mut surface = surfaces::raster_n32_premul((100, 100)).expect("surface");
        surface.canvas().clear(Color::TRANSPARENT);
        let active = ActiveNodeState {
            node: &resolved,
            local_time: 2.0,
            progress: 0.4,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        paint_node(
            surface.canvas(),
            &resolved,
            &active,
            KurboRect::new(0.0, 0.0, 100.0, 100.0),
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &audio_cache,
            &math_cache,
        );
        let px = surface.peek_pixels().expect("pixels").get_color((50, 50));
        assert!(
            px.b() > 240 && px.r() < 10,
            "painter tag='{}' at local_time=2.0 must evaluate SMIL to blue, got {:?}",
            tag,
            px
        );
    }
}

fn find_ov_attr<'a>(anim: &AnimatedSvg, ov: &'a super::dom::NodeOverrides, id: &str, key: &str) -> &'a str {
    let nid = anim.dom.id_map[id];
    ov[&nid]
        .attrs
        .iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

fn find_ov_style<'a>(anim: &AnimatedSvg, ov: &'a super::dom::NodeOverrides, id: &str, key: &str) -> &'a str {
    let nid = anim.dom.id_map[id];
    ov[&nid]
        .style_props
        .iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

#[test]
fn test_w3c_anim01_all_five_elements() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="300" viewBox="0 0 800 300">
        <rect id="RectElement" x="300" y="100" width="300" height="100" fill="rgb(255,255,0)">
            <animate attributeName="x" attributeType="XML" begin="0s" dur="9s" fill="freeze" from="300" to="0"/>
            <animate attributeName="y" attributeType="XML" begin="0s" dur="9s" fill="freeze" from="100" to="0"/>
            <animate attributeName="width" attributeType="XML" begin="0s" dur="9s" fill="freeze" from="300" to="800"/>
            <animate attributeName="height" attributeType="XML" begin="0s" dur="9s" fill="freeze" from="100" to="300"/>
        </rect>
        <g transform="translate(100,100)">
            <text id="TextElement" x="0" y="0" style="font-family:Arial,sans-serif; font-size:35; visibility:hidden">It's alive!
                <set attributeName="visibility" attributeType="CSS" to="visible" begin="3s" dur="6s" fill="freeze"/>
                <animateMotion path="M 0 0 L 100 100" begin="3s" dur="6s" fill="freeze"/>
                <animateColor attributeName="fill" attributeType="CSS" from="rgb(0,0,255)" to="rgb(128,0,0)" begin="3s" dur="6s" fill="freeze"/>
                <animateTransform attributeName="transform" attributeType="XML" type="rotate" from="-30" to="0" begin="3s" dur="6s" fill="freeze"/>
                <animateTransform attributeName="transform" attributeType="XML" type="scale" from="1" to="3" additive="sum" begin="3s" dur="6s" fill="freeze"/>
            </text>
        </g>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile anim01");
    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compiled anim01");

    // t = 0s: rect at (300,100,300,100), text hidden (zero text pixels)
    let ov0 = anim.evaluate_overrides(0.0);
    assert_eq!(find_ov_attr(&anim, &ov0, "RectElement", "x"), "300");
    assert_eq!(find_ov_attr(&anim, &ov0, "RectElement", "y"), "100");
    assert_eq!(find_ov_attr(&anim, &ov0, "RectElement", "width"), "300");
    assert_eq!(find_ov_attr(&anim, &ov0, "RectElement", "height"), "100");
    assert!(!ov0.contains_key(&anim.dom.id_map["TextElement"]));
    // Pixel (110, 95) has no text (transparent, outside rect x=300..600)
    assert_eq!(pixel_rgba(&compiled, 0.0, 800, 300, 110, 95).a(), 0);

    // t = 3s: rect at (200, 66.67, 466.67, 166.67), text visible blue at rotate(-30) scale(1,1)
    let ov3 = anim.evaluate_overrides(3.0);
    assert!((find_ov_attr(&anim, &ov3, "RectElement", "x").parse::<f64>().unwrap() - 200.0).abs() < 1e-4);
    assert!((find_ov_attr(&anim, &ov3, "RectElement", "y").parse::<f64>().unwrap() - 66.666667).abs() < 1e-3);
    assert!((find_ov_attr(&anim, &ov3, "RectElement", "width").parse::<f64>().unwrap() - 466.666667).abs() < 1e-3);
    assert!((find_ov_attr(&anim, &ov3, "RectElement", "height").parse::<f64>().unwrap() - 166.666667).abs() < 1e-3);
    assert_eq!(find_ov_style(&anim, &ov3, "TextElement", "visibility"), "visible");
    assert_eq!(find_ov_style(&anim, &ov3, "TextElement", "fill"), "#0000ff");
    assert_eq!(
        find_ov_attr(&anim, &ov3, "TextElement", "transform"),
        "translate(0, 0) rotate(-30) scale(1, 1)"
    );

    // t = 6s: rect at (100, 33.33, 633.33, 233.33), text at motion(50,50), fill rgb(64,0,128), rotate -15, scale 2
    let ov6 = anim.evaluate_overrides(6.0);
    assert!((find_ov_attr(&anim, &ov6, "RectElement", "x").parse::<f64>().unwrap() - 100.0).abs() < 1e-4);
    assert!((find_ov_attr(&anim, &ov6, "RectElement", "y").parse::<f64>().unwrap() - 33.333333).abs() < 1e-3);
    assert!((find_ov_attr(&anim, &ov6, "RectElement", "width").parse::<f64>().unwrap() - 633.333333).abs() < 1e-3);
    assert!((find_ov_attr(&anim, &ov6, "RectElement", "height").parse::<f64>().unwrap() - 233.333333).abs() < 1e-3);
    assert_eq!(find_ov_style(&anim, &ov6, "TextElement", "fill"), "#400080");
    assert_eq!(
        find_ov_attr(&anim, &ov6, "TextElement", "transform"),
        "translate(50, 50) rotate(-15) scale(2, 2)"
    );

    // t = 9s & t = 12s (frozen): rect covers (0,0,800,300), text frozen at motion(100,100), #800000, rotate 0, scale 3
    for t in [9.0, 12.0] {
        let ov = anim.evaluate_overrides(t);
        assert_eq!(find_ov_attr(&anim, &ov, "RectElement", "x"), "0");
        assert_eq!(find_ov_attr(&anim, &ov, "RectElement", "y"), "0");
        assert_eq!(find_ov_attr(&anim, &ov, "RectElement", "width"), "800");
        assert_eq!(find_ov_attr(&anim, &ov, "RectElement", "height"), "300");
        assert_eq!(find_ov_style(&anim, &ov, "TextElement", "visibility"), "visible");
        assert_eq!(find_ov_style(&anim, &ov, "TextElement", "fill"), "#800000");
        assert_eq!(
            find_ov_attr(&anim, &ov, "TextElement", "transform"),
            "translate(100, 100) rotate(0) scale(3, 3)"
        );

        let tree = compiled.tree_at(t, false).expect("tree_at");
        let mut surface = surfaces::raster_n32_premul((800, 300)).expect("surface");
        surface.canvas().clear(Color::TRANSPARENT);
        render_usvg_tree(
            surface.canvas(),
            &tree,
            Rect::from_wh(800.0, 300.0),
            ObjectFit::Contain,
        );
        let pix = surface.peek_pixels().expect("pixels");
        let mut has_red_text = false;
        for py in 80..220 {
            for px in 180..620 {
                let c = pix.get_color((px, py));
                if c.a() > 200 && c.r() >= 100 && c.r() <= 160 && c.g() < 40 && c.b() < 40 {
                    has_red_text = true;
                    break;
                }
            }
            if has_red_text {
                break;
            }
        }
        assert!(has_red_text, "expected rendered dark-red text pixels at t={}", t);
    }
}

#[test]
fn test_w3c_keysplines_table() {
    let tables: [(&str, [f64; 5]); 4] = [
        ("0 0 1 1", [10.0, 12.5, 15.0, 17.5, 20.0]),
        (".5 0 .5 1", [10.0, 11.0, 15.0, 19.0, 20.0]),
        ("0 .75 .25 1", [10.0, 18.0, 19.3, 19.8, 20.0]),
        ("1 0 .25 .25", [10.0, 10.1, 10.6, 16.9, 20.0]),
    ];

    for (spline, expected) in tables {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
                <rect id="r" x="10" width="10" height="10">
                    <animate attributeName="x" from="10" to="20" dur="4s" calcMode="spline" keyTimes="0;1" keySplines="{}" fill="freeze"/>
                </rect>
            </svg>"##,
            spline
        );
        let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("spline svg");
        for (sec_idx, &exp) in expected.iter().enumerate() {
            let t = sec_idx as f64;
            let ov = anim.evaluate_overrides(t);
            let got = find_ov_attr(&anim, &ov, "r", "x").parse::<f64>().unwrap();
            assert!(
                (got - exp).abs() <= 0.15,
                "keySplines='{}' at t={}s expected {}, got {}",
                spline,
                t,
                exp,
                got
            );
        }
    }
}

#[test]
fn test_w3c_additive_accumulate_rect() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="r" width="20" height="10">
            <animate attributeName="width" from="0" to="10" dur="10s" repeatCount="5" additive="sum" accumulate="sum" fill="freeze"/>
        </rect>
        <rect id="to_only" width="20" height="10">
            <animate attributeName="width" to="30" dur="10s" repeatCount="3" accumulate="sum" fill="freeze"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile");
    let get_w = |t: f64, id: &str| -> f64 {
        let ov = anim.evaluate_overrides(t);
        find_ov_attr(&anim, &ov, id, "width").parse::<f64>().unwrap()
    };

    assert!((get_w(0.0, "r") - 20.0).abs() < 1e-6);
    assert!((get_w(5.0, "r") - 25.0).abs() < 1e-6);
    assert!((get_w(9.999, "r") - 30.0).abs() < 0.01);
    assert!((get_w(19.999, "r") - 40.0).abs() < 0.01);
    assert!((get_w(50.0, "r") - 70.0).abs() < 1e-6);

    // accumulate="sum" must be ignored for to-only animations (§19.2.8).
    assert!((get_w(25.0, "to_only") - 25.0).abs() < 1e-6);
    assert!((get_w(30.0, "to_only") - 30.0).abs() < 1e-6);
}

#[test]
fn test_w3c_animmotion01_mpath_auto_rotate() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="500" height="300" viewBox="0 0 500 300">
        <path id="path1" d="M100,250 C 100,50 400,50 400,250" fill="none" stroke="blue"/>
        <path id="tri" d="M-25,-12.5 L25,-12.5 L 0,-87.5 z" fill="yellow">
            <animateMotion dur="6s" repeatCount="indefinite" rotate="auto" origin="default">
                <mpath xlink:href="#path1"/>
            </animateMotion>
        </path>
        <rect id="rev" width="10" height="10">
            <animateMotion dur="6s" rotate="auto-reverse">
                <mpath xlink:href="#path1"/>
            </animateMotion>
        </rect>
        <rect id="fix" width="10" height="10">
            <animateMotion dur="6s" rotate="45">
                <mpath xlink:href="#path1"/>
            </animateMotion>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile animMotion01");

    // t = 0s: (100, 250), tangent straight up (-90 deg)
    let ov0 = anim.evaluate_overrides(0.0);
    assert_eq!(
        find_ov_attr(&anim, &ov0, "tri", "transform"),
        "translate(100, 250) rotate(-90)"
    );
    // auto-reverse adds 180 deg -> +90 deg
    assert_eq!(
        find_ov_attr(&anim, &ov0, "rev", "transform"),
        "translate(100, 250) rotate(90)"
    );
    // fixed 45 deg
    assert_eq!(
        find_ov_attr(&anim, &ov0, "fix", "transform"),
        "translate(100, 250) rotate(45)"
    );

    // t = 3s: symmetric cubic midpoint (250, 100), tangent right (0 deg)
    let ov3 = anim.evaluate_overrides(3.0);
    let tri3 = find_ov_attr(&anim, &ov3, "tri", "transform");
    let nums3: Vec<f64> = tri3
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().unwrap())
        .collect();
    assert_eq!(nums3.len(), 3, "tri3={}", tri3);
    assert!((nums3[0] - 250.0).abs() < 0.01 && (nums3[1] - 100.0).abs() < 0.01 && nums3[2].abs() < 0.01, "tri3={}", tri3);
    let fix3 = find_ov_attr(&anim, &ov3, "fix", "transform");
    let fnums3: Vec<f64> = fix3
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().unwrap())
        .collect();
    assert!((fnums3[0] - 250.0).abs() < 0.01 && (fnums3[1] - 100.0).abs() < 0.01 && (fnums3[2] - 45.0).abs() < 0.01, "fix3={}", fix3);

    // t = 6s: repeatCount="indefinite" wraps cleanly back to (100, 250) rotate(-90)
    let ov6 = anim.evaluate_overrides(6.0);
    assert_eq!(
        find_ov_attr(&anim, &ov6, "tri", "transform"),
        "translate(100, 250) rotate(-90)"
    );
}

#[test]
fn test_syncbase_chain_and_cycle_safety() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="r1" x="0" width="10" height="10">
            <animate id="c" attributeName="x" from="0" to="100" begin="b.begin+1s" dur="1s" fill="freeze"/>
            <animate id="b" attributeName="y" from="0" to="100" begin="a.end+0.5s" dur="2s" fill="freeze"/>
            <animate id="a" attributeName="width" from="10" to="30" begin="0s" dur="2s" fill="freeze"/>
            <animate id="rep" attributeName="height" from="10" to="50" begin="repSrc.repeat(1)+0.5s" dur="1s" fill="freeze"/>
            <animate id="repSrc" attributeName="rx" from="0" to="5" begin="0s" dur="2s" repeatCount="3"/>
            <animate attributeName="ry" from="0" to="10" begin="btn.click; wallclock(2025-01-01T00:00:00Z)" dur="1s"/>
        </rect>
        <rect id="cyc" x="0" width="10" height="10">
            <animate id="x" attributeName="x" from="0" to="10" begin="y.end" dur="1s"/>
            <animate id="y" attributeName="x" from="0" to="20" begin="x.end" dur="1s"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile syncbase & cycles");
    // Cycles + non-deterministic click/wallclock must degrade cleanly without active intervals.
    // a:[0,2], b:[2.5,4.5], c:[3.5,4.5], repSrc repeats at 2.0 -> rep:[2.5, 3.5]
    let ov3 = anim.evaluate_overrides(3.0);
    assert_eq!(find_ov_attr(&anim, &ov3, "r1", "width"), "30"); // a frozen
    assert_eq!(find_ov_attr(&anim, &ov3, "r1", "y"), "25"); // b 0.5/2.0
    assert_eq!(find_ov_attr(&anim, &ov3, "r1", "height"), "30"); // rep 0.5/1.0
    assert_eq!(find_ov_attr(&anim, &ov3, "r1", "x"), ""); // c starts at 3.5

    let ov4 = anim.evaluate_overrides(4.0);
    assert_eq!(find_ov_attr(&anim, &ov4, "r1", "x"), "50"); // c 0.5/1.0

    let ov5 = anim.evaluate_overrides(5.0);
    assert_eq!(find_ov_attr(&anim, &ov5, "r1", "b"), "");
    assert_eq!(find_ov_attr(&anim, &ov5, "r1", "x"), "100"); // c frozen
    assert_eq!(find_ov_attr(&anim, &ov5, "r1", "y"), "100"); // b frozen
    assert!(!ov5.contains_key(&anim.dom.id_map["cyc"]));
}

#[test]
fn test_restart_modes_and_min_max() {
    let make_attrs = |restart: &str| -> HashMap<String, String> {
        let mut m = HashMap::new();
        m.insert("begin".into(), "0s; 1s; 5s".into());
        m.insert("dur".into(), "3s".into());
        m.insert("restart".into(), restart.into());
        m
    };

    let always_iv = TimingSpec::from_attrs(&make_attrs("always")).compile_intervals();
    assert_eq!(always_iv.len(), 3);
    assert!((always_iv[0].active_end - 1.0).abs() < 1e-9);
    // At t = 2.5s, second interval [1, 4) is active at 0.5 progress
    let sa = sample_intervals(&always_iv, 2.5);
    assert!(sa.active && (sa.simple_progress - 0.5).abs() < 1e-9);

    let when_not_iv = TimingSpec::from_attrs(&make_attrs("whenNotActive")).compile_intervals();
    // 1s ignored because [0,3) is active at 1s; 5s accepted
    assert_eq!(when_not_iv.len(), 2);
    assert!((when_not_iv[0].begin - 0.0).abs() < 1e-9);
    assert!((when_not_iv[1].begin - 5.0).abs() < 1e-9);

    let never_iv = TimingSpec::from_attrs(&make_attrs("never")).compile_intervals();
    assert_eq!(never_iv.len(), 1);
    assert!((never_iv[0].begin - 0.0).abs() < 1e-9);

    // min="4s" extends dur="2s" holding end state until 4s
    let mut min_attrs = HashMap::new();
    min_attrs.insert("dur".into(), "2s".into());
    min_attrs.insert("min".into(), "4s".into());
    let min_iv = TimingSpec::from_attrs(&min_attrs).compile_intervals();
    let sm3 = sample_intervals(&min_iv, 3.0);
    assert!(sm3.active && (sm3.simple_progress - 1.0).abs() < 1e-9);
    let sm45 = sample_intervals(&min_iv, 4.5);
    assert!(!sm45.active && !sm45.frozen);

    // max="2s" truncates dur="5s" and freezes at 0.4
    let mut max_attrs = HashMap::new();
    max_attrs.insert("dur".into(), "5s".into());
    max_attrs.insert("max".into(), "2s".into());
    max_attrs.insert("fill".into(), "freeze".into());
    let max_iv = TimingSpec::from_attrs(&max_attrs).compile_intervals();
    let sx = sample_intervals(&max_iv, 3.0);
    assert!(sx.frozen && (sx.simple_progress - 0.4).abs() < 1e-9);

    // min > max ignored
    let mut invalid_mm = HashMap::new();
    invalid_mm.insert("dur".into(), "3s".into());
    invalid_mm.insert("min".into(), "5s".into());
    invalid_mm.insert("max".into(), "2s".into());
    let inv_iv = TimingSpec::from_attrs(&invalid_mm).compile_intervals();
    assert!((inv_iv[0].active_end - 3.0).abs() < 1e-9);
}

#[test]
fn test_inheritance_on_group() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60">
        <g id="grp" fill="#ff0000">
            <animate attributeName="fill" from="#ff0000" to="#00ff00" dur="2s" fill="freeze"/>
            <rect id="inherited" x="0" y="0" width="60" height="60"/>
            <rect id="explicit" x="60" y="0" width="60" height="60" fill="#0000ff"/>
        </g>
    </svg>"##;

    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile group inherit");
    // At t = 2s, left rect inherits green from <g>, right rect stays explicit blue.
    let left_end = pixel_rgba(&compiled, 2.0, 120, 60, 30, 30);
    let right_end = pixel_rgba(&compiled, 2.0, 120, 60, 90, 30);
    assert!(left_end.g() > 240 && left_end.r() < 10, "left got {:?}", left_end);
    assert!(right_end.b() > 240 && right_end.g() < 10, "right got {:?}", right_end);

    // Also verify attributeType CSS vs XML + <style> override precedence
    let style_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <style>.blueBox { fill: #0000ff; }</style>
        <rect id="r_css" class="blueBox" fill="#ff0000" x="0" y="0" width="50" height="100">
            <animate attributeName="fill" attributeType="CSS" to="#00ff00" dur="2s" fill="freeze"/>
        </rect>
        <rect id="r_xml" style="fill: #0000ff" fill="#ff0000" x="50" y="0" width="50" height="100">
            <animate attributeName="fill" attributeType="XML" to="#00ff00" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let sc = CompiledSvg::from_bytes(style_svg.as_bytes()).expect("style css/xml");
    // At t = 1s: CSS animation blends from <style> blue (#0000ff) -> green (#00ff00) => teal (0, 128, 128)
    let css_mid = pixel_rgba(&sc, 1.0, 100, 100, 25, 50);
    assert!(
        css_mid.r() < 10 && css_mid.g() > 100 && css_mid.b() > 100,
        "CSS should use <style> blue as base, got {:?}",
        css_mid
    );
    // XML animation reads XML fill="#ff0000" as base -> green (#00ff00) => olive (128, 128, 0)
    let xml_mid = pixel_rgba(&sc, 1.0, 100, 100, 75, 50);
    assert!(
        xml_mid.r() > 100 && xml_mid.g() > 100 && xml_mid.b() < 10,
        "XML should use XML fill red as base, got {:?}",
        xml_mid
    );
}

#[test]
fn test_paced_vs_linear_vs_keypoints() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <rect id="paced" x="0" width="10" height="10">
            <animate attributeName="x" values="0; 10; 100" dur="10s" calcMode="paced"/>
        </rect>
        <rect id="linear" x="0" width="10" height="10">
            <animate attributeName="x" values="0; 10; 100" dur="10s" calcMode="linear"/>
        </rect>
        <rect id="kp" width="10" height="10">
            <animateMotion path="M 0 0 L 100 0" keyPoints="0; 0.2; 1" keyTimes="0; 0.5; 1" calcMode="linear" dur="10s"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile paced/kp");
    let ov = anim.evaluate_overrides(5.0);

    let paced_x = find_ov_attr(&anim, &ov, "paced", "x").parse::<f64>().unwrap();
    let linear_x = find_ov_attr(&anim, &ov, "linear", "x").parse::<f64>().unwrap();
    assert!((paced_x - 50.0).abs() < 1e-6, "paced at 50% = {}", paced_x);
    assert!((linear_x - 10.0).abs() < 1e-6, "linear at 50% = {}", linear_x);
    assert_eq!(find_ov_attr(&anim, &ov, "kp", "transform"), "translate(20, 0)");
}

#[test]
fn test_path_d_morph_and_incompatible_fallback() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <path id="ok" d="M 0 0 L 100 0 L 100 100 Z">
            <animate attributeName="d" from="M 0 0 L 100 0 L 100 100 Z" to="M 0 0 L 100 50 L 50 100 Z" dur="2s" fill="freeze"/>
        </path>
        <path id="bad" d="M 0 0 L 100 0 Z">
            <animate attributeName="d" from="M 0 0 L 100 0 Z" to="M 0 0 C 20 0 80 0 100 0 C 100 50 100 80 100 100 Z" dur="2s" fill="freeze"/>
        </path>
        <rect id="dash" width="50" height="50">
            <animate attributeName="stroke-dasharray" from="2 8" to="10 0" dur="2s" fill="freeze"/>
        </rect>
        <linearGradient id="g">
            <stop id="st" offset="0%" stop-color="#000">
                <animate attributeName="offset" from="0%" to="100%" dur="2s" fill="freeze"/>
            </stop>
        </linearGradient>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile path morph");
    let ov_mid = anim.evaluate_overrides(1.0);
    assert_eq!(
        find_ov_attr(&anim, &ov_mid, "ok", "d"),
        "M 0 0 L 100 25 L 75 100 Z"
    );
    // Incompatible topology falls back cleanly to discrete
    let ov_early = anim.evaluate_overrides(0.5);
    assert_eq!(find_ov_attr(&anim, &ov_early, "bad", "d"), "M 0 0 L 100 0 Z");
    assert_eq!(
        find_ov_attr(&anim, &ov_mid, "bad", "d"),
        "M 0 0 C 20 0 80 0 100 0 C 100 50 100 80 100 100 Z"
    );
    // NumberList & StopOffset
    assert_eq!(find_ov_style(&anim, &ov_mid, "dash", "stroke-dasharray"), "6 4");
    assert_eq!(find_ov_attr(&anim, &ov_mid, "st", "offset"), "0.5");
}

#[test]
fn test_color_clamping_and_linear_rgb() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
        <rect id="clamp" x="0" y="0" width="100" height="100" fill="rgb(200, 0, 0)">
            <animateColor attributeName="fill" from="rgb(100, 0, 0)" to="rgb(100, 0, 0)" additive="sum" dur="2s"/>
        </rect>
        <rect id="lin" x="100" y="0" width="100" height="100" fill="#000000" color-interpolation="linearRGB">
            <animateColor attributeName="fill" from="#000000" to="#ffffff" dur="2s"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile colors");
    let ov = anim.evaluate_overrides(1.0);
    assert_eq!(find_ov_style(&anim, &ov, "clamp", "fill"), "#ff0000");

    // In linearRGB, mid-gray between #000 and #fff is ~188 (#bcbcbc), much brighter than sRGB 128.
    let lin_hex = find_ov_style(&anim, &ov, "lin", "fill");
    let r_val = u8::from_str_radix(&lin_hex[1..3], 16).unwrap();
    assert!(r_val > 175 && r_val < 200, "linearRGB mid-gray got {} ({})", lin_hex, r_val);
}

#[test]
fn test_sandwich_priority_and_transform_postmultiply() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="t" x="0" y="0" width="10" height="10">
            <animateTransform attributeName="transform" type="rotate" from="45" to="45" begin="0s" dur="10s"/>
            <animateTransform attributeName="transform" type="scale" from="2" to="2" additive="sum" begin="0s" dur="10s"/>
            <animateTransform attributeName="transform" type="translate" from="50 50" to="50 50" begin="2s" dur="3s" fill="remove"/>
        </rect>
    </svg>"##;

    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile sandwich tf");
    // Before 2s: rotate + scale composed in document order
    let ov1 = anim.evaluate_overrides(1.0);
    assert_eq!(find_ov_attr(&anim, &ov1, "t", "transform"), "rotate(45) scale(2, 2)");
    // During [2s, 5s): later begin with additive="replace" supersedes
    let ov3 = anim.evaluate_overrides(3.0);
    assert_eq!(find_ov_attr(&anim, &ov3, "t", "transform"), "translate(50, 50)");
    // After 5s: fill="remove" yields back to lower sandwich tracks
    let ov6 = anim.evaluate_overrides(6.0);
    assert_eq!(find_ov_attr(&anim, &ov6, "t", "transform"), "rotate(45) scale(2, 2)");
}

#[test]
fn test_target_resolver_tracks_smil_motion() {
    use crate::fonts::FontRegistry;
    use crate::target::{resolve_target_rect, TargetResolveContext};
    use kurbo::Rect as KurboRect;

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">
        <circle id="dot" cx="20" cy="20" r="10" fill="#ff0000">
            <animateMotion path="M 0 0 L 100 40" dur="2s" fill="freeze"/>
        </circle>
    </svg>"##;

    let mut node: j2v_types::Node = serde_json::from_str(r#"{"tag": "svg"}"#).unwrap();
    node.content = Some(svg.to_string());
    let resolved = j2v_timeline::types::ResolvedNode {
        id: Some("mySvg".to_string()),
        tag: "svg".to_string(),
        resolved_start: 0.0,
        resolved_end: 5.0,
        node,
        children: vec![],
        resolved_attr_times: Default::default(),
    };
    let rect = KurboRect::new(0.0, 0.0, 200.0, 100.0);
    let mut bounds = HashMap::new();
    bounds.insert("mySvg".to_string(), rect);
    let fonts = FontRegistry::new();
    let svgs = SvgCache::new();
    let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&resolved];

    let mut lt0 = HashMap::new();
    lt0.insert("mySvg".to_string(), 0.0);
    let ctx0 = TargetResolveContext {
        scene_nodes: &nodes,
        abs_bounds: &bounds,
        font_registry: &fonts,
        svg_cache: &svgs,
        paragraph_cache: None,
        local_times: Some(&lt0),
    };
    let r0 = resolve_target_rect("#mySvg:#dot", &ctx0).expect("target at t=0");

    let mut lt2 = HashMap::new();
    lt2.insert("mySvg".to_string(), 2.0);
    let ctx2 = TargetResolveContext {
        scene_nodes: &nodes,
        abs_bounds: &bounds,
        font_registry: &fonts,
        svg_cache: &svgs,
        paragraph_cache: None,
        local_times: Some(&lt2),
    };
    let r2 = resolve_target_rect("#mySvg:dot", &ctx2).expect("target at t=2");

    assert!((r0.x0 - 10.0).abs() < 1.0 && (r0.y0 - 10.0).abs() < 1.0, "r0={:?}", r0);
    assert!((r2.x0 - 110.0).abs() < 1.0 && (r2.y0 - 50.0).abs() < 1.0, "r2={:?}", r2);

    // Phase 3: verify target resolver also respects `smil: false` and explicit `time`.
    let mut node_off = resolved.clone();
    node_off
        .node
        .attrs
        .insert("smil".to_string(), serde_json::json!(false));
    let nodes_off: Vec<&j2v_timeline::types::ResolvedNode> = vec![&node_off];
    let ctx_off = TargetResolveContext {
        scene_nodes: &nodes_off,
        ..ctx2
    };
    let r_off = resolve_target_rect("#mySvg:dot", &ctx_off).expect("target with smil=false");
    assert!(
        (r_off.x0 - 10.0).abs() < 1.0 && (r_off.y0 - 10.0).abs() < 1.0,
        "smil=false must keep dot at t=0 base pos: r_off={:?}",
        r_off
    );
}

#[test]
fn test_svg_export_time_and_isolation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".j2v");
    std::fs::create_dir_all(&root).unwrap();
    let dir = tempfile::Builder::new()
        .prefix("smil-export-iso-")
        .tempdir_in(root)
        .unwrap();
    let image_path = dir.path().join("blocked.png");
    image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 255, 0, 255]))
        .save_with_format(&image_path, image::ImageFormat::Png)
        .unwrap();
    let href = image_path
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;");

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40">
            <image width="80" height="40" href="{href}"/>
            <rect x="0" y="0" width="20" height="40" fill="#ff0000">
                <animate attributeName="x" from="0" to="60" dur="6s" fill="freeze"/>
            </rect>
        </svg>"##
    );

    let result = crate::svg_export::render_svg_to_png(
        svg.as_bytes(),
        crate::svg_export::SvgPngOptions {
            time: Some(3.0),
            ..Default::default()
        },
    )
    .expect("render_svg_to_png at t=3s");

    let decoded = image::load_from_memory_with_format(&result.png, image::ImageFormat::Png)
        .unwrap()
        .to_rgba8();
    // At t=3s (50%), x = 30 -> rect covers [30, 50). x=10 stays transparent (local image blocked).
    assert_eq!(decoded.get_pixel(10, 20).0, [0, 0, 0, 0]);
    assert_eq!(decoded.get_pixel(40, 20).0, [255, 0, 0, 255]);
}

#[test]
fn test_smil_snapshot_cache_hits_and_lru_eviction() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20">
        <rect x="0" y="0" width="10" height="20" fill="#ff0000">
            <animate attributeName="x" from="0" to="50" begin="1s" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).unwrap();
    let CompiledSvg::DomAnimated(ref animated) = compiled else {
        panic!("expected DomAnimated");
    };

    // Pre-begin plateau: t=0.0 and t=0.5 share empty override hash -> exact same Arc<Tree>.
    let t_pre1 = compiled.tree_at(0.0, false).unwrap();
    let t_pre2 = compiled.tree_at(0.5, false).unwrap();
    assert!(Arc::ptr_eq(&t_pre1, &t_pre2));

    // smil: false (base_tree) also has empty override hash -> hits same entry.
    let t_base = compiled.base_tree(false).unwrap();
    assert!(Arc::ptr_eq(&t_pre1, &t_base));

    // Post-freeze plateau: t=3.0 and t=10.0 hit identical frozen override hash.
    let t_frz1 = compiled.tree_at(3.0, false).unwrap();
    let t_frz2 = compiled.tree_at(10.0, false).unwrap();
    assert!(Arc::ptr_eq(&t_frz1, &t_frz2));
    assert!(!Arc::ptr_eq(&t_pre1, &t_frz1));

    // Sweep 15 distinct active timestamps -> LRU capacity stays bounded at 8.
    for i in 1..=15 {
        let t = 1.0 + (i as f64) * 0.1;
        let _ = compiled.tree_at(t, false).unwrap();
    }
    assert_eq!(animated.snapshot_cache_len(), 8);
}

#[test]
fn test_smil_playback_controls_end_to_end() {
    use crate::svg::resolve_smil_time;

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
        <rect x="0" y="0" width="20" height="20" fill="#ff0000">
            <animate attributeName="x" from="20" to="80" begin="0s" dur="4s" fill="freeze"/>
        </rect>
    </svg>"##;
    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).unwrap();

    // smil: false renders static base (x=0) without SMIL overrides, regardless of local_time,
    // and hits the cached base snapshot across different timestamps.
    let mut attrs_off = HashMap::new();
    attrs_off.insert("smil".into(), serde_json::json!(false));
    let tree_off_1 = compiled
        .resolve_tree(resolve_smil_time(&attrs_off, 1.0), false)
        .unwrap();
    let tree_off_4 = compiled
        .resolve_tree(resolve_smil_time(&attrs_off, 4.0), false)
        .unwrap();
    assert!(Arc::ptr_eq(&tree_off_1, &tree_off_4));

    let mut surf = surfaces::raster_n32_premul((100, 20)).unwrap();
    surf.canvas().clear(Color::TRANSPARENT);
    render_usvg_tree(
        surf.canvas(),
        &tree_off_4,
        Rect::from_wh(100.0, 20.0),
        ObjectFit::Contain,
    );
    let pix = surf.peek_pixels().unwrap();
    assert_eq!(pix.get_color((10, 10)).r(), 255);
    assert_eq!(pix.get_color((30, 10)).a(), 0);

    // speed=2.0, timeOffset=0.5 at local_time=0.75 -> 2.0s (midway x=50).
    let mut attrs_scaled = HashMap::new();
    attrs_scaled.insert("speed".into(), serde_json::json!(2.0));
    attrs_scaled.insert("timeOffset".into(), serde_json::json!(0.5));
    let resolved_t = resolve_smil_time(&attrs_scaled, 0.75).unwrap();
    assert!((resolved_t - 2.0).abs() < 1e-9);
    let p_mid = pixel_rgba(&compiled, resolved_t, 100, 20, 60, 10);
    assert_eq!(p_mid.a(), 255);
    assert_eq!(p_mid.r(), 255);

    // Explicit `time` overrides speed/timeOffset/local_time.
    attrs_scaled.insert("time".into(), serde_json::json!(4.0));
    assert_eq!(resolve_smil_time(&attrs_scaled, 0.0), Some(4.0));
}

#[test]
fn test_tier1_vs_tier2_pixel_parity() {
    let fixtures: Vec<(&str, Option<serde_json::Value>)> = vec![
        // Fixture 1: Untagged shapes (synthetic __j2v_smil_* IDs), transform, color, opacity,
        // fill-opacity, stroke, stroke-opacity, stroke-width, stroke-dashoffset.
        (
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">
                <rect x="10" y="10" width="36" height="36" fill="#2563eb" stroke="#f59e0b" stroke-width="4" stroke-dasharray="10 4" stroke-dashoffset="0">
                    <animate attributeName="fill" from="#2563eb" to="#ef4444" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="fill-opacity" from="1" to="0.4" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="stroke" from="#f59e0b" to="#10b981" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="stroke-opacity" from="1" to="0.5" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="stroke-width" from="2" to="8" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="stroke-dashoffset" from="0" to="28" begin="0s" dur="4s" fill="freeze"/>
                    <animateTransform attributeName="transform" type="translate" from="0,0" to="30,20" begin="0s" dur="4s" fill="freeze"/>
                </rect>
                <circle cx="80" cy="80" r="22" fill="#8b5cf6" stroke="#ffffff" stroke-width="4">
                    <animate attributeName="opacity" from="0.2" to="1.0" begin="0s" dur="2.5s" fill="freeze"/>
                </circle>
            </svg>"##,
            None,
        ),
        // Fixture 2: <g> with base transform, additive rotate, animateMotion + mpath/auto rotate,
        // visibility & display toggles, and frozen last value.
        (
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="120" height="120" viewBox="0 0 120 120">
                <g id="grp" transform="translate(20, 25)" opacity="0.9">
                    <animateMotion path="M 0 0 L 40 30" rotate="auto" begin="0.5s" dur="3s" fill="freeze"/>
                    <animateTransform attributeName="transform" type="rotate" from="0" to="90" additive="sum" begin="0.5s" dur="3s" fill="freeze"/>
                    <animate attributeName="opacity" from="0.4" to="1.0" begin="1s" dur="2s" fill="remove"/>
                    <rect id="inner" x="-10" y="-10" width="24" height="16" fill="#06b6d4">
                        <set attributeName="fill" to="#f43f5e" begin="2s" dur="1.5s"/>
                    </rect>
                </g>
                <rect id="visbox" x="10" y="85" width="30" height="20" fill="#22c55e" visibility="hidden">
                    <set attributeName="visibility" to="visible" begin="1s" dur="2.5s"/>
                </rect>
                <rect id="dispbox" x="75" y="15" width="25" height="25" fill="#eab308">
                    <set attributeName="display" to="none" begin="1.5s" dur="2s"/>
                </rect>
            </svg>"##,
            None,
        ),
        // Fixture 3: Group additive="replace" discarding base transform while active, plus SvgAnim composition.
        (
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">
                <g id="hero" transform="translate(15, 15)">
                    <animateTransform attributeName="transform" type="scale" from="1" to="1.8" begin="1s" dur="2.5s" fill="remove"/>
                    <rect x="5" y="5" width="35" height="35" fill="#ec4899" stroke="#111827" stroke-width="3"/>
                </g>
                <path id="track" d="M 10 95 L 110 95" fill="none" stroke="#14b8a6" stroke-width="6">
                    <animate attributeName="stroke-opacity" from="0.3" to="1.0" begin="0s" dur="4s" fill="freeze"/>
                </path>
            </svg>"##,
            Some(serde_json::json!({
                "draw": 0.65,
                "drawIds": ["track"],
                "highlightIds": ["track"],
                "dimOpacity": 0.35
            })),
        ),
    ];

    let timestamps = [
        0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0,
    ];
    let info = skia_safe::ImageInfo::new_n32_premul((120, 120), None);

    for (f_idx, (svg, anim_json)) in fixtures.iter().enumerate() {
        let fast = CompiledSvg::from_bytes(svg.as_bytes()).expect("compile tier1");
        assert!(
            fast.is_fast_animated(),
            "Fixture {} must qualify for CompiledSvg::FastAnimated",
            f_idx
        );
        let tier2 = CompiledSvg::DomAnimated(Arc::new(
            AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile tier2"),
        ));
        let anim = anim_json.as_ref().and_then(|j| {
            let map: HashMap<String, serde_json::Value> = serde_json::from_value(j.clone()).unwrap();
            parse_svg_anim(&map)
        });

        for &t in &timestamps {
            let (fast_tree, fast_ov) = fast.resolve_render(Some(t), false).expect("tier1 render");
            let (t2_tree, t2_ov) = tier2.resolve_render(Some(t), false).expect("tier2 render");
            assert!(fast_ov.is_some());
            assert!(t2_ov.is_none());

            let mut s1 = surfaces::raster_n32_premul((120, 120)).unwrap();
            s1.canvas().clear(Color::TRANSPARENT);
            render_usvg_tree_in_box_anim(
                s1.canvas(),
                &fast_tree,
                Rect::from_wh(120.0, 120.0),
                ObjectFit::Contain,
                None,
                anim.as_ref(),
                fast_ov.as_ref(),
            );

            let mut s2 = surfaces::raster_n32_premul((120, 120)).unwrap();
            s2.canvas().clear(Color::TRANSPARENT);
            render_usvg_tree_in_box_anim(
                s2.canvas(),
                &t2_tree,
                Rect::from_wh(120.0, 120.0),
                ObjectFit::Contain,
                None,
                anim.as_ref(),
                None,
            );

            let mut p1 = vec![0u8; 120 * 120 * 4];
            let mut p2 = vec![0u8; 120 * 120 * 4];
            assert!(s1.read_pixels(&info, &mut p1, 120 * 4, (0, 0)));
            assert!(s2.read_pixels(&info, &mut p2, 120 * 4, (0, 0)));

            let max_diff = p1
                .iter()
                .zip(p2.iter())
                .map(|(&a, &b)| a.abs_diff(b))
                .max()
                .unwrap_or(0);
            assert!(
                max_diff <= 1,
                "Fixture {} @ t={}s pixel parity mismatch: max channel delta = {}",
                f_idx,
                t,
                max_diff
            );
        }
    }
}

#[test]
fn test_tier1_eligibility_and_tier2_fallback() {
    // 1. Geometry attr (`x`) -> falls back to Tier 2 DomAnimated.
    let geom = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <rect x="0" y="0" width="20" height="20" fill="#ff0000">
            <animate attributeName="x" from="0" to="30" dur="2s"/>
        </rect>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(geom.as_bytes()).unwrap().is_fast_animated());

    // 2. Gradient stop inside <defs> -> falls back to Tier 2.
    let defs_anim = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <defs><linearGradient id="g"><stop offset="0%" stop-color="#f00">
            <animate attributeName="stop-color" from="#f00" to="#00f" dur="2s"/>
        </stop></linearGradient></defs>
        <rect width="50" height="50" fill="url(#g)"/>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(defs_anim.as_bytes()).unwrap().is_fast_animated());

    // 3. Target referenced by <use> -> falls back to Tier 2.
    let use_anim = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <g id="proto"><rect x="0" y="0" width="10" height="10" fill="#f00">
            <animate attributeName="fill" from="#f00" to="#00f" dur="2s"/>
        </rect></g>
        <use href="#proto" x="20"/>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(use_anim.as_bytes()).unwrap().is_fast_animated());

    // 4. Animating `fill` on <g> -> falls back to Tier 2.
    let grp_fill = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <g><rect x="0" y="0" width="20" height="20"/>
            <animate attributeName="fill" from="#f00" to="#00f" dur="2s"/>
        </g>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(grp_fill.as_bytes()).unwrap().is_fast_animated());

    // 5. Leaf with base transform + animateTransform -> falls back to Tier 2.
    let leaf_tf = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <rect x="0" y="0" width="10" height="10" transform="translate(5,5)">
            <animateTransform attributeName="transform" type="rotate" from="0" to="90" dur="2s"/>
        </rect>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(leaf_tf.as_bytes()).unwrap().is_fast_animated());

    // 6. Leaf with base transform + animateMotion -> falls back to Tier 2.
    let leaf_motion_tf = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <rect x="0" y="0" width="10" height="10" transform="translate(5,5)">
            <animateMotion path="M 0 0 L 20 0" rotate="auto" dur="2s"/>
        </rect>
    </svg>"##;
    assert!(!CompiledSvg::from_bytes(leaf_motion_tf.as_bytes()).unwrap().is_fast_animated());
}

#[test]
fn test_doctype_svg_parsing() {
    let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60" viewBox="0 0 60 60">
  <rect id="box" x="10" y="10" width="20" height="20" fill="#ff0000">
    <animate attributeName="x" from="10" to="30" dur="2s" fill="freeze"/>
  </rect>
</svg>"##;
    let compiled = CompiledSvg::from_bytes_isolated(svg.as_bytes()).expect("doctype parse");
    assert_eq!(pixel_rgba(&compiled, 0.0, 60, 60, 15, 15).r(), 255);
    assert_eq!(pixel_rgba(&compiled, 2.0, 60, 60, 45, 15).r(), 255);
}

#[test]
fn test_scale_by_only_and_accumulate() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="s" x="0" y="0" width="10" height="10" fill="#ff0000">
            <animateTransform attributeName="transform" type="scale" by="2" dur="2s" repeatCount="2" accumulate="sum" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile scale by");
    let ov0 = anim.evaluate_overrides(0.0);
    assert_eq!(find_ov_attr(&anim, &ov0, "s", "transform"), "scale(1, 1)");
    let ov1 = anim.evaluate_overrides(1.0);
    assert_eq!(find_ov_attr(&anim, &ov1, "s", "transform"), "scale(2, 2)");
    let ov3 = anim.evaluate_overrides(3.0);
    assert_eq!(find_ov_attr(&anim, &ov3, "s", "transform"), "scale(4, 4)");
    let ov5 = anim.evaluate_overrides(5.0);
    assert_eq!(find_ov_attr(&anim, &ov5, "s", "transform"), "scale(5, 5)");

    // Ensure non-zero rendering at t = 0 inside (0,0)..(10,10)
    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).unwrap();
    assert_eq!(pixel_rgba(&compiled, 0.0, 100, 100, 5, 5).r(), 255);
    assert_eq!(pixel_rgba(&compiled, 0.0, 100, 100, 15, 15).a(), 0);
    assert_eq!(pixel_rgba(&compiled, 1.0, 100, 100, 15, 15).r(), 255);
}

#[test]
fn test_motion_with_base_transform_order() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">
        <g id="carrier" transform="translate(100, 100)">
            <animateMotion path="M 0 0 L 0 40" rotate="auto" dur="2s" fill="freeze"/>
            <rect x="-5" y="-5" width="10" height="10" fill="#22c55e"/>
        </g>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile base+motion");
    let ov1 = anim.evaluate_overrides(1.0);
    // base_transform must remain outermost: translate(100, 100) translate(0, 20) rotate(90)
    assert_eq!(
        find_ov_attr(&anim, &ov1, "carrier", "transform"),
        "translate(100, 100) translate(0, 20) rotate(90)"
    );

    // Tier 1 and Tier 2 pixel output must place the square at (100, 120), not rotated around (0, 0).
    let fast = CompiledSvg::from_bytes(svg.as_bytes()).unwrap();
    assert!(fast.is_fast_animated());
    let slow = CompiledSvg::DomAnimated(Arc::new(anim));
    assert_eq!(pixel_rgba(&fast, 1.0, 200, 200, 100, 120).g(), 197);
    assert_eq!(pixel_rgba(&slow, 1.0, 200, 200, 100, 120).g(), 197);
}

#[test]
fn test_invalid_zero_negative_dur() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
        <rect id="z" x="0" y="0" width="10" height="10">
            <animate attributeName="x" from="10" to="40" dur="0s" fill="freeze"/>
            <animate attributeName="y" from="10" to="40" dur="-2s" fill="freeze"/>
            <animate attributeName="width" from="20" to="40" dur="bogus" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).unwrap();
    assert!(anim.tracks.is_empty(), "invalid/zero dur tracks must compile to empty intervals");
}

#[test]
fn test_motion_paced_keypoints() {
    // §19.2.12: calcMode="paced" paces through keyPoints and ignores keyTimes.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40">
        <rect id="r" x="0" y="0" width="10" height="10">
            <animateMotion path="M 0 0 L 100 0" keyPoints="0.2; 0.8" keyTimes="0; 0.1; 1" calcMode="paced" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).unwrap();
    let ov0 = anim.evaluate_overrides(0.0);
    assert_eq!(find_ov_attr(&anim, &ov0, "r", "transform"), "translate(20, 0)");
    let ov1 = anim.evaluate_overrides(1.0);
    assert_eq!(find_ov_attr(&anim, &ov1, "r", "transform"), "translate(50, 0)");
    let ov2 = anim.evaluate_overrides(2.0);
    assert_eq!(find_ov_attr(&anim, &ov2, "r", "transform"), "translate(80, 0)");
}

#[test]
fn test_fill_none_with_fill_opacity_parity() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40">
        <rect id="r" x="5" y="5" width="30" height="30" fill="none" fill-opacity="0.3" stroke="#ffffff">
            <animate attributeName="fill" from="none" to="#ff0000" begin="1s" dur="1s" fill="freeze"/>
        </rect>
    </svg>"##;
    let compiled = CompiledSvg::from_bytes(svg.as_bytes()).unwrap();
    assert!(!compiled.is_fast_animated(), "fill='none' + fill-opacity must fall back to Tier 2");
    let px = pixel_rgba(&compiled, 2.0, 40, 40, 20, 20);
    assert_eq!(px.r(), 255);
    assert!((px.a() as i32 - 77).abs() <= 2, "expected ~0.3 alpha (77), got {}", px.a());
}

#[test]
fn test_paced_path_morph_distance() {
    // Seg 1 moves (0,10)->(10,10) [dist 10]; seg 2 moves (10,10)->(10,40) [dist 30].
    // Total distance = 40; at t = 0.5 (half of dur=4s -> 2s), target = 20 -> 1/3 along seg 2 -> x=10, y=20.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <path id="p" d="M 0 0 L 0 10">
            <animate attributeName="d" values="M 0 0 L 0 10; M 0 0 L 10 10; M 0 0 L 10 40" calcMode="paced" dur="4s" fill="freeze"/>
        </path>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).unwrap();
    let ov2 = anim.evaluate_overrides(2.0);
    assert_eq!(find_ov_attr(&anim, &ov2, "p", "d"), "M 0 0 L 10 20");
}

#[test]
fn test_motion_multi_contour_jumps_cleanly() {
    // Disconnected two-contour path: [0,10] along y=0, then jump to [100,110] along y=100.
    // Total length = 20; midpoint (t=1.0s of 2s) is the contour boundary.
    // Sampling across the jump must stay strictly on contour 0 or contour 1 (never blended in the gap).
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
        <rect id="m" x="0" y="0" width="4" height="4">
            <animateMotion path="M 0 0 L 10 0 M 100 100 L 110 100" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile multi-contour motion");
    assert_eq!(anim.motion_tracks[0].contour_luts.len(), 2);

    // Just before jump (t = 0.998s -> frac = 0.499 -> rem = 9.98 on contour 0): y must be 0.
    let ov_before = anim.evaluate_overrides(0.998);
    assert_eq!(
        find_ov_attr(&anim, &ov_before, "m", "transform"),
        "translate(9.98, 0)"
    );
    // Exact boundary (t = 1.0s -> frac = 0.5 -> contour 1 start): jumps cleanly to (100, 100).
    let ov_at = anim.evaluate_overrides(1.0);
    assert_eq!(
        find_ov_attr(&anim, &ov_at, "m", "transform"),
        "translate(100, 100)"
    );
    // Just after jump (t = 1.002s -> frac = 0.501 -> rem = 0.02 on contour 1): y must be 100.
    let ov_after = anim.evaluate_overrides(1.002);
    assert_eq!(
        find_ov_attr(&anim, &ov_after, "m", "transform"),
        "translate(100.02, 100)"
    );
    // End of contour 1.
    let ov_end = anim.evaluate_overrides(2.0);
    assert_eq!(
        find_ov_attr(&anim, &ov_end, "m", "transform"),
        "translate(110, 100)"
    );
}

#[test]
fn test_scale_by_only_discrete_mode() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect id="s" x="0" y="0" width="10" height="10" fill="#ff0000">
            <animateTransform attributeName="transform" type="scale" by="2" calcMode="discrete" dur="2s" repeatCount="2" accumulate="sum" fill="freeze"/>
        </rect>
    </svg>"##;
    let anim = AnimatedSvg::from_bytes(svg.as_bytes()).expect("compile discrete scale by");
    // First half of iter 0: identity scale(1, 1).
    let ov0 = anim.evaluate_overrides(0.4);
    assert_eq!(find_ov_attr(&anim, &ov0, "s", "transform"), "scale(1, 1)");
    // Second half of iter 0: identity + by = scale(3, 3).
    let ov1 = anim.evaluate_overrides(1.5);
    assert_eq!(find_ov_attr(&anim, &ov1, "s", "transform"), "scale(3, 3)");
    // First half of iter 1 with accumulate="sum": scale(1, 1) + by(2, 2) = scale(3, 3).
    let ov2 = anim.evaluate_overrides(2.4);
    assert_eq!(find_ov_attr(&anim, &ov2, "s", "transform"), "scale(3, 3)");
    // Frozen end of iter 1: scale(3, 3) + by(2, 2) = scale(5, 5).
    let ov_end = anim.evaluate_overrides(5.0);
    assert_eq!(find_ov_attr(&anim, &ov_end, "s", "transform"), "scale(5, 5)");
}
