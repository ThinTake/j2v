//! Pixel-level conformance tests for static / motion-frozen image projects.
//!
//! Covers the Phase 4 image-mode matrix: multi-size batch encoding, alpha
//! preservation, HiDPI scaling, settled-state defaults, explicit `at`
//! motion-freeze sampling, bundled templates + `includeOverlays`, and real
//! JPEG quality encoding.

use std::path::Path;

use image::RgbaImage;
use j2v_render::{render_image_jobs, ImageRenderOptions, RenderedImageOutput};
use j2v_template::TemplateLoadStats;
use j2v_types::ImageOutputFormat;
use serde_json::{json, Value};

fn render_images(project: Value) -> (Vec<RenderedImageOutput>, TemplateLoadStats) {
    let (expanded, stats) = j2v_template::expand_project_value_full(project, Path::new("."))
        .expect("expand project templates");
    let raw = serde_json::to_string(&expanded).expect("serialize expanded project");
    let parsed = j2v_types::parse_image_project_json(&raw).expect("parse image project");
    let jobs = parsed.into_single_frame_projects();
    let outputs = render_image_jobs(jobs, &ImageRenderOptions::default(), Path::new("."))
        .expect("render image jobs");
    (outputs, stats)
}

fn decode(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes)
        .expect("decode encoded image")
        .to_rgba8()
}

fn is_red(px: [u8; 4]) -> bool {
    px[0] > 190 && px[1] < 70 && px[2] < 70
}

fn is_green(px: [u8; 4]) -> bool {
    px[1] > 190 && px[0] < 70 && px[2] < 70
}

fn is_magenta(px: [u8; 4]) -> bool {
    px[0] > 190 && px[1] < 70 && px[2] > 190
}

fn is_white(px: [u8; 4]) -> bool {
    px[0] > 190 && px[1] > 190 && px[2] > 190
}

fn bounds_matching(
    img: &RgbaImage,
    x_range: std::ops::Range<u32>,
    y_range: std::ops::Range<u32>,
    pred: impl Fn([u8; 4]) -> bool,
) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut found = false;
    for y in y_range {
        for x in x_range.clone() {
            if pred(img.get_pixel(x, y).0) {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}

fn min_x_matching(
    img: &RgbaImage,
    y_range: std::ops::Range<u32>,
    pred: impl Fn([u8; 4]) -> bool,
) -> Option<u32> {
    let width = img.width();
    bounds_matching(img, 0..width, y_range, pred).map(|(min_x, _, _, _)| min_x)
}

#[test]
fn multi_size_batch_renders_png_webp_jpeg_with_exact_dimensions_and_magic() {
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "Multi-size batch",
            "width": 320,
            "height": 320,
            "background": "#0b1020",
            "format": "png"
        },
        "images": [
            {
                "id": "square",
                "width": 320,
                "height": 320,
                "format": "png",
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "position": "absolute", "left": "0px", "top": "0px",
                            "width": "320px", "height": "320px", "backgroundColor": "#ef4444"
                        }
                    }
                ]
            },
            {
                "id": "banner",
                "width": 400,
                "height": 200,
                "format": "webp",
                "quality": 88,
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "position": "absolute", "left": "0px", "top": "0px",
                            "width": "400px", "height": "200px", "backgroundColor": "#22c55e"
                        }
                    }
                ]
            },
            {
                "id": "thumb",
                "width": 240,
                "height": 120,
                "format": "jpeg",
                "quality": 88,
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "position": "absolute", "left": "0px", "top": "0px",
                            "width": "240px", "height": "120px", "backgroundColor": "#3b82f6"
                        }
                    }
                ]
            }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 3);

    let png = &outputs[0];
    assert_eq!(png.id, "square");
    assert_eq!(png.format, ImageOutputFormat::Png);
    assert_eq!((png.width, png.height), (320, 320));
    assert!(png.bytes.starts_with(b"\x89PNG"), "PNG signature missing");
    assert_eq!(decode(&png.bytes).dimensions(), (320, 320));

    let webp = &outputs[1];
    assert_eq!(webp.id, "banner");
    assert_eq!(webp.format, ImageOutputFormat::Webp);
    assert_eq!((webp.width, webp.height), (400, 200));
    assert!(webp.bytes.len() >= 12);
    assert_eq!(&webp.bytes[0..4], b"RIFF", "WebP RIFF header missing");
    assert_eq!(&webp.bytes[8..12], b"WEBP", "WebP WEBP tag missing");
    assert_eq!(decode(&webp.bytes).dimensions(), (400, 200));

    let jpeg = &outputs[2];
    assert_eq!(jpeg.id, "thumb");
    assert_eq!(jpeg.format, ImageOutputFormat::Jpeg);
    assert_eq!((jpeg.width, jpeg.height), (240, 120));
    assert_eq!(&jpeg.bytes[0..3], &[0xFF, 0xD8, 0xFF], "JPEG SOI missing");
    assert_eq!(decode(&jpeg.bytes).dimensions(), (240, 120));
}

