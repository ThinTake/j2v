pub mod asset_fonts;
pub mod assets;
pub mod annotate;
pub mod auto_size;
pub mod background;
pub mod borders;
pub mod bounds_bake;
pub mod callout_node;
pub mod camera_node;
pub mod captions_node;
pub mod chart_node;
pub mod clip_path;
pub mod code_morph;
pub mod code_node;
pub mod compare_node;
pub mod context;
pub mod counter_node;
pub mod cursor_node;
pub mod diagram_node;
pub mod filmstrip;
pub mod filters;
pub mod fonts;
pub mod form_controls;
pub mod gradient;
#[cfg(feature = "gpu-vulkan")]
pub mod gpu_vk;
pub mod icon_node;
pub mod icon_sheet;
pub mod image_export;
pub mod image_node;
pub mod inspect;
pub mod layout_audit;
pub mod layout_bridge;
pub mod lottie_node;
pub mod mask;
pub mod motion_path;
pub mod math_node;
pub mod math_plugin;
pub mod overflow;
pub mod painter;
pub mod parallel;
pub mod particles_node;
pub mod presenter_node;
pub mod progress_node;
pub mod qrcode_node;
pub mod renderer;
pub mod shapes;
pub mod svg;
pub mod svg_smil;
mod svg_filter;
pub mod svg_export;
pub mod shader_node;
pub mod shader_pipeline;
pub mod table_node;
pub mod target;
pub mod terminal_node;
pub mod text;
pub mod three_d_node;
pub mod three_d_plugin;
pub mod ticker_node;
pub mod transition_blend;
pub mod video;
pub mod waveform_node;
pub mod yuv;

