//! `<icon>` node rendering: all four sets paint, colors differ, layout sizes.

use std::collections::HashMap;

use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo, Rect};

use j2v_render::{icon_natural_size, render_icon, render_icon_sheet, IconSheetItem, IconSheetOptions, SvgCache};

fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, serde_json::Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), serde_json::Value::String(v.to_string())))
        .collect()
}

fn paint(set: &str, name: &str, variant: Option<&str>, color: &str, size: u32) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((size as i32, size as i32)).expect("surface");
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::TRANSPARENT);
    let mut a = attrs(&[("set", set), ("name", name), ("color", color)]);
    if let Some(v) = variant {
        a.insert("variant".to_string(), serde_json::Value::String(v.to_string()));
    }
    let cache = SvgCache::new();
    render_icon(canvas, &a, None, Rect::from_wh(size as f32, size as f32), &cache)
        .expect("render_icon");
    let info = ImageInfo::new(
        (size as i32, size as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (size * 4) as usize, (0, 0)));
    pixels
}

fn alpha_sum(pixels: &[u8]) -> u64 {
    pixels.chunks_exact(4).map(|p| p[3] as u64).sum()
}

#[test]
fn all_four_sets_paint() {
    let cases = [
        ("lucide", "terminal", None),
        ("tabler", "brand-github", Some("outline")),
        ("tabler", "brand-github", Some("filled")),
        ("simple", "github", Some("brand")),
        ("material", "terminal", Some("outlined")),
        ("material", "terminal", Some("rounded")),
        ("material", "terminal", Some("sharp")),
    ];
    let mut seen = Vec::new();
    for (set, name, variant) in cases {
        let px = paint(set, name, variant, "#FFFFFF", 64);
        let sum = alpha_sum(&px);
        assert!(sum > 0, "{set}:{name} painted nothing");
        seen.push(px);
    }
    // Different sets must differ (brand fill vs stroke outline at least).
    assert_ne!(seen[0], seen[3], "lucide vs simple should differ");
}

#[test]
fn color_changes_pixels_and_cache_grows() {
    let cache = SvgCache::new();
    let mut surface = surfaces::raster_n32_premul((64, 64)).expect("surface");
    for color in ["#FF0000", "#00FF00", "#0000FF"] {
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let a = attrs(&[("set", "lucide"), ("name", "heart"), ("color", color)]);
        render_icon(canvas, &a, None, Rect::from_wh(64.0, 64.0), &cache).expect("render");
    }
    assert!(cache.content_len() >= 3, "each color is a distinct parse");
    let red = paint("lucide", "heart", None, "#FF0000", 64);
    let blue = paint("lucide", "heart", None, "#0000FF", 64);
    assert_ne!(red, blue);
}

#[test]
fn unknown_icon_errors() {
    let cache = SvgCache::new();
    let mut surface = surfaces::raster_n32_premul((32, 32)).expect("surface");
    let a = attrs(&[("set", "lucide"), ("name", "definitely-not-an-icon")]);
    let err = render_icon(
        surface.canvas(),
        &a,
        None,
        Rect::from_wh(32.0, 32.0),
        &cache,
    )
    .unwrap_err();
    assert!(err.contains("unknown icon"), "{err}");
}

#[test]
fn natural_size_rules() {
    // No hints -> 24x24.
    assert_eq!(icon_natural_size(&HashMap::new(), None), (24.0, 24.0));
    // attrs.size.
    let mut a = HashMap::new();
    a.insert("size".to_string(), serde_json::json!(48));
    assert_eq!(icon_natural_size(&a, None), (48.0, 48.0));
}

#[test]
fn sheet_renders_valid_png() {
    let items = vec![
        IconSheetItem { set: "lucide".into(), name: "terminal".into(), variant: "outline".into() },
        IconSheetItem { set: "simple".into(), name: "github".into(), variant: "brand".into() },
        IconSheetItem { set: "material".into(), name: "terminal".into(), variant: "rounded".into() },
    ];
    let opts = IconSheetOptions { columns: 3, ..Default::default() };
    let png = render_icon_sheet(&items, &opts, &SvgCache::new()).expect("sheet");
    assert!(png.len() > 1000);
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}
