pub mod assets;
pub mod chart_node;
pub mod code_node;
pub mod context;
pub mod fonts;
pub mod gradient;
pub mod image_node;
pub mod layout_bridge;
pub mod lottie_node;
pub mod painter;
pub mod renderer;
pub mod shapes;
pub mod text;
pub mod video;

pub use assets::ImageCache;
pub use chart_node::{render_chart_node, render_kpi_node};
pub use code_node::render_code_node;
pub use context::{RenderContext, RenderSurfaceMode};
pub use fonts::FontRegistry;
pub use lottie_node::{render_lottie_node, LottieCache};
pub use renderer::render_project_frame;
pub use video::VideoCache;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use skia_safe::Rect;
    use crate::context::RenderContext;
    use crate::fonts::FontRegistry;
    use crate::code_node::render_code_node;
    use crate::chart_node::{render_chart_node, render_kpi_node};
    use crate::lottie_node::{render_lottie_node, LottieCache};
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
        render_code_node(canvas, rect, code, &attrs, None, &font_reg);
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
        };
        let active_state = ActiveNodeState {
            node: &dummy_resolved,
            local_time: 2.0,
            progress: 0.4,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        render_chart_node(canvas, rect, &attrs, None, &active_state, &font_reg);

        let mut kpi_attrs = HashMap::new();
        kpi_attrs.insert("value".to_string(), serde_json::json!("$1.2M"));
        kpi_attrs.insert("label".to_string(), serde_json::json!("TOTAL VOLUME"));
        kpi_attrs.insert("trend".to_string(), serde_json::json!("+32%"));
        render_kpi_node(canvas, rect, &kpi_attrs, None, &active_state, &font_reg);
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
            font_family: "Inter",
            font_size: 24.0,
            font_weight: 400,
            font_style: None,
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(1.4),
            letter_spacing: Some(0.5),
            typing_progress: None,
            direction: Some(j2v_types::style::Direction::Ltr),
            text_decoration: None,
        };
        let para = create_paragraph(&params, &font_reg, 500.0);
        assert!(para.height() > 30.0);

        // 2. RTL text (Arabic / Hebrew) with right alignment
        let rtl_text = "مرحبا بكم في محرك الفيديو السريع J2V";
        let rtl_params = TextRenderParams {
            text: rtl_text,
            font_family: "Inter",
            font_size: 28.0,
            font_weight: 700,
            font_style: None,
            color: Color4f::new(0.2, 0.9, 0.6, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Right,
            line_height: None,
            letter_spacing: None,
            typing_progress: None,
            direction: Some(j2v_types::style::Direction::Rtl),
            text_decoration: None,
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
}