#[test]
fn transparent_background_preserves_alpha_in_png_webp_and_flattens_jpeg() {
    let nodes = json!([
        {
            "tag": "div",
            "style": {
                "position": "absolute", "left": "40px", "top": "30px",
                "width": "60px", "height": "60px", "backgroundColor": "#ff0000"
            }
        }
    ]);
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "Transparent alpha",
            "width": 160,
            "height": 120,
            "background": "transparent",
            "format": "png"
        },
        "images": [
            { "id": "alpha-png", "format": "png", "background": "transparent", "nodes": nodes },
            { "id": "alpha-webp", "format": "webp", "quality": 95, "background": "transparent", "nodes": nodes },
            { "id": "flat-jpeg", "format": "jpeg", "quality": 95, "background": "transparent", "nodes": nodes }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 3);

    for out in &outputs[0..2] {
        let img = decode(&out.bytes);
        let corner = img.get_pixel(2, 2).0;
        assert_eq!(corner[3], 0, "{} corner alpha must be 0", out.id);
        let content = img.get_pixel(70, 60).0;
        assert_eq!(content[3], 255, "{} opaque content alpha must be 255", out.id);
        assert!(content[0] > 190 && content[1] < 60 && content[2] < 60, "{} content should be red, got {:?}", out.id, content);
    }

    let jpeg = decode(&outputs[2].bytes);
    let corner = jpeg.get_pixel(2, 2).0;
    assert_eq!(corner[3], 255);
    assert!(
        corner[0] < 24 && corner[1] < 24 && corner[2] < 24,
        "transparent JPEG corner must flatten onto black, got {:?}",
        corner
    );
    let content = jpeg.get_pixel(70, 60).0;
    assert_eq!(content[3], 255);
    assert!(
        content[0] > 180 && content[1] < 80 && content[2] < 80,
        "JPEG opaque content should stay red, got {:?}",
        content
    );
}

#[test]
fn hidpi_scale_two_doubles_physical_coordinates_and_font_size() {
    let nodes = json!([
        {
            "tag": "div",
            "style": {
                "position": "absolute", "left": "50px", "top": "20px",
                "width": "40px", "height": "30px", "backgroundColor": "#ff0000"
            }
        },
        {
            "tag": "text",
            "content": "Hg",
            "style": {
                "position": "absolute", "left": "50px", "top": "58px",
                "width": "120px", "height": "40px", "fontSize": "24px",
                "fontWeight": 700, "color": "#ffffff"
            }
        }
    ]);
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "HiDPI scale",
            "width": 200,
            "height": 100,
            "background": "#000000",
            "format": "png"
        },
        "images": [
            { "id": "scale-1x", "scale": 1.0, "nodes": nodes },
            { "id": "scale-2x", "scale": 2.0, "nodes": nodes }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 2);

    let one = decode(&outputs[0].bytes);
    let two = decode(&outputs[1].bytes);
    assert_eq!(one.dimensions(), (200, 100));
    assert_eq!(two.dimensions(), (400, 200));
    assert_eq!((outputs[1].width, outputs[1].height), (400, 200));

    let block_one = bounds_matching(&one, 0..200, 0..100, is_red).expect("1x red block");
    let block_two = bounds_matching(&two, 0..400, 0..200, is_red).expect("2x red block");
    assert_eq!(block_one.0, 50);
    assert_eq!(block_one.1, 20);
    assert_eq!(block_two.0, 100);
    assert_eq!(block_two.1, 40);
    assert_eq!(block_two.0, block_one.0 * 2);
    assert_eq!(block_two.1, block_one.1 * 2);
    let w_one = block_one.2 - block_one.0 + 1;
    let h_one = block_one.3 - block_one.1 + 1;
    let w_two = block_two.2 - block_two.0 + 1;
    let h_two = block_two.3 - block_two.1 + 1;
    assert!((w_two as i32 - (w_one * 2) as i32).abs() <= 2, "block width ratio: {w_one} vs {w_two}");
    assert!((h_two as i32 - (h_one * 2) as i32).abs() <= 2, "block height ratio: {h_one} vs {h_two}");

    let text_one = bounds_matching(&one, 0..200, 50..100, is_white).expect("1x text ink");
    let text_two = bounds_matching(&two, 0..400, 100..200, is_white).expect("2x text ink");
    let text_h_one = text_one.3 - text_one.1 + 1;
    let text_h_two = text_two.3 - text_two.1 + 1;
    assert!(
        (text_h_two as i32 - (text_h_one * 2) as i32).abs() <= 3,
        "font ink height should double: {text_h_one}px vs {text_h_two}px"
    );
    assert!(
        (text_two.0 as i32 - (text_one.0 * 2) as i32).abs() <= 3,
        "font x origin should double: {} vs {}",
        text_one.0,
        text_two.0
    );
    assert!((text_two.1 as i32 - (text_one.1 * 2) as i32).abs() <= 4);
}

