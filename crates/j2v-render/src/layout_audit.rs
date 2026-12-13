use std::collections::{HashMap, HashSet};

use kurbo::Rect as KurboRect;
use serde::Serialize;

use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::values::Color;

use crate::fonts::FontRegistry;
use crate::layout_bridge::{get_node_key, SceneLayoutCache};
use crate::text::{create_paragraph, TextRenderParams};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlapIssue {
    pub node_a: String,
    pub node_b: String,
    pub area: f32,
    pub ratio: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextAuditItem {
    pub node_id: String,
    pub line_count: usize,
    pub word_count: usize,
    pub clipped: bool,
    pub wrapped_pill_warning: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastIssue {
    pub node_id: String,
    pub fg: String,
    pub bg: String,
    pub ratio: f32,
    pub threshold: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutAuditReport {
    pub scene_id: String,
    pub timestamp: f64,
    pub canvas: [f32; 2],
    pub occupancy_ratio: f32,
    pub empty_zones: Vec<String>,
    pub overlaps: Vec<OverlapIssue>,
    pub text_metrics: Vec<TextAuditItem>,
    pub contrast_issues: Vec<ContrastIssue>,
}

fn is_ignored_tag(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "narrator" | "audio" | "camera" | "particles" | "presenter" | "cursor" | "script"
    )
}

fn effective_opacity(node: &ResolvedNode) -> f32 {
    let mut op = node
        .node
        .style
        .as_ref()
        .and_then(|s| s.opacity)
        .unwrap_or(1.0);
    if let Some(v) = node.node.attrs.get("opacity") {
        if let Some(n) = v.as_f64() {
            op *= n as f32;
        } else if let Some(s) = v.as_str() {
            if let Ok(n) = s.trim().parse::<f32>() {
                op *= n;
            }
        }
    }
    op.clamp(0.0, 1.0)
}

fn allows_overlap(node: &ResolvedNode) -> bool {
    if node.node.allow_overflow == Some(true) {
        return true;
    }
    for key in ["allowOverlap", "allow_overlap"] {
        if node.node.attrs.get(key).and_then(|v| v.as_bool()) == Some(true) {
            return true;
        }
    }
    false
}

fn is_background_rect(rect: &KurboRect, canvas_area: f64, style: Option<&j2v_types::style::Style>) -> bool {
    if canvas_area <= 0.0 {
        return false;
    }
    let area = rect.width() * rect.height();
    if area < 0.95 * canvas_area {
        return false;
    }
    let z = style.and_then(|s| s.z_index).unwrap_or(0);
    let is_absolute = matches!(
        style.and_then(|s| s.position),
        Some(j2v_types::style::Position::Absolute)
    );
    z <= 0 || is_absolute
}

fn build_parent_maps<'a>(
    nodes: &'a [ResolvedNode],
    parent: Option<String>,
    parent_map: &mut HashMap<String, String>,
    node_map: &mut HashMap<String, &'a ResolvedNode>,
) {
    for n in nodes {
        let key = get_node_key(n);
        node_map.insert(key.clone(), n);
        if let Some(ref p) = parent {
            parent_map.insert(key.clone(), p.clone());
        }
        if !n.children.is_empty() {
            build_parent_maps(&n.children, Some(key), parent_map, node_map);
        }
    }
}

fn is_ancestor(ancestor: &str, descendant: &str, parent_map: &HashMap<String, String>) -> bool {
    let mut cur = parent_map.get(descendant);
    while let Some(p) = cur {
        if p == ancestor {
            return true;
        }
        cur = parent_map.get(p);
    }
    false
}

fn node_text(node: &ResolvedNode) -> &str {
    node.node
        .content
        .as_deref()
        .or_else(|| node.node.attrs.get("text").and_then(|v| v.as_str()))
        .unwrap_or("")
}

fn font_size_px(node: &ResolvedNode) -> f32 {
    let default_size = j2v_types::style::default_font_size_for_tag(&node.tag);
    node.node
        .style
        .as_ref()
        .and_then(|s| s.font_size.clone())
        .map(|v| match v {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => {
                if p > 0.0 && p < 10.0 {
                    // Percent relative to parent; fall back to default for audit.
                    default_size
                } else {
                    p.max(8.0)
                }
            }
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(default_size),
            j2v_types::values::LengthPercentage::Relative(_) => default_size,
        })
        .unwrap_or(default_size)
}

fn has_border_radius(node: &ResolvedNode) -> bool {
    if let Some(s) = node.node.style.as_ref() {
        if s.border_radius.is_some()
            || s.border_top_left_radius.is_some()
            || s.border_top_right_radius.is_some()
            || s.border_bottom_left_radius.is_some()
            || s.border_bottom_right_radius.is_some()
        {
            return true;
        }
    }
    false
}

fn has_padding(node: &ResolvedNode) -> bool {
    if let Some(s) = node.node.style.as_ref() {
        if s.padding.is_some()
            || s.padding_top.is_some()
            || s.padding_right.is_some()
            || s.padding_bottom.is_some()
            || s.padding_left.is_some()
        {
            return true;
        }
    }
    false
}

fn color_to_hex(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(c: Color) -> f32 {
    0.2126 * srgb_to_linear(c.r.clamp(0.0, 1.0))
        + 0.7152 * srgb_to_linear(c.g.clamp(0.0, 1.0))
        + 0.0722 * srgb_to_linear(c.b.clamp(0.0, 1.0))
}

fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

pub fn audit_scene_layout(
    project: &ResolvedProject,
    scene_idx: usize,
    time_secs: f64,
    font_registry: &FontRegistry,
    layout_cache: &SceneLayoutCache,
) -> LayoutAuditReport {
    let canvas_w = project.width as f32;
    let canvas_h = project.height as f32;
    let canvas_area = canvas_w as f64 * canvas_h as f64;

    let Some(scene) = project.scenes.get(scene_idx) else {
        return LayoutAuditReport {
            scene_id: "unknown".to_string(),
            timestamp: time_secs,
            canvas: [canvas_w, canvas_h],
            occupancy_ratio: 0.0,
            empty_zones: Vec::new(),
            overlaps: Vec::new(),
            text_metrics: Vec::new(),
            contrast_issues: Vec::new(),
        };
    };

    // Resolve scene-local vs global time: accept either convention.
    let (scene_local, _global) = if time_secs >= scene.start_time
        && time_secs < scene.start_time + scene.duration
    {
        (time_secs - scene.start_time, time_secs)
    } else if time_secs >= 0.0 && time_secs <= scene.duration {
        (time_secs, scene.start_time + time_secs)
    } else if time_secs < 0.0 {
        (0.0, scene.start_time)
    } else {
        (
            scene.duration.max(0.0),
            scene.start_time + scene.duration.max(0.0),
        )
    };

    let scene_refs: Vec<&ResolvedNode> = scene.nodes.iter().collect();
    let layout = layout_cache.get_or_compute(
        &scene.id,
        &scene_refs,
        canvas_w,
        canvas_h,
        font_registry,
    );

    let mut parent_map: HashMap<String, String> = HashMap::new();
    let mut node_map: HashMap<String, &ResolvedNode> = HashMap::new();
    build_parent_maps(&scene.nodes, None, &mut parent_map, &mut node_map);

    let active = j2v_timeline::query::collect_active_nodes(&scene.nodes, scene_local, project.fps);

    struct Visual<'a> {
        key: String,
        node: &'a ResolvedNode,
        rect: KurboRect,
    }

    let mut visuals: Vec<Visual> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    for st in &active {
        let node = st.node;
        if is_ignored_tag(&node.tag) {
            continue;
        }
        if node.node.style.as_ref().and_then(|s| s.display)
            == Some(j2v_types::style::Display::None)
        {
            continue;
        }
        if effective_opacity(node) <= 0.05 {
            continue;
        }
        let key = get_node_key(node);
        if !seen_keys.insert(key.clone()) {
            continue;
        }
        let Some(rect) = layout.abs_node_bounds.get(&key).copied() else {
            continue;
        };
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            continue;
        }
        visuals.push(Visual { key, node, rect });
    }

    // --- Overlaps ---
    let mut overlaps: Vec<OverlapIssue> = Vec::new();
    for i in 0..visuals.len() {
        for j in (i + 1)..visuals.len() {
            let a = &visuals[i];
            let b = &visuals[j];
            if is_ancestor(&a.key, &b.key, &parent_map)
                || is_ancestor(&b.key, &a.key, &parent_map)
            {
                continue;
            }
            if allows_overlap(a.node) || allows_overlap(b.node) {
                continue;
            }
            if is_background_rect(&a.rect, canvas_area, a.node.node.style.as_ref())
                || is_background_rect(&b.rect, canvas_area, b.node.node.style.as_ref())
            {
                continue;
            }
            let x0 = a.rect.x0.max(b.rect.x0);
            let y0 = a.rect.y0.max(b.rect.y0);
            let x1 = a.rect.x1.min(b.rect.x1);
            let y1 = a.rect.y1.min(b.rect.y1);
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let area = (x1 - x0) * (y1 - y0);
            if area <= 16.0 {
                continue;
            }
            let area_a = a.rect.width() * a.rect.height();
            let area_b = b.rect.width() * b.rect.height();
            let min_area = area_a.min(area_b);
            if min_area <= 0.0 {
                continue;
            }
            let ratio = area / min_area;
            if ratio <= 0.05 {
                continue;
            }
            let name_a = a
                .node
                .id
                .clone()
                .or_else(|| a.node.node.id.clone())
                .unwrap_or_else(|| a.key.clone());
            let name_b = b
                .node
                .id
                .clone()
                .or_else(|| b.node.node.id.clone())
                .unwrap_or_else(|| b.key.clone());
            overlaps.push(OverlapIssue {
                node_a: name_a,
                node_b: name_b,
                area: area as f32,
                ratio: ratio as f32,
            });
        }
    }

    // --- Text metrics ---
    let mut text_metrics: Vec<TextAuditItem> = Vec::new();
    let text_tags = [
        "p", "h1", "h2", "h3", "h4", "h5", "h6", "span", "div", "li", "label", "text",
    ];
    for v in &visuals {
        let tag_lower = v.node.tag.to_ascii_lowercase();
        if !text_tags.contains(&tag_lower.as_str()) {
            continue;
        }
        let text = node_text(v.node);
        if text.trim().is_empty() {
            continue;
        }
        let style = v.node.node.style.as_ref();
        let font_family = style
            .and_then(|s| s.font_family.as_deref())
            .unwrap_or("Google Sans");
        let font_size = font_size_px(v.node);
        let font_weight = style
            .and_then(|s| s.font_weight)
            .map(|w| w.to_u16())
            .unwrap_or_else(|| {
                j2v_types::style::default_font_weight_for_tag(&v.node.tag)
            });
        let width = (v.rect.width() as f32).max(1.0);
        let params = TextRenderParams {
            text,
            font_family,
            font_size,
            font_weight,
            color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            ..Default::default()
        };
        let para = create_paragraph(&params, font_registry, width);
        let line_count = para.line_number();
        let word_count = text.split_whitespace().count();
        let clipped = para.height() > v.rect.height() as f32 + 1.0;
        let wrapped_pill_warning = line_count > 1
            && has_border_radius(v.node)
            && has_padding(v.node)
            && word_count <= 4
            && word_count > 0;
        let node_id = v
            .node
            .id
            .clone()
            .or_else(|| v.node.node.id.clone())
            .unwrap_or_else(|| v.key.clone());
        text_metrics.push(TextAuditItem {
            node_id,
            line_count,
            word_count,
            clipped,
            wrapped_pill_warning,
        });
    }

    // --- Occupancy & dead zones (16x9 bitgrid) ---
    const GRID_COLS: usize = 16;
    const GRID_ROWS: usize = 9;
    let mut grid = vec![false; GRID_COLS * GRID_ROWS];
    let cell_w = canvas_w as f64 / GRID_COLS as f64;
    let cell_h = canvas_h as f64 / GRID_ROWS as f64;
    let mut max_y: f64 = 0.0;
    let mut has_content = false;
    for v in &visuals {
        if is_background_rect(&v.rect, canvas_area, v.node.node.style.as_ref()) {
            continue;
        }
        has_content = true;
        max_y = max_y.max(v.rect.y1);
        let c0 = ((v.rect.x0 / cell_w).floor() as isize).clamp(0, GRID_COLS as isize - 1);
        let c1 = (((v.rect.x1 - 0.01) / cell_w).floor() as isize)
            .clamp(0, GRID_COLS as isize - 1);
        let r0 = ((v.rect.y0 / cell_h).floor() as isize).clamp(0, GRID_ROWS as isize - 1);
        let r1 = (((v.rect.y1 - 0.01) / cell_h).floor() as isize)
            .clamp(0, GRID_ROWS as isize - 1);
        for r in r0..=r1 {
            for c in c0..=c1 {
                grid[r as usize * GRID_COLS + c as usize] = true;
            }
        }
    }
    let filled = grid.iter().filter(|&&b| b).count();
    let occupancy_ratio = filled as f32 / (GRID_COLS * GRID_ROWS) as f32;
    let mut empty_zones: Vec<String> = Vec::new();
    if has_content && max_y < canvas_h as f64 * 0.65 {
        let empty_px = (canvas_h as f64 - max_y).round() as i32;
        let y_line = max_y.round() as i32;
        empty_zones.push(format!("bottom {empty_px}px empty (y > {y_line})"));
    }

    // --- Contrast ---
    let mut contrast_issues: Vec<ContrastIssue> = Vec::new();
    let scene_bg_color: Option<Color> = scene
        .background
        .as_deref()
        .or(Some(project.background.as_str()))
        .and_then(|s| {
            let t = s.trim();
            if t.is_empty() || t.eq_ignore_ascii_case("transparent") {
                return None;
            }
            Color::parse(t)
        })
        .filter(|c| c.a >= 0.99);
    for v in &visuals {
        let tag_lower = v.node.tag.to_ascii_lowercase();
        if !text_tags.contains(&tag_lower.as_str()) {
            continue;
        }
        let text = node_text(v.node);
        if text.trim().is_empty() {
            continue;
        }
        let fg: Color = v
            .node
            .node
            .style
            .as_ref()
            .and_then(|s| s.color)
            .unwrap_or(Color::WHITE);
        if fg.a < 0.99 {
            continue;
        }
        // Walk self + ancestors for nearest opaque backgroundColor.
        let mut bg: Option<Color> = None;
        let mut cur_key: Option<String> = Some(v.key.clone());
        while let Some(k) = cur_key {
            if let Some(n) = node_map.get(&k) {
                if let Some(c) = n.node.style.as_ref().and_then(|s| s.background_color) {
                    if c.a >= 0.99 {
                        bg = Some(c);
                        break;
                    }
                }
            }
            cur_key = parent_map.get(&k).cloned();
        }
        let bg = bg.or(scene_bg_color);
        let Some(bg) = bg else { continue };
        let ratio = contrast_ratio(fg, bg);
        let font_size = font_size_px(v.node);
        let threshold = if font_size >= 24.0 { 3.0 } else { 4.5 };
        if ratio < threshold {
            let node_id = v
                .node
                .id
                .clone()
                .or_else(|| v.node.node.id.clone())
                .unwrap_or_else(|| v.key.clone());
            contrast_issues.push(ContrastIssue {
                node_id,
                fg: color_to_hex(fg),
                bg: color_to_hex(bg),
                ratio,
                threshold,
            });
        }
    }

    LayoutAuditReport {
        scene_id: scene.id.clone(),
        timestamp: time_secs,
        canvas: [canvas_w, canvas_h],
        occupancy_ratio,
        empty_zones,
        overlaps,
        text_metrics,
        contrast_issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_timeline::resolve_project;
    use j2v_types::parse_project_json;

    fn resolve(json: &str) -> j2v_timeline::types::ResolvedProject {
        let proj = parse_project_json(json).expect("parse project");
        resolve_project(&proj).expect("resolve project")
    }

    fn audit_at(json: &str, scene_idx: usize, t: f64) -> LayoutAuditReport {
        let resolved = resolve(json);
        let fonts = FontRegistry::new();
        let cache = SceneLayoutCache::new();
        audit_scene_layout(&resolved, scene_idx, t, &fonts, &cache)
    }

    const OVERLAP_PROJ: &str = r##"{
        "meta": {"width": 1920, "height": 1080, "fps": 30},
        "scenes": [{
            "id": "s1",
            "duration": "5s",
            "background": "#0b0f19",
            "nodes": [
                {"id": "card1", "tag": "div", "style": {"position": "absolute", "left": "100px", "top": "100px", "width": "400px", "height": "300px", "backgroundColor": "#ff0000"}},
                {"id": "card2", "tag": "div", "style": {"position": "absolute", "left": "300px", "top": "200px", "width": "400px", "height": "300px", "backgroundColor": "#00ff00"}}
            ]
        }]
    }"##;

    const OVERLAP_STAGGERED: &str = r##"{
        "meta": {"width": 1920, "height": 1080, "fps": 30},
        "scenes": [{
            "id": "s1",
            "duration": "5s",
            "background": "#0b0f19",
            "nodes": [
                {"id": "card1", "tag": "div", "style": {"position": "absolute", "left": "100px", "top": "100px", "width": "400px", "height": "300px", "backgroundColor": "#ff0000"}},
                {"id": "card2", "tag": "div", "start": "3s", "style": {"position": "absolute", "left": "300px", "top": "200px", "width": "400px", "height": "300px", "backgroundColor": "#00ff00"}}
            ]
        }]
    }"##;

    #[test]
    fn test_overlap_detected_and_time_filtered() {
        let rep = audit_at(OVERLAP_PROJ, 0, 1.0);
        assert_eq!(rep.overlaps.len(), 1, "expected 1 overlap: {rep:?}");
        let o = &rep.overlaps[0];
        let mut pair = vec![o.node_a.as_str(), o.node_b.as_str()];
        pair.sort();
        assert_eq!(pair, vec!["card1", "card2"]);

        let rep_early = audit_at(OVERLAP_STAGGERED, 0, 1.0);
        assert_eq!(
            rep_early.overlaps.len(),
            0,
            "card2 mounts at 3s so no overlap at 1s: {rep_early:?}"
        );

        let rep_late = audit_at(OVERLAP_STAGGERED, 0, 4.0);
        assert_eq!(rep_late.overlaps.len(), 1, "both active at 4s: {rep_late:?}");
    }

    #[test]
    fn test_low_contrast_triggers_issue() {
        let json = r##"{
            "meta": {"width": 1280, "height": 720, "fps": 30},
            "scenes": [{
                "id": "s1",
                "duration": "3s",
                "background": "#000000",
                "nodes": [
                    {"id": "title", "tag": "p", "content": "Hello world", "style": {"color": "#222222", "fontSize": "16px", "position": "absolute", "left": "100px", "top": "100px", "width": "600px", "height": "100px"}}
                ]
            }]
        }"##;
        let rep = audit_at(json, 0, 1.0);
        assert_eq!(rep.contrast_issues.len(), 1, "expected contrast issue: {rep:?}");
        assert_eq!(rep.contrast_issues[0].node_id, "title");
        assert!(rep.contrast_issues[0].ratio < 4.5);
    }

    #[test]
    fn test_wrapped_pill_badge() {
        let json = r##"{
            "meta": {"width": 1280, "height": 720, "fps": 30},
            "scenes": [{
                "id": "s1",
                "duration": "3s",
                "background": "#0b0f19",
                "nodes": [
                    {"id": "badge", "tag": "div", "content": "Hello world", "style": {"color": "#ffffff", "fontSize": "32px", "width": "120px", "borderRadius": "999px", "padding": "8px 16px", "position": "absolute", "left": "100px", "top": "100px", "backgroundColor": "#334155"}}
                ]
            }]
        }"##;
        let rep = audit_at(json, 0, 1.0);
        let item = rep
            .text_metrics
            .iter()
            .find(|m| m.node_id == "badge")
            .expect("badge text metrics missing");
        assert_eq!(item.word_count, 2);
        assert!(item.line_count > 1, "expected wrap, got {item:?}");
        assert!(
            item.wrapped_pill_warning,
            "expected wrapped_pill_warning: {item:?}"
        );
    }
}
