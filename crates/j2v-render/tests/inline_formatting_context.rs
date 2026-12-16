//! Phase 9B: cross-node Inline Formatting Context — sibling `inline` spans
//! flow (and wrap) inside ONE shared `SkParagraph`, and an `inline-block`
//! child paints at the exact placeholder rect the paragraph reserved.

use std::collections::HashMap;

use j2v_render::layout_bridge::compute_scene_layout;
use j2v_render::text::InlineRunItem;
use j2v_render::FontRegistry;
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use j2v_types::style::{Display, FontStretch, FontWeight, Style, TextDecorationLine};
use j2v_types::values::{Color, LengthPercentage, LengthPercentageAuto};

fn resolved(
    id: &str,
    tag: &str,
    style: Style,
    content: Option<&str>,
    children: Vec<ResolvedNode>,
) -> ResolvedNode {
    ResolvedNode {
        id: Some(id.to_string()),
        tag: tag.to_string(),
        resolved_start: 0.0,
        resolved_end: 5.0,
        node: j2v_types::Node {
            tag: tag.to_string(),
            id: Some(id.to_string()),
            style: Some(style),
            content: content.map(str::to_string),
            ..Default::default()
        },
        children,
        resolved_attr_times: Default::default(),
    }
}

fn span(id: &str, text: &str) -> ResolvedNode {
    resolved(id, "span", Style::default(), Some(text), Vec::new())
}

fn paragraph(children: Vec<ResolvedNode>, width: f32) -> ResolvedNode {
    let mut style = Style::default();
    style.width = Some(LengthPercentageAuto::Points(width));
    style.font_size = Some(LengthPercentage::Points(20.0));
    resolved("p", "p", style, None, children)
}

#[test]
fn three_spans_flow_on_one_line_and_wrap_at_120px() {
    let font_reg = FontRegistry::new();
    let mk = |width: f32| {
        let mut bold = Style::default();
        bold.font_weight = Some(FontWeight::Numeric(700));
        let p = paragraph(
            vec![
                span("s1", "Hello "),
                resolved("s2", "span", bold, Some("bold"), Vec::new()),
                span("s3", " world"),
            ],
            width,
        );
        compute_scene_layout(&[&p], 800.0, 400.0, &font_reg)
    };

    let wide = mk(800.0);
    let run = wide.inline_runs.get("p").expect("IFC run stored for <p>");
    assert_eq!(run.len(), 3);
    let texts: Vec<&str> = run
        .iter()
        .map(|item| match item {
            InlineRunItem::TextSpan { text, .. } => text.as_str(),
            InlineRunItem::InlineBlock { .. } => panic!("expected text spans only"),
        })
        .collect();
    assert_eq!(texts, ["Hello ", "bold", " world"]);

    // The spans are not separate Taffy boxes — they live in one paragraph.
    for id in ["s1", "s2", "s3"] {
        assert!(
            !wide.abs_node_bounds.contains_key(id),
            "{id} must not get its own box in an IFC"
        );
    }

    let wide_h = wide.abs_node_bounds.get("p").expect("p laid out").height();
    let narrow = mk(120.0);
    let narrow_h = narrow.abs_node_bounds.get("p").expect("p laid out").height();
    assert!(
        narrow_h >= wide_h * 1.5,
        "120px container must wrap to a second line: wide {wide_h} vs narrow {narrow_h}"
    );
}