#[test]
fn settled_default_renders_progress_counter_and_animation_in_at_full_state() {
    let nodes = json!([
        {
            "tag": "progress",
            "attrs": {
                "value": 0.75, "max": 1, "color": "#00ff00",
                "trackColor": "#202020", "thickness": 20, "radius": 0
            },
            "style": {
                "position": "absolute", "left": "0px", "top": "0px",
                "width": "200px", "height": "20px"
            }
        },
        {
            "tag": "counter",
            "attrs": { "from": 0, "to": 100, "rollDuration": "1s", "easing": "linear" },
            "style": {
                "position": "absolute", "left": "0px", "top": "30px",
                "width": "200px", "height": "40px", "fontSize": "28px",
                "fontWeight": 700, "color": "#ffffff"
            }
        },
        {
            "tag": "div",
            "animationIn": { "preset": "fadeIn", "duration": "0.5s" },
            "style": {
                "position": "absolute", "left": "10px", "top": "80px",
                "width": "40px", "height": "15px", "backgroundColor": "#ff0000"
            }
        }
    ]);
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "Settled default",
            "width": 200,
            "height": 100,
            "background": "#000000",
            "format": "png"
        },
        "images": [
            { "id": "settled", "nodes": nodes },
            { "id": "at-100", "at": "100%", "duration": "2s", "fps": 30, "nodes": nodes },
            { "id": "at-0", "at": "0s", "duration": "2s", "fps": 30, "nodes": nodes }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 3);

    let settled = decode(&outputs[0].bytes);
    let at_100 = decode(&outputs[1].bytes);
    let at_0 = decode(&outputs[2].bytes);

    // Progress is 75% filled: x=140 inside fill, x=170 in the dark track.
    let filled = settled.get_pixel(140, 10).0;
    assert!(is_green(filled), "progress fill should cover x=140, got {:?}", filled);
    let unfilled = settled.get_pixel(170, 10).0;
    assert!(
        unfilled[1] < 80 && unfilled[0] < 80 && unfilled[2] < 80,
        "progress track should show at x=170 (25% unfilled), got {:?}",
        unfilled
    );

    // animationIn is stripped: block is fully opaque at its laid-out position.
    let faded = settled.get_pixel(25, 88).0;
    assert!(is_red(faded), "animationIn block must render opaque red, got {:?}", faded);
    assert_eq!(faded[3], 255);

    // Settled frame equals the fully settled at-100% sample, and differs from t=0.
    assert_eq!(
        settled.as_raw(),
        at_100.as_raw(),
        "settled default should match at 100% (counter at 100, full opacity)"
    );
    assert_ne!(
        settled.as_raw(),
        at_0.as_raw(),
        "settled default must differ from at 0s"
    );
}

