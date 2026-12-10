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
    let tree = compiled.tree_at(2.0, false).expect("tree at 2s");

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