pub use assets::ImageCache;
pub use bounds_bake::{
    bake_resolved_project_with_layout, bake_resolved_project_with_layout_up_to,
    check_layout_el_cycles, project_needs_layout_for_bake, RenderBakeLayout,
};
pub use shader_node::render_shader_node;
pub use shader_pipeline::ShaderCache;
pub use callout_node::{callout_geometry, render_callout_node};
pub use camera_node::CameraAttrs;
pub use chart_node::{render_chart_node, render_kpi_node};
pub use clip_path::parse_clip_path;
pub use code_node::render_code_node;
pub use compare_node::{compare_gutter, compare_position, compare_vertical, render_compare_chrome};
pub use context::{
    RenderContext, RenderSurfaceMode, MAX_IMAGE_EXPORT_DIMENSION, MAX_IMAGE_EXPORT_PIXELS,
};
pub use image_export::{
    render_image_jobs, resolve_image_at_selector, FrameInspectInfo, ImageRenderOptions,
    RenderedImageOutput,
};
pub use captions_node::{
    active_cues, bound_words_to_caption_words, extract_vtt_words, inline_cues_to_runtime,
    load_file_cues, parse_captions, parse_srt, parse_timestamp, parse_vtt, render_captions_node,
    resolve_cues, retime_cues_with_words, words_to_cues, CaptionWord, Cue,
};
pub use counter_node::{evaluate_counter_value, format_counter_number, render_counter_node};
pub use waveform_node::{
    pcm_envelope, render_waveform_node, synthetic_frequencies, waveform_mode, waveform_values,
};
pub use cursor_node::{
    cursor_hotspot, cursor_svg_source, evaluate_cursor, evaluate_cursor_with_bounds,
    recolor_cursor_svg, render_cursor_node, EvaluatedCursor,
};
pub use diagram_node::{compute_diagram_layout, render_diagram_node, DiagramLayout};
pub use filmstrip::{compose_contact_sheet, default_strip_columns, StripFrameItem, StripLabelStyle, StripOptions};
pub use fonts::FontRegistry;
pub use form_controls::{
    attr_truthy, meter_fill_ratio, render_input_node, render_meter_node, render_select_node,
    render_textarea_node, MeterSpec,
};
pub use fonts::SharedFontRegistry;
pub use inspect::{collect_frame_inspect_info, render_inspect_overlay, FrameInspectReport, NodeInspectInfo};
pub use layout_bridge::SceneLayoutCache;
pub use lottie_node::{render_lottie_node, LottieCache};
pub use mask::render_mask;
pub use math_node::{render_math_node, MathCache};
pub use math_plugin::{get_math_plugin, is_math_plugin_available, MathPlugin};
pub use overflow::{check_project_overflows, check_scene_overflows, OVERFLOW_TOLERANCE};
pub use parallel::{
    render_frames_parallel, FramePixelFormat, ParallelRenderOptions, RenderResources,
};
pub use particles_node::{
    compute_particles, render_particles_node, Mulberry32, Particle, ParticleEmission, ParticleShape,
    ResolvedParticlesOpts,
};
pub use presenter_node::{evaluate_presenter, render_presenter_node};
pub use progress_node::{evaluate_progress_ratio, render_progress_node};
pub use qrcode_node::{render_qr_node, QrMatrix, QrMatrixCache};
pub use renderer::{render_overlays_into, render_project_frame};
pub use svg::{
    is_paint_only_svg_anim_attr, is_svg_source, parse_svg, parse_svg_anim, parse_svg_str,
    render_usvg_tree, render_usvg_tree_anim, render_usvg_tree_in_box,
    render_usvg_tree_in_box_anim, SvgAnim, SvgCache, MAX_SVG_CACHE_ENTRIES,
    MAX_SVG_CONTENT_ENTRIES,
};
pub use svg_export::{
    render_svg_to_png, SvgExportError, SvgPngOptions, SvgPngResult, MAX_SVG_EXPORT_DIMENSION,
    MAX_SVG_EXPORT_PIXELS,
};
pub use icon_node::{drain_render_issues, icon_natural_size, icon_size, render_icon};
pub use icon_sheet::{render_icon_sheet, IconSheetItem, IconSheetOptions};
pub use shapes::parse_box_shadows;
pub use shader_node::{
    resolve_shader_file_path, shader_clock_uniforms, validate_image_jobs_shaders,
    validate_project_shaders, ShaderClockUniforms, ShaderDiagnostic, ShaderErrorCollector,
};
pub use table_node::{
    is_table_internal_tag, is_table_tag, layout_table, measure_table, render_table_node,
    sanitize_content, TABLE_TAGS,
};
pub use terminal_node::{
    compile_script, measure_terminal_node, parse_cast_events, render_terminal_node, CustomVt,
    VtCell,
};
pub use text::ParagraphCache;
pub use three_d_node::{measure_three_d_node, render_three_d_node};
pub use three_d_plugin::{
    clear_three_d_cache, get_three_d_plugin, take_three_d_render_nanos, ThreeDPlugin,
};
pub use ticker_node::{render_ticker_node, ticker_items, ticker_offset, ticker_period};
pub use video::{
    build_decode_prefix_args, HwAccelMode, VideoCache, VideoDecodeOptions, VideoDecodeStats,
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use skia_safe::Rect;
    use crate::chart_node::{render_chart_node, render_kpi_node};
    use crate::code_node::render_code_node;
    use crate::context::RenderContext;
    use crate::fonts::FontRegistry;
    use crate::lottie_node::{render_lottie_node, LottieCache};
    use crate::qrcode_node::QrMatrixCache;
    use crate::{ImageCache, SvgCache, VideoCache};
    use j2v_timeline::query::ActiveNodeState;

    #[test]
    fn test_render_code_node() {
        let mut ctx = RenderContext::new(400, 300).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let rect = Rect::from_wh(380.0, 260.0);
        let mut attrs = HashMap::new();
        attrs.insert("language".to_string(), serde_json::json!("rust"));
        attrs.insert("title".to_string(), serde_json::json!("main.rs"));
        let code = "fn main() {\n    println!(\"Hello J2V!\");\n}";
        render_code_node(canvas, rect, code, &attrs, None, &font_reg, None, Some(&ctx.paragraph_cache));
    }

    #[test]
    fn test_render_chart_and_kpi_nodes() {
        let mut ctx = RenderContext::new(600, 400).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let rect = Rect::from_wh(560.0, 360.0);

        let mut attrs = HashMap::new();
        attrs.insert("type".to_string(), serde_json::json!("bar"));
        attrs.insert("data".to_string(), serde_json::json!([
            {"label": "Q1", "value": 120.0},
            {"label": "Q2", "value": 185.0},
            {"label": "Q3", "value": 240.0}
        ]));

        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "chart"}"#).unwrap();
        let dummy_resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "chart".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let active_state = ActiveNodeState {
            node: &dummy_resolved,
            local_time: 2.0,
            progress: 0.4,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        render_chart_node(canvas, rect, &attrs, None, &active_state, &font_reg, Some(&ctx.paragraph_cache));

        let mut kpi_attrs = HashMap::new();
        kpi_attrs.insert("value".to_string(), serde_json::json!("$1.2M"));
        kpi_attrs.insert("label".to_string(), serde_json::json!("TOTAL VOLUME"));
        kpi_attrs.insert("trend".to_string(), serde_json::json!("+32%"));
        render_kpi_node(canvas, rect, &kpi_attrs, None, &active_state, &font_reg, Some(&ctx.paragraph_cache));
    }

    #[test]
    fn test_render_lottie_node() {
        let mut ctx = RenderContext::new(400, 400).unwrap();
        let canvas = ctx.surface.canvas();
        let rect = Rect::from_wh(300.0, 300.0);
        let lottie_cache = LottieCache::new();

        let lottie_json = r#"{
            "v": "5.5.7",
            "fr": 30,
            "ip": 0,
            "op": 30,
            "w": 100,
            "h": 100,
            "nm": "test",
            "ddd": 0,
            "assets": [],
            "layers": []
        }"#;

        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "lottie"}"#).unwrap();
        let dummy_resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "lottie".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let active_state = ActiveNodeState {
            node: &dummy_resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        render_lottie_node(
            canvas,
            rect,
            &HashMap::new(),
            Some(lottie_json),
            None,
            &active_state,
            &lottie_cache,
        );
    }

    #[test]
    fn test_multiline_alignment_rtl_formatting() {
        use crate::text::{create_paragraph, TextRenderParams};
        use skia_safe::Color4f;

        let font_reg = FontRegistry::new();

        // 1. Multi-line & rich HTML span formatting
        let text = "First line with <b>bold</b> and <span color=\"#38bdf8\"><i>cyan italic</i></span>\nSecond line with <u>underline</u> and <s>strikethrough</s>";
        let params = TextRenderParams {
            text,
            font_family: "Google Sans",
            font_size: 24.0,
            font_weight: 400,
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(1.4),
            letter_spacing: Some(0.5),
            direction: Some(j2v_types::style::Direction::Ltr),
            ..Default::default()
        };
        let para = create_paragraph(&params, &font_reg, 500.0);
        assert!(para.height() > 30.0);

        // 2. RTL text (Arabic / Hebrew) with right alignment
        let rtl_text = "مرحبا بكم في محرك الفيديو السريع J2V";
        let rtl_params = TextRenderParams {
            text: rtl_text,
            font_family: "Google Sans",
            font_size: 28.0,
            font_weight: 700,
            color: Color4f::new(0.2, 0.9, 0.6, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Right,
            direction: Some(j2v_types::style::Direction::Rtl),
            ..Default::default()
        };
        let rtl_para = create_paragraph(&rtl_params, &font_reg, 600.0);
        assert!(rtl_para.height() > 20.0);

        // 3. Centered alignment
        let center_params = TextRenderParams {
            text: "Centered headline text",
            text_align: skia_safe::textlayout::TextAlign::Center,
            ..rtl_params
        };
        let center_para = create_paragraph(&center_params, &font_reg, 400.0);
        assert!(center_para.height() > 20.0);
    }

    #[test]
    fn test_phase1_visual_fx() {
        use crate::filters::{parse_filter_chain, to_skia_blend_mode};
        use crate::shapes::{parse_box_shadows, render_box_decoration, BoxStyle};
        use crate::text::{create_paragraph, TextRenderParams};
        use skia_safe::Rect;

        let mut ctx = RenderContext::new(400, 300).unwrap();
        let canvas = ctx.surface.canvas();

        // 1. Test backdrop filter and element filters
        let bf = parse_filter_chain("blur(20px)");
        assert!(bf.is_some());

        let chained_filter = parse_filter_chain(
            "blur(5px) brightness(1.2) contrast(1.1) grayscale(0.5) invert(0.2) saturate(1.5) sepia(0.3) hue-rotate(90deg) drop-shadow(0 10px 20px rgba(0,0,0,0.5))"
        );
        assert!(chained_filter.is_some());

        // 2. Test mix blend mode mapping
        assert_eq!(to_skia_blend_mode(j2v_types::style::MixBlendMode::Screen), skia_safe::BlendMode::Screen);
        assert_eq!(to_skia_blend_mode(j2v_types::style::MixBlendMode::Multiply), skia_safe::BlendMode::Multiply);
        assert_eq!(to_skia_blend_mode(j2v_types::style::MixBlendMode::Overlay), skia_safe::BlendMode::Overlay);

        // 3. Test multiple box shadows with inset
        let shadows = parse_box_shadows("0 0 20px #6366f1, inset 0 0 30px rgba(0,0,0,0.8)");
        assert_eq!(shadows.len(), 2);
        assert!(!shadows[0].inset);
        assert_eq!(shadows[0].blur, 20.0);
        assert!(shadows[1].inset);
        assert_eq!(shadows[1].blur, 30.0);

        // 4. Render box decoration with shadows and gradient
        let rect = Rect::from_wh(200.0, 150.0);
        let grad = crate::gradient::parse_linear_gradient("linear-gradient(90deg, #6366f1, #ec4899)");
        let box_style = BoxStyle {
            bg_color: None,
            bg_gradient: grad,
            border_radius: 16.0,
            border_radii: [16.0; 4],
            border_width: 2.0,
            border_color: Some(skia_safe::Color4f::new(1.0, 1.0, 1.0, 0.3)),
            shadows,
            ..Default::default()
        };
        render_box_decoration(canvas, rect, &box_style);

        // 5. Test backgroundClip: text with gradient shader
        let grad_spec = crate::gradient::parse_linear_gradient("linear-gradient(90deg, #6366f1, #ec4899)").unwrap();
        let shader = crate::gradient::create_gradient_shader(&grad_spec, rect);
        assert!(shader.is_some());

        let font_reg = FontRegistry::new();
        let text_params = TextRenderParams {
            text: "Gradient Text Headline",
            font_family: "Google Sans",
            font_size: 32.0,
            font_weight: 800,
            color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            foreground_shader: shader,
            ..Default::default()
        };
        let para = create_paragraph(&text_params, &font_reg, 400.0);
        assert!(para.height() > 20.0);
    }

    #[test]
    fn test_background_clip_blend_mode_and_box_shadow_spread() {
        use crate::shapes::{compute_inset_rrect, parse_box_shadows, render_box_decoration, BoxStyle};
        use j2v_types::style::{BackgroundClip, MixBlendMode};

        // 1. Box shadow spread parsing
        let shadows = parse_box_shadows("0 10px 20px 5px rgba(0,0,0,0.5), inset 0 0 10px 2px #ff0000");
        assert_eq!(shadows.len(), 2);
        assert_eq!(shadows[0].spread, 5.0);
        assert_eq!(shadows[0].blur, 20.0);
        assert_eq!(shadows[0].dy, 10.0);
        assert!(!shadows[0].inset);
        assert_eq!(shadows[1].spread, 2.0);
        assert!(shadows[1].inset);

        // 2. Inset rrect computation for padding-box and content-box
        let rect = Rect::from_xywh(10.0, 20.0, 200.0, 100.0);
        let border_radii = [16.0; 4];
        let borders = [4.0, 4.0, 4.0, 4.0];
        let padding_rrect = compute_inset_rrect(rect, border_radii, borders);
        assert_eq!(padding_rrect.rect().left, 14.0);
        assert_eq!(padding_rrect.rect().top, 24.0);
        assert_eq!(padding_rrect.rect().right, 206.0);
        assert_eq!(padding_rrect.rect().bottom, 116.0);

        let content_insets = [20.0, 20.0, 20.0, 20.0];
        let content_rrect = compute_inset_rrect(rect, border_radii, content_insets);
        assert_eq!(content_rrect.rect().left, 30.0);
        assert_eq!(content_rrect.rect().top, 40.0);

        // 3. Render box decoration with clip and blend mode
        let mut ctx = RenderContext::new(300, 300).unwrap();
        let canvas = ctx.surface.canvas();
        let grad = crate::gradient::parse_linear_gradient("linear-gradient(90deg, #6366f1, #ec4899)");
        let box_style = BoxStyle {
            bg_color: Some(skia_safe::Color4f::new(1.0, 0.0, 0.0, 1.0)),
            bg_gradient: grad,
            bg_blend_mode: Some(MixBlendMode::Multiply),
            bg_clip: Some(BackgroundClip::PaddingBox),
            padding: [16.0, 16.0, 16.0, 16.0],
            border_width: 8.0,
            border_color: Some(skia_safe::Color4f::new(1.0, 1.0, 1.0, 0.5)),
            shadows,
            ..Default::default()
        };
        render_box_decoration(canvas, rect, &box_style);
    }

    #[test]
    fn test_phase3_transforms_and_3d_depth() {
        use crate::painter::{mat4_to_m44, paint_node};
        use crate::{ImageCache, VideoCache};
        use j2v_types::style::{BackfaceVisibility, Perspective, Style};
        use kurbo::Rect as KurboRect;

        let mut ctx = RenderContext::new(400, 400).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        // 1. Test mat4_to_m44 correctness
        let mat = glam::Mat4::from_translation(glam::Vec3::new(10.0, 20.0, 30.0));
        let m44 = mat4_to_m44(&mat);
        assert_eq!(m44.rc(0, 3), 10.0);
        assert_eq!(m44.rc(1, 3), 20.0);
        assert_eq!(m44.rc(2, 3), 30.0);

        // 2. Render node with 3D rotation, transformOrigin and perspective
        let node_3d = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(Style {
                transform_origin: Some("center bottom".to_string()),
                perspective: Some(Perspective::Length("800px".to_string())),
                transform: Some("rotateX(30deg) rotateY(45deg)".to_string()),
                background_color: Some(j2v_types::values::Color::new(0.4, 0.2, 0.8, 1.0)),
                ..Default::default()
            }),
            ..Default::default()
        };
        let resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: node_3d,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let bounds = KurboRect::new(50.0, 50.0, 250.0, 250.0);
        paint_node(
            canvas,
            &resolved,
            &active,
            bounds,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        // 3. Render node with backfaceVisibility: Hidden flipped past 90 degrees
        let node_backface_hidden = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(Style {
                transform: Some("rotateY(180deg)".to_string()),
                backface_visibility: Some(BackfaceVisibility::Hidden),
                background_color: Some(j2v_types::values::Color::new(1.0, 0.0, 0.0, 1.0)),
                ..Default::default()
            }),
            ..Default::default()
        };
        let resolved_bf = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: node_backface_hidden,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let active_bf = ActiveNodeState {
            node: &resolved_bf,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        paint_node(
            canvas,
            &resolved_bf,
            &active_bf,
            bounds,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
    }

    #[test]
    fn test_wipein_alias_resolves_and_easing_applies() {
        use crate::painter::paint_node;
        use crate::{ImageCache, SvgCache, VideoCache};
        use j2v_types::style::Style;
        use j2v_types::{AnimationIn, Node};
        use kurbo::Rect as KurboRect;

        fn alpha_at(preset: &str, easing: Option<&str>, enter: f32, x: usize) -> u8 {
            let mut ctx = RenderContext::new(200, 200).unwrap();
            let canvas = ctx.surface.canvas();
            let node = Node {
                tag: "div".to_string(),
                style: Some(Style {
                    background_color: Some(j2v_types::values::Color::new(1.0, 0.0, 0.0, 1.0)),
                    ..Default::default()
                }),
                animation_in: Some(AnimationIn {
                    preset: preset.to_string(),
                    duration: "0.6s".to_string(),
                    delay: None,
                    easing: easing.map(|s| s.to_string()),
                    distance: None,
                    speed: None,
                    typing: None,
                    caret: None,
                }),
                ..Default::default()
            };
            let resolved = j2v_timeline::types::ResolvedNode {
                id: None,
                tag: "div".to_string(),
                resolved_start: 0.0,
                resolved_end: 5.0,
                node,
                children: vec![],
                resolved_attr_times: Default::default(),
            };
            let active = ActiveNodeState {
                node: &resolved,
                local_time: 0.15,
                progress: 0.03,
                enter_progress: enter,
                exit_progress: 0.0,
            };
            paint_node(
                canvas,
                &resolved,
                &active,
                KurboRect::new(0.0, 0.0, 200.0, 200.0),
                None,
                None,
                &FontRegistry::new(),
                &ImageCache::new(),
                &VideoCache::new(),
                &crate::lottie_node::LottieCache::new(),
                &SvgCache::new(),
                &crate::qrcode_node::QrMatrixCache::new(),
                None,
                &j2v_audio::AudioCache::new(),
                &crate::math_node::MathCache::new(),
            );
            let info = skia_safe::ImageInfo::new(
                (200, 200),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );
            let mut buf = vec![0u8; 200 * 200 * 4];
            assert!(ctx.surface.read_pixels(&info, &mut buf, 200 * 4, (0, 0)));
            buf[(100 * 200 + x) * 4 + 3]
        }

        // "wipeIn" must clip, not silently fall back to an opacity fade:
        // with easeInOutCubic at enter 0.25 the edge sits at ~31px, so x=40
        // is fully transparent while the revealed sliver is fully opaque.
        // (Linear progress would put the edge at 50px; a fade would leave
        // x=40 partially covered.)
        assert_eq!(alpha_at("wipeIn", Some("easeInOutCubic"), 0.25, 10), 255);
        assert_eq!(alpha_at("wipeIn", Some("easeInOutCubic"), 0.25, 40), 0);
        // Default easing is EaseOut (fast start): at enter 0.4 the edge has
        // passed 100px; linear progress would still be at 80px.
        assert_eq!(alpha_at("wipeInLeft", None, 0.4, 100), 255);
        // Explicit linear easing is honored exactly.
        assert_eq!(alpha_at("wipeInLeft", Some("linear"), 0.4, 100), 0);
        assert_eq!(alpha_at("wipeInLeft", Some("linear"), 0.4, 60), 255);
    }

    #[test]
    fn test_phase4_background_textures_and_patterns() {
        use crate::background::*;
        use crate::painter::paint_node;
        use j2v_types::style::{RepeatAxes, RepeatStyle, Style};
        use kurbo::Rect as KurboRect;
        use crate::{ImageCache, VideoCache};

        // 1. Verify URL extraction
        assert_eq!(
            extract_image_url(Some("url('grid.png')"), None),
            Some("grid.png".to_string())
        );
        assert_eq!(
            extract_image_url(Some("pattern:grid"), None),
            Some("pattern:grid".to_string())
        );

        // 2. Verify Background Repeat resolving
        assert_eq!(
            resolve_background_repeat(Some("no-repeat"), None),
            RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::NoRepeat,
            }
        );
        assert_eq!(
            resolve_background_repeat(None, Some("no-repeat center")),
            RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::NoRepeat,
            }
        );
        assert_eq!(
            resolve_background_repeat(Some("space round"), None),
            RepeatAxes {
                x: RepeatStyle::Space,
                y: RepeatStyle::Round,
            }
        );

        // 3. Verify Background Size & Position calculation
        let (tw, th) = parse_background_size(Some("cover"), 200.0, 100.0, 40.0, 40.0);
        assert_eq!((tw, th), (200.0, 200.0));

        let (tw, th) = parse_background_size(Some("40px 40px"), 200.0, 100.0, 20.0, 20.0);
        assert_eq!((tw, th), (40.0, 40.0));

        let (px, py) = parse_background_position(Some("center"), 200.0, 100.0, 40.0, 40.0);
        assert_eq!((px, py), (80.0, 30.0));

        // 4. Verify Procedural Textures
        let grid_img = create_procedural_texture("pattern:grid").expect("grid pattern creation");
        assert_eq!(grid_img.width(), 40);
        assert_eq!(grid_img.height(), 40);

        let dots_img = create_procedural_texture("pattern:dots").expect("dots pattern creation");
        assert_eq!(dots_img.width(), 24);

        // 5. Render Node with repeating pattern and blend mode
        let mut ctx = RenderContext::new(400, 300).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        let pattern_node = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(Style {
                background_color: Some(j2v_types::values::Color::new(0.1, 0.2, 0.5, 1.0)),
                background_image: Some("pattern:grid".to_string()),
                background_size: Some("40px 40px".to_string()),
                background_repeat: Some("repeat".to_string()),
                background_blend_mode: Some("overlay".to_string()),
                border_radius: Some(j2v_types::values::LengthPercentage::Points(16.0)),
                ..Default::default()
            }),
            ..Default::default()
        };

        let resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: pattern_node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let bounds = KurboRect::new(20.0, 20.0, 380.0, 280.0);
        paint_node(
            canvas,
            &resolved,
            &active,
            bounds,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
    }

    #[test]
    fn test_multi_layer_background_image_blends_onto_surface() {
        use crate::painter::paint_node;
        use kurbo::Rect as KurboRect;

        let mut ctx = RenderContext::new(200, 200).unwrap();
        let canvas = ctx.surface.canvas();
        canvas.clear(skia_safe::Color4f::new(0.0, 0.0, 0.0, 0.0));
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        let node = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(j2v_types::style::Style {
                background_image: Some(
                    "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)"
                        .to_string(),
                ),
                ..Default::default()
            }),
            ..Default::default()
        };
        let resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        paint_node(
            canvas,
            &resolved,
            &active,
            KurboRect::new(0.0, 0.0, 200.0, 200.0),
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        let mut buf = vec![0u8; 200 * 200 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        let i = ((100 * 200 + 100) * 4) as usize;
        let (r, g, b) = (buf[i], buf[i + 1], buf[i + 2]);
        assert!(r > 100 && b > 100, "translucent red over blue should blend purple, got R={r} G={g} B={b}");
    }

    #[test]
    fn test_negative_background_position_tiles_gradient_cleanly() {
        use crate::shapes::{render_box_decoration, BgLayer, BoxStyle};
        let mut ctx = RenderContext::new(100, 40).unwrap();
        let canvas = ctx.surface.canvas();
        canvas.clear(skia_safe::Color4f::new(0.0, 0.0, 0.0, 1.0));
        let grad = crate::gradient::parse_gradient("linear-gradient(90deg, #ff0000 0%, #ff0000 49%, #0000ff 51%, #0000ff 100%)").unwrap();
        let box_style = BoxStyle {
            bg_layers: vec![BgLayer { gradient: Some(grad), ..Default::default() }],
            bg_size: Some("40px 40px".to_string()),
            bg_position: Some("-20px 0px".to_string()),
            ..Default::default()
        };
        render_box_decoration(canvas, skia_safe::Rect::from_wh(100.0, 40.0), &box_style);
        let mut buf = vec![0u8; 100 * 40 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        // Tile starts at x=-20: [-20..20] has blue half at x=10; [20..60] has red half at x=30.
        let p_x10 = ((20 * 100 + 10) * 4) as usize;
        let p_x30 = ((20 * 100 + 30) * 4) as usize;
        assert!(buf[p_x10 + 2] > 200 && buf[p_x10] < 60, "x=10 should be blue, got {:?}", &buf[p_x10..p_x10+4]);
        assert!(buf[p_x30] > 200 && buf[p_x30 + 2] < 60, "x=30 should be red, got {:?}", &buf[p_x30..p_x30+4]);
    }

    #[test]
    fn test_skipped_none_layer_preserves_authored_bg_size_index_and_bg_color_fallback() {
        use crate::shapes::{collect_background_layers, render_box_decoration, BoxStyle};
        let mut style = j2v_types::style::Style::default();
        style.background = Some("#0000ff".to_string());
        style.background_image = Some(
            "none, linear-gradient(90deg, rgba(255,0,0,0.5) 0%, rgba(255,0,0,0.5) 100%)".to_string(),
        );
        style.background_size = Some("100px 40px, 40px 40px".to_string());
        style.background_repeat = Some("no-repeat".to_string());

        let (bg_layers, bg_color) = collect_background_layers(Some(&style), None);
        assert_eq!(bg_layers.len(), 1);
        assert_eq!(bg_layers[0].layer_index, Some(1));
        assert!(bg_color.is_some(), "solid `background` must survive beneath `background-image`");

        let mut ctx = RenderContext::new(100, 40).unwrap();
        let canvas = ctx.surface.canvas();
        canvas.clear(skia_safe::Color4f::new(0.0, 0.0, 0.0, 1.0));
        let box_style = BoxStyle {
            bg_color,
            bg_layers,
            bg_size: style.background_size.clone(),
            ..Default::default()
        };
        render_box_decoration(canvas, skia_safe::Rect::from_wh(100.0, 40.0), &box_style);
        let mut buf = vec![0u8; 100 * 40 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        // Layer 1 has width 40px (not layer 0's 100px): x=20 is purple (red over blue), x=80 is pure blue.
        let p_left = ((20 * 100 + 20) * 4) as usize;
        let p_right = ((20 * 100 + 80) * 4) as usize;
        assert!(buf[p_left] > 100 && buf[p_left + 2] > 100, "x=20 should blend purple, got {:?}", &buf[p_left..p_left+4]);
        assert!(buf[p_right] < 20 && buf[p_right + 2] > 200, "x=80 should remain blue, got {:?}", &buf[p_right..p_right+4]);
    }

    #[test]
    fn test_subpixel_and_nan_gradient_tiles_do_not_oom_or_panic() {
        use crate::shapes::{render_box_decoration, BgLayer, BoxStyle};
        let mut ctx = RenderContext::new(64, 64).unwrap();
        let canvas = ctx.surface.canvas();
        let grad = crate::gradient::parse_gradient("linear-gradient(#ff0000, #0000ff)").unwrap();
        for bad_size in ["0.001px 0.001px", "0px 10px"] {
            let box_style = BoxStyle {
                bg_layers: vec![BgLayer { gradient: Some(grad.clone()), ..Default::default() }],
                bg_size: Some(bad_size.to_string()),
                ..Default::default()
            };
            render_box_decoration(canvas, skia_safe::Rect::from_wh(64.0, 64.0), &box_style);
        }
        render_box_decoration(
            canvas,
            skia_safe::Rect::from_xywh(0.0, 0.0, f32::NAN, 64.0),
            &BoxStyle {
                bg_layers: vec![BgLayer { gradient: Some(grad), ..Default::default() }],
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_svg_vector_rendering_in_node_and_img() {
        use crate::painter::paint_node;
        use kurbo::Rect as KurboRect;

        let mut ctx = RenderContext::new(400, 300).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        // 1. Render inline <svg> node directly
        let svg_xml = r##"<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
            <circle cx="50" cy="50" r="40" fill="#3b82f6" stroke="#1d4ed8" stroke-width="4"/>
            <path d="M 30 50 L 45 65 L 75 35" stroke="#ffffff" stroke-width="6" stroke-linecap="round" fill="none"/>
        </svg>"##;

        let svg_node = j2v_types::Node {
            tag: "svg".to_string(),
            content: Some(svg_xml.to_string()),
            style: Some(j2v_types::style::Style {
                object_fit: Some(j2v_types::style::ObjectFit::Contain),
                ..Default::default()
            }),
            ..Default::default()
        };

        let resolved = j2v_timeline::types::ResolvedNode {
            id: Some("icon_check".to_string()),
            tag: "svg".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: svg_node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let bounds = KurboRect::new(20.0, 20.0, 120.0, 120.0);
        paint_node(
            canvas,
            &resolved,
            &active,
            bounds,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        // 2. Render data URI SVG via <img src="data:image/svg+xml,...">
        let data_uri_node = j2v_types::Node {
            tag: "img".to_string(),
            attrs: {
                let mut map = std::collections::HashMap::new();
                map.insert("src".to_string(), serde_json::Value::String(format!("data:image/svg+xml,{}", svg_xml)));
                map
            },
            ..Default::default()
        };

        let resolved_img = j2v_timeline::types::ResolvedNode {
            id: Some("img_check".to_string()),
            tag: "img".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: data_uri_node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let active_img = ActiveNodeState {
            node: &resolved_img,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let bounds_img = KurboRect::new(150.0, 20.0, 250.0, 120.0);
        paint_node(
            canvas,
            &resolved_img,
            &active_img,
            bounds_img,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
    }

    #[test]
    fn test_phase5_borders_and_blueprints() {
        use j2v_types::style::{BorderStyle, Style};
        use skia_safe::{surfaces, Color4f, RRect, Rect};
        use crate::borders::{parse_border_shorthand, resolve_borders, resolve_outline};

        // 1. Shorthand Parsing
        let (w1, s1, c1) = parse_border_shorthand("2px dashed #38bdf8");
        assert_eq!(w1, Some(2.0));
        assert_eq!(s1, Some(BorderStyle::Dashed));
        assert!(c1.is_some());

        let (w2, s2, c2) = parse_border_shorthand("4px dotted #ec4899");
        assert_eq!(w2, Some(4.0));
        assert_eq!(s2, Some(BorderStyle::Dotted));
        assert!(c2.is_some());

        let (w3, s3, _) = parse_border_shorthand("6px double white");
        assert_eq!(w3, Some(6.0));
        assert_eq!(s3, Some(BorderStyle::Double));

        // 2. Directional Borders resolution
        let mut style = Style::default();
        style.border = Some("1px solid rgba(255,255,255,0.1)".to_string());
        style.border_top = Some("3px dashed #38bdf8".to_string());
        style.border_bottom_width = Some(4.0.into());
        style.border_bottom_style = Some(BorderStyle::Solid);

        let borders = resolve_borders(Some(&style));
        assert!(borders.has_border());
        assert!(!borders.is_uniform());
        assert_eq!(borders.top.width, 3.0);
        assert_eq!(borders.top.style, BorderStyle::Dashed);
        assert_eq!(borders.bottom.width, 4.0);
        assert_eq!(borders.right.width, 1.0);
        assert_eq!(borders.left.width, 1.0);

        // 3. Outlines & Floating framing offset
        style.outline = Some("2px dashed #10b981".to_string());
        style.outline_offset = Some(8.0.into());
        let outline = resolve_outline(Some(&style)).unwrap();
        assert_eq!(outline.width, 2.0);
        assert_eq!(outline.style, BorderStyle::Dashed);
        assert_eq!(outline.offset, 8.0);
        assert!(outline.is_visible());

        // 4. Skia rendering test on raster surface
        let mut surface = surfaces::raster_n32_premul((400, 300)).unwrap();
        let canvas = surface.canvas();

        let rect = Rect::from_wh(300.0, 200.0);
        let radii = [16.0, 16.0, 16.0, 16.0];
        let rrect = RRect::new_rect_xy(rect, 16.0, 16.0);

        // Test rendering uniform dashed border
        let uniform_borders = crate::borders::BorderSides {
            top: crate::borders::BorderSide { width: 2.0, color: Color4f::new(0.2, 0.8, 1.0, 1.0), style: BorderStyle::Dashed },
            right: crate::borders::BorderSide { width: 2.0, color: Color4f::new(0.2, 0.8, 1.0, 1.0), style: BorderStyle::Dashed },
            bottom: crate::borders::BorderSide { width: 2.0, color: Color4f::new(0.2, 0.8, 1.0, 1.0), style: BorderStyle::Dashed },
            left: crate::borders::BorderSide { width: 2.0, color: Color4f::new(0.2, 0.8, 1.0, 1.0), style: BorderStyle::Dashed },
        };
        crate::borders::render_borders(canvas, rect, rrect, &uniform_borders, radii);

        // Test rendering directional blueprint HUD borders
        crate::borders::render_borders(canvas, rect, rrect, &borders, radii);

        // Test rendering outline
        crate::borders::render_outline(canvas, rect, &outline, radii);

        let img = surface.image_snapshot();
        assert_eq!(img.width(), 400);
        assert_eq!(img.height(), 300);
    }

    #[test]
    fn test_hierarchical_animation_inheritance() {
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;
        use crate::renderer::render_project_frame;

        let project_json = r##"{
            "fps": 30,
            "width": 800,
            "height": 600,
            "scenes": [
                {
                    "id": "scene_hierarchical",
                    "duration": "3s",
                    "background": "#000000",
                    "nodes": [
                        {
                            "tag": "div",
                            "id": "card",
                            "animationIn": {
                                "preset": "slideUp",
                                "duration": "1s",
                                "easing": "easeOut",
                                "distance": 100
                            },
                            "style": {
                                "backgroundColor": "#3366cc",
                                "width": "400px",
                                "height": "300px"
                            },
                            "children": [
                                {
                                    "tag": "h1",
                                    "id": "card_title",
                                    "content": "Nested Title",
                                    "style": {
                                        "color": "#ffffff",
                                        "fontSize": "32px"
                                    }
                                }
                            ]
                        }
                    ]
                }
            ]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("Failed to resolve project");
        let mut ctx = RenderContext::new(800, 600).unwrap();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();
        let math_cache = crate::math_node::MathCache::new();

        // Render at t = 0.5s when card is halfway sliding up
        render_project_frame(
            &resolved,
            0.5,
            &mut ctx,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            &j2v_audio::AudioCache::new(),
            &math_cache,
        );

        let mut buf = vec![0u8; 800 * 600 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        // Verify non-empty pixels rendered
        assert!(buf.iter().any(|&b| b > 0));
    }

    #[test]
    fn test_phase6_vector_clipping_and_masking() {
        use j2v_types::style::Style;
        use crate::painter::paint_node;
        use kurbo::Rect as KurboRect;

        // 1. Test clip_path parsing
        let rect = skia_safe::Rect::from_wh(200.0, 200.0);
        assert!(crate::clip_path::parse_clip_path("circle(40% at center)", rect).is_some());
        assert!(crate::clip_path::parse_clip_path("polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)", rect).is_some());
        assert!(crate::clip_path::parse_clip_path("inset(10px 20px round 8px)", rect).is_some());
        assert!(crate::clip_path::parse_clip_path("path('M 0 0 L 100 0 L 50 100 Z')", rect).is_some());

        // 2. Test conic-gradient & sweep-gradient parsing and shader creation
        let conic = crate::gradient::parse_gradient("conic-gradient(from 45deg at center, #ff0000, #00ff00, #0000ff)").unwrap();
        let conic_shader = crate::gradient::create_gradient_shader(&conic, rect);
        assert!(conic_shader.is_some());

        let sweep = crate::gradient::parse_gradient("sweep-gradient(red, yellow, blue)").unwrap();
        let sweep_shader = crate::gradient::create_gradient_shader(&sweep, rect);
        assert!(sweep_shader.is_some());

        // 3. Render a node with clip_path, conic-gradient background, and mask_image
        let mut ctx = RenderContext::new(400, 400).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        let clipped_node = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(Style {
                background: Some("conic-gradient(from 0deg at 50% 50%, #38bdf8, #ec4899, #38bdf8)".to_string()),
                clip_path: Some("circle(45% at 50% 50%)".to_string()),
                mask_image: Some("linear-gradient(to bottom, rgba(0,0,0,1) 0%, rgba(0,0,0,0) 100%)".to_string()),
                ..Default::default()
            }),
            children: vec![
                j2v_types::Node {
                    tag: "h1".to_string(),
                    content: Some("RADAR SWEEP".to_string()),
                    style: Some(Style {
                        color: Some(j2v_types::values::Color::new(1.0, 1.0, 1.0, 1.0)),
                        font_size: Some(j2v_types::values::LengthPercentage::Points(24.0)),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            ],
            ..Default::default()
        };

        let resolved = j2v_timeline::types::ResolvedNode {
            id: Some("radar".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            children: vec![
                j2v_timeline::types::ResolvedNode {
                    id: Some("title".to_string()),
                    tag: "h1".to_string(),
                    resolved_start: 0.0,
                    resolved_end: 5.0,
                    children: Vec::new(),
                    node: clipped_node.children[0].clone(),
                    resolved_attr_times: Default::default(),
                }
            ],
            node: clipped_node,
            resolved_attr_times: Default::default(),
        };

        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let child_active = ActiveNodeState {
            node: &resolved.children[0],
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let mut active_map = std::collections::HashMap::new();
        active_map.insert("radar/title".to_string(), &child_active);

        let mut computed_layout = crate::layout_bridge::ComputedSceneLayout {
            root_bounds: KurboRect::new(0.0, 0.0, 400.0, 400.0),
            node_bounds: std::collections::HashMap::new(),
            abs_node_bounds: std::collections::HashMap::new(),
            inline_runs: std::collections::HashMap::new(),
            inline_block_bounds: std::collections::HashMap::new(),
        };
        computed_layout.node_bounds.insert("radar/title".to_string(), KurboRect::new(20.0, 20.0, 200.0, 60.0));

        let bounds = KurboRect::new(50.0, 50.0, 350.0, 350.0);
        paint_node(
            canvas,
            &resolved,
            &active,
            bounds,
            Some(&computed_layout),
            Some(&active_map),
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        let mut buf = vec![0u8; 400 * 400 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        // Verify non-empty pixels rendered
        assert!(buf.iter().any(|&b| b > 0));
    }

    #[test]
    fn test_phase7_video_styles_and_luma_mattes() {
        use j2v_types::style::{BoxSizing, Isolation, MaskType, Visibility, WordBreak, OverflowWrap, Style};
        use crate::image_node::parse_object_position;
        use crate::text::apply_word_break_strategy;
        use crate::painter::paint_node;
        use kurbo::Rect as KurboRect;

        // 1. Test parse_object_position
        assert_eq!(parse_object_position(None), (0.5, 0.5));
        assert_eq!(parse_object_position(Some("top left")), (0.0, 0.0));
        assert_eq!(parse_object_position(Some("50% 20%")), (0.5, 0.2));
        assert_eq!(parse_object_position(Some("center bottom")), (0.5, 1.0));

        // 2. Test apply_word_break_strategy
        let normal_text = "https://verylongdomainname.com/supercalifragilisticexpialidocious/token";
        let broken = apply_word_break_strategy(normal_text, Some(WordBreak::BreakAll), None);
        assert!(broken.contains('\u{200B}'));

        let html_text = "<b>https://example.com/unbreakabletoken</b>";
        let broken_html = apply_word_break_strategy(html_text, None, Some(OverflowWrap::BreakWord));
        assert!(broken_html.starts_with("<b>"));
        assert!(broken_html.ends_with("</b>"));

        // 3. Render a scene with Phase 7 styles (isolation, maskType, visibility, boxSizing)
        let mut ctx = RenderContext::new(400, 300).unwrap();
        let canvas = ctx.surface.canvas();
        let font_reg = FontRegistry::new();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();

        // Node with isolation, luma mask, and box-sizing
        let parent_node = j2v_types::Node {
            tag: "div".to_string(),
            style: Some(Style {
                box_sizing: Some(BoxSizing::BorderBox),
                isolation: Some(Isolation::Isolate),
                mask_image: Some("linear-gradient(to bottom, white, black)".to_string()),
                mask_type: Some(MaskType::Luminance),
                background_color: Some(j2v_types::values::Color::new(0.2, 0.4, 0.9, 1.0)),
                ..Default::default()
            }),
            children: vec![
                // Hidden child that should be skipped during painting
                j2v_types::Node {
                    tag: "div".to_string(),
                    style: Some(Style {
                        visibility: Some(Visibility::Hidden),
                        background_color: Some(j2v_types::values::Color::new(1.0, 0.0, 0.0, 1.0)),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                // Visible text child with wordBreak
                j2v_types::Node {
                    tag: "p".to_string(),
                    content: Some("BreakingNewsTitleWithoutSpacesAtAllToTestWordBreak".to_string()),
                    style: Some(Style {
                        word_break: Some(WordBreak::BreakAll),
                        overflow_wrap: Some(OverflowWrap::BreakWord),
                        color: Some(j2v_types::values::Color::new(1.0, 1.0, 1.0, 1.0)),
                        font_size: Some(j2v_types::values::LengthPercentage::Points(18.0)),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            ],
            ..Default::default()
        };

        let resolved = j2v_timeline::types::ResolvedNode {
            id: Some("card".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            children: vec![
                j2v_timeline::types::ResolvedNode {
                    id: Some("hidden_child".to_string()),
                    tag: "div".to_string(),
                    resolved_start: 0.0,
                    resolved_end: 5.0,
                    children: Vec::new(),
                    node: parent_node.children[0].clone(),
                    resolved_attr_times: Default::default(),
                },
                j2v_timeline::types::ResolvedNode {
                    id: Some("text_child".to_string()),
                    tag: "p".to_string(),
                    resolved_start: 0.0,
                    resolved_end: 5.0,
                    children: Vec::new(),
                    node: parent_node.children[1].clone(),
                    resolved_attr_times: Default::default(),
                },
            ],
            node: parent_node,
            resolved_attr_times: Default::default(),
        };

        let active = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let bounds = KurboRect::new(20.0, 20.0, 380.0, 280.0);
        paint_node(
            canvas,
            &resolved,
            &active,
            bounds,
            None,
            None,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );

        let mut buf = vec![0u8; 400 * 300 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        assert!(buf.iter().any(|&b| b > 0));
    }

    #[test]
    fn test_relative_units_flow_through_layout_and_render() {
        use crate::render_project_frame;
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;

        let project_json = r##"{
            "meta": { "width": 1000, "height": 500, "fps": 30, "rootFontSize": "20px" },
            "scenes": [{
                "id": "relative",
                "duration": "1s",
                "background": "#000000",
                "nodes": [{
                    "tag": "div",
                    "id": "box",
                    "style": {
                        "width": "50vw",
                        "height": "50vh",
                        "padding": "1em",
                        "fontSize": "2rem",
                        "backgroundColor": "#22cc88"
                    }
                }]
            }]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("resolve project");
        let font_reg = FontRegistry::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> =
            resolved.scenes[0].nodes.iter().collect();
        let layout = crate::layout_bridge::compute_scene_layout(&nodes, 1000.0, 500.0, &font_reg);
        let rect = layout.node_bounds.get("box").expect("box layout");
        // 50vw = 500 content px + 1em (40px) horizontal padding on each side.
        assert!((rect.width() - 580.0).abs() < 1.0, "{rect:?}");
        // 50vh = 250 content px + 40px vertical padding on each side.
        assert!((rect.height() - 330.0).abs() < 1.0, "{rect:?}");

        let mut ctx = RenderContext::new(1000, 500).unwrap();
        let image_cache = ImageCache::new();
        let video_cache = VideoCache::new();
        let lottie_cache = LottieCache::new();
        let svg_cache = SvgCache::new();
        let qr_cache = QrMatrixCache::new();
        let math_cache = crate::math_node::MathCache::new();
        render_project_frame(
            &resolved,
            0.5,
            &mut ctx,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            &j2v_audio::AudioCache::new(),
            &math_cache,
        );

        let mut buf = vec![0u8; 1000 * 500 * 4];
        ctx.extract_pixels(&mut buf).expect("extract pixels");
        let center = (250 * 1000 + 500) * 4;
        assert!(buf[center + 1] > 100, "expected the green relative-unit box to render");
    }

    #[test]
    fn test_tag_default_font_size_drives_relative_lengths() {
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;

        let project_json = r##"{
            "meta": { "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "defaults",
                "duration": "1s",
                "nodes": [
                    {
                        "tag": "h1",
                        "id": "heading",
                        "content": "Heading",
                        "style": { "width": "200px", "height": "1em", "paddingTop": "1em" }
                    },
                    {
                        "tag": "p",
                        "id": "body",
                        "content": "Body",
                        "style": { "width": "200px", "height": "1em", "paddingTop": "1em" }
                    }
                ]
            }]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("resolve project");
        let font_reg = FontRegistry::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> =
            resolved.scenes[0].nodes.iter().collect();
        let layout = crate::layout_bridge::compute_scene_layout(&nodes, 800.0, 600.0, &font_reg);

        // CSS UA sheet: h1 = 2em of root 16px = 32px; p inherits 16px.
        // h1: 32px height + 32px padding; p: 16px height + 16px padding.
        let heading = layout.node_bounds.get("heading").expect("heading layout");
        let body = layout.node_bounds.get("body").expect("body layout");
        assert!((heading.height() - 64.0).abs() < 1.0, "{heading:?}");
        assert!((body.height() - 32.0).abs() < 1.0, "{body:?}");
    }

    #[test]
    fn test_inherited_font_size_drives_layout() {
        use j2v_types::parse_project_json;
        use j2v_timeline::resolve_project;

        let project_json = r##"{
            "meta": { "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "inheritance",
                "duration": "1s",
                "nodes": [{
                    "tag": "div",
                    "style": { "fontSize": "40px", "flexDirection": "column",
                               "alignItems": "flexStart" },
                    "children": [
                        {
                            "tag": "p",
                            "id": "body",
                            "content": "Body",
                            "style": { "width": "200px", "height": "1em",
                                       "paddingTop": "1em" }
                        },
                        {
                            "tag": "h1",
                            "id": "heading",
                            "content": "Heading",
                            "style": { "width": "200px", "height": "1em",
                                       "paddingTop": "1em" }
                        }
                    ]
                }]
            }]
        }"##;

        let project = parse_project_json(project_json).expect("parse project JSON");
        let resolved = resolve_project(&project).expect("resolve project");
        let font_reg = FontRegistry::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> =
            resolved.scenes[0].nodes.iter().collect();
        let layout = crate::layout_bridge::compute_scene_layout(&nodes, 800.0, 600.0, &font_reg);

        // p inherits 40px: 40px height + 40px padding.
        let body = layout.node_bounds.get("body").expect("body layout");
        assert!((body.height() - 80.0).abs() < 1.0, "{body:?}");

        // h1 is 2em of the inherited 40px: 80px height + 80px padding.
        let heading = layout.node_bounds.get("heading").expect("heading layout");
        assert!((heading.height() - 160.0).abs() < 1.0, "{heading:?}");
    }
}