#[test]
fn inline_block_pill_sits_at_exact_placeholder_rect_and_paints() {
    let font_reg = FontRegistry::new();

    let mut pill_style = Style::default();
    pill_style.display = Some(Display::InlineBlock);
    pill_style.width = Some(LengthPercentageAuto::Points(60.0));
    pill_style.height = Some(LengthPercentageAuto::Points(24.0));
    pill_style.background_color = Color::parse("#2563eb");

    let p = paragraph(
        vec![
            span("s1", "Hi "),
            resolved("pill", "span", pill_style, None, Vec::new()),
            span("s2", " there"),
        ],
        400.0,
    );
    let layout = compute_scene_layout(&[&p], 800.0, 400.0, &font_reg);

    let run = layout.inline_runs.get("p").expect("IFC run stored for <p>");
    assert_eq!(run.len(), 3);
    match &run[1] {
        InlineRunItem::InlineBlock {
            node_key,
            width,
            height,
            baseline_offset,
        } => {
            assert_eq!(node_key, "pill");
            assert_eq!(*width, 60.0);
            assert_eq!(*height, 24.0);
            // Empty inline-block: baseline is its bottom edge (CSS).
            assert_eq!(*baseline_offset, 24.0);
        }
        other => panic!("expected inline-block item, got {other:?}"),
    }

    let container = layout.abs_node_bounds.get("p").expect("p laid out");
    let pill = layout
        .inline_block_bounds
        .get("pill")
        .expect("pill placeholder rect stored");
    // Skia rects are f32; the placeholder is exact to sub-pixel rounding.
    assert!((pill.width() - 60.0).abs() < 0.01, "pill width {}", pill.width());
    assert!((pill.height() - 24.0).abs() < 0.01, "pill height {}", pill.height());
    // Exactly the paragraph placeholder, after the "Hi " text run.
    assert!(pill.x0 > container.x0, "pill must start after leading text");
    assert!(pill.x1 < container.x1, "trailing text shares the line");
    assert!(pill.y0 >= container.y0 && pill.y1 <= container.y1 + 0.5);
    assert_eq!(
        layout.abs_node_bounds.get("pill"),
        Some(pill),
        "placeholder rect mirrored into abs_node_bounds"
    );
    let pill_rel = layout.node_bounds.get("pill").expect("relative pill rect");
    assert!((pill_rel.width() - 60.0).abs() < 0.01);
    assert!((pill_rel.x0 - (pill.x0 - container.x0)).abs() < 0.01);
    assert!((pill_rel.y0 - (pill.y0 - container.y0)).abs() < 0.01);

    // Paint: the pill's blue box must land at the placeholder rect.
    let mut ctx = j2v_render::RenderContext::new(800, 400).expect("render context");
    let canvas = ctx.surface.canvas();

    let nodes: Vec<&ResolvedNode> = vec![&p, &p.children[0], &p.children[1], &p.children[2]];
    let keys = ["p", "s1", "pill", "s2"];
    let states: Vec<ActiveNodeState<'_>> = nodes
        .iter()
        .map(|node| ActiveNodeState {
            node,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        })
        .collect();
    let mut active_map: HashMap<String, &ActiveNodeState<'_>> = HashMap::new();
    for (key, state) in keys.iter().zip(states.iter()) {
        active_map.insert(key.to_string(), state);
    }

    let image_cache = j2v_render::ImageCache::new();
    let video_cache = j2v_render::VideoCache::new();
    let lottie_cache = j2v_render::lottie_node::LottieCache::new();
    let svg_cache = j2v_render::svg::SvgCache::new();
    let qr_cache = j2v_render::qrcode_node::QrMatrixCache::new();
    let audio_cache = j2v_audio::AudioCache::new();
    let math_cache = j2v_render::math_node::MathCache::new();
    let paragraph_cache = j2v_render::text::ParagraphCache::new();

    let bounds = layout.node_bounds.get("p").expect("p bounds").clone();
    j2v_render::painter::paint_node(
        canvas,
        &p,
        &states[0],
        bounds,
        Some(&layout),
        Some(&active_map),
        &font_reg,
        &image_cache,
        &video_cache,
        &lottie_cache,
        &svg_cache,
        &qr_cache,
        Some(&paragraph_cache),
        &audio_cache,
        &math_cache,
    );

    let mut buf = vec![0u8; 800 * 400 * 4];
    ctx.extract_pixels(&mut buf).expect("extract pixels");
    let cx = ((pill.x0 + pill.x1) * 0.5) as usize;
    let cy = ((pill.y0 + pill.y1) * 0.5) as usize;
    let idx = (cy * 800 + cx) * 4;
    let (r, g, b) = (buf[idx], buf[idx + 1], buf[idx + 2]);
    assert!(
        r < 100 && (60..=150).contains(&g) && b > 180,
        "pill center pixel should be #2563eb blue, got rgb({r}, {g}, {b}) at ({cx}, {cy})"
    );
}

#[test]
fn ifc_spans_carry_text_fill_stretch_variation_and_decoration_line() {
    // HTML Phase 1 (Part A2): IFC spans forward the same text properties as
    // standalone spans.
    let font_reg = FontRegistry::new();
    let mut styled = Style::default();
    styled.text_decoration_line = Some(TextDecorationLine {
        bits: TextDecorationLine::UNDERLINE | TextDecorationLine::LINE_THROUGH,
    });
    styled.webkit_text_fill_color = Some(Color::new(1.0, 0.0, 0.0, 1.0));
    styled.font_stretch = Some(FontStretch::Percent(75.0));
    styled.font_variation_settings = Some("\"wght\" 700".to_string());
    let p = paragraph(
        vec![resolved("s1", "span", styled, Some("styled"), Vec::new())],
        400.0,
    );
    let layout = compute_scene_layout(&[&p], 800.0, 400.0, &font_reg);
    let run = layout.inline_runs.get("p").expect("IFC run stored");
    match &run[0] {
        InlineRunItem::TextSpan {
            text_decoration_line,
            webkit_text_fill_color,
            font_stretch,
            font_variation_settings,
            ..
        } => {
            assert_eq!(
                text_decoration_line.map(|l| l.bits),
                Some(TextDecorationLine::UNDERLINE | TextDecorationLine::LINE_THROUGH)
            );
            let fill = webkit_text_fill_color.expect("fill forwarded");
            assert!((fill.r - 1.0).abs() < 0.01 && fill.g.abs() < 0.01 && fill.b.abs() < 0.01);
            assert_eq!(*font_stretch, Some(75.0));
            assert_eq!(font_variation_settings.as_deref(), Some("\"wght\" 700"));
        }
        other => panic!("expected text span, got {other:?}"),
    }
}