#[test]
fn explicit_at_freeze_samples_midpoint_for_css_keyframes_and_reactive_expr() {
    let nodes = json!([
        {
            "tag": "div",
            "attrs": { "class": "motion-slide" },
            "style": {
                "position": "absolute", "left": "10px", "top": "10px",
                "width": "30px", "height": "20px", "backgroundColor": "#ff0000"
            }
        },
        {
            "tag": "div",
            "style": {
                "position": "absolute", "left": "10px", "top": "50px",
                "width": "30px", "height": "20px", "backgroundColor": "#00ff00",
                "transform": "={{ `translateX(${progress * 100}px)` }}"
            }
        }
    ]);
    let styles = json!([
        "@keyframes slideX { 0% { transform: translateX(0px); } 100% { transform: translateX(100px); } }",
        ".motion-slide { animation: slideX 2s linear both; }"
    ]);
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "At motion freeze",
            "width": 200,
            "height": 100,
            "background": "#000000",
            "format": "png"
        },
        "styles": styles,
        "images": [
            { "id": "at-0", "at": "0s", "duration": "2s", "fps": 30, "nodes": nodes },
            { "id": "at-50pct", "at": "50%", "duration": "2s", "fps": 30, "nodes": nodes },
            { "id": "at-1s", "at": "1.0s", "duration": "2s", "fps": 30, "nodes": nodes },
            { "id": "at-100", "at": "100%", "duration": "2s", "fps": 30, "nodes": nodes }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 4);

    let at_0 = decode(&outputs[0].bytes);
    let at_50 = decode(&outputs[1].bytes);
    let at_1s = decode(&outputs[2].bytes);
    let at_100 = decode(&outputs[3].bytes);

    let red_0 = min_x_matching(&at_0, 0..40, is_red).expect("red at 0s");
    let red_50 = min_x_matching(&at_50, 0..40, is_red).expect("red at 50%");
    let red_1s = min_x_matching(&at_1s, 0..40, is_red).expect("red at 1.0s");
    let red_100 = min_x_matching(&at_100, 0..40, is_red).expect("red at 100%");

    assert_eq!(red_0, 10, "keyframe block starts at left=10 at 0s");
    assert!((red_50 as i32 - 60).abs() <= 2, "expected midpoint x≈60, got {red_50}");
    assert_eq!(red_50, red_1s, "'50%' and '1.0s' select the same 1s moment");
    assert!(red_100 > 100, "expected near end position, got {red_100}");
    assert!(red_0 < red_50 && red_50 < red_100);

    let green_0 = min_x_matching(&at_0, 40..100, is_green).expect("green at 0s");
    let green_50 = min_x_matching(&at_50, 40..100, is_green).expect("green at 50%");
    let green_100 = min_x_matching(&at_100, 40..100, is_green).expect("green at 100%");
    assert_eq!(green_0, 10);
    assert!((green_50 as i32 - 60).abs() <= 2, "reactive midpoint x≈60, got {green_50}");
    assert!(green_100 > 100, "reactive end position, got {green_100}");
    assert!(green_0 < green_50 && green_50 < green_100);

    assert_eq!(
        at_50.as_raw(),
        at_1s.as_raw(),
        "50% and 1.0s samples must be pixel-identical"
    );
    assert_ne!(at_0.as_raw(), at_50.as_raw());
    assert_ne!(at_50.as_raw(), at_100.as_raw());
}

#[test]
fn bundled_templates_expand_and_include_overlays_is_respected() {
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "Templates and overlays",
            "width": 480,
            "height": 320,
            "background": "#101010",
            "format": "png"
        },
        "overlays": [
            {
                "tag": "div",
                "id": "watermark",
                "style": {
                    "position": "absolute", "right": "0px", "top": "0px",
                    "width": "24px", "height": "24px", "backgroundColor": "#ff00ff"
                }
            }
        ],
        "images": [
            {
                "id": "templated",
                "nodes": [
                    {
                        "tag": "bento-grid",
                        "attrs": { "columns": 2, "gap": "12px" },
                        "style": {
                            "position": "absolute", "left": "16px", "top": "16px",
                            "width": "230px", "height": "140px"
                        },
                        "children": [
                            {
                                "tag": "bento-card",
                                "attrs": { "title": "Users", "accent": "#ff0000" },
                                "children": [
                                    {
                                        "tag": "text",
                                        "content": "42k",
                                        "style": { "fontSize": "28px", "fontWeight": 700, "color": "#ffffff" }
                                    }
                                ]
                            },
                            {
                                "tag": "bento-card",
                                "attrs": { "title": "Latency", "accent": "#00ff00" },
                                "children": [
                                    {
                                        "tag": "text",
                                        "content": "12ms",
                                        "style": { "fontSize": "28px", "fontWeight": 700, "color": "#ffffff" }
                                    }
                                ]
                            }
                        ]
                    },
                    {
                        "tag": "iphone",
                        "attrs": { "width": 150, "height": 280, "time": "9:41" },
                        "style": { "position": "absolute", "left": "280px", "top": "20px" },
                        "children": [
                            {
                                "tag": "div",
                                "slot": "screen",
                                "style": { "width": "126px", "height": "200px", "backgroundColor": "#2563eb" }
                            }
                        ]
                    }
                ]
            },
            {
                "id": "no-overlay",
                "includeOverlays": false,
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "position": "absolute", "left": "0px", "top": "0px",
                            "width": "480px", "height": "320px", "backgroundColor": "#202020"
                        }
                    }
                ]
            }
        ]
    });

    let (outputs, stats) = render_images(project);
    assert_eq!(outputs.len(), 2);
    assert!(
        stats.templates_expanded >= 4,
        "bento-grid + 2 bento-card + iphone should expand, got {}",
        stats.templates_expanded
    );

    let templated = decode(&outputs[0].bytes);
    let overall = bounds_matching(&templated, 0..480, 0..320, is_red)
        .expect("bento accent should paint red pixels");
    assert!(overall.2 > 16 && overall.3 > 16);
    let blue_count = templated
        .pixels()
        .filter(|p| p.0[2] > 180 && p.0[0] < 90 && p.0[1] < 140)
        .count();
    assert!(blue_count > 200, "iphone screen slot should paint blue, got {blue_count} px");
    assert!(
        is_magenta(templated.get_pixel(470, 10).0),
        "first image must paint the magenta watermark overlay"
    );

    let no_overlay = decode(&outputs[1].bytes);
    let corner = no_overlay.get_pixel(470, 10).0;
    assert!(!is_magenta(corner), "includeOverlays:false must omit watermark, got {:?}", corner);
    assert!(corner[0] > 20 && corner[0] < 45 && corner[2] < 45);
}

#[test]
fn jpeg_quality_95_is_larger_than_quality_25_on_detailed_canvas() {
    let nodes = json!([
        {
            "tag": "div",
            "style": {
                "position": "absolute", "left": "20px", "top": "20px",
                "width": "200px", "height": "120px", "borderRadius": "24px",
                "background": "linear-gradient(135deg, #f97316 0%, #6366f1 55%, #22d3ee 100%)"
            }
        },
        {
            "tag": "text",
            "content": "Quality Check",
            "style": {
                "position": "absolute", "left": "32px", "top": "62px",
                "width": "180px", "height": "48px", "fontSize": "24px",
                "fontWeight": 800, "color": "#ffffff"
            }
        }
    ]);
    let project = json!({
        "version": "1.0",
        "meta": {
            "title": "Quality encoding",
            "width": 240,
            "height": 180,
            "background": "linear-gradient(135deg, #0f172a, #1e293b 45%, #f97316)",
            "format": "jpeg"
        },
        "images": [
            { "id": "q95", "format": "jpeg", "quality": 95, "nodes": nodes },
            { "id": "q25", "format": "jpeg", "quality": 25, "nodes": nodes }
        ]
    });

    let (outputs, _stats) = render_images(project);
    assert_eq!(outputs.len(), 2);
    let high = &outputs[0];
    let low = &outputs[1];
    assert_eq!(high.format, ImageOutputFormat::Jpeg);
    assert_eq!(low.format, ImageOutputFormat::Jpeg);
    assert!(high.bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    assert!(low.bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    assert!(
        high.bytes.len() > low.bytes.len(),
        "quality 95 ({}) must exceed quality 25 ({})",
        high.bytes.len(),
        low.bytes.len()
    );
    assert!(
        high.bytes.len() as f64 > low.bytes.len() as f64 * 1.15,
        "quality difference too small: q95={} q25={}",
        high.bytes.len(),
        low.bytes.len()
    );
}
