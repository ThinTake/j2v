use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::style::Overflow;
use j2v_types::validator::{ValidationError, ValidationSeverity};

use crate::fonts::FontRegistry;
use crate::layout_bridge::{get_node_key, SceneLayoutCache, OVERLAYS_LAYOUT_KEY};

/// Epsilon tolerance in pixels to prevent false positives from sub-pixel rounding.
pub const OVERFLOW_TOLERANCE: f64 = 1.0;

#[derive(Clone, Copy, Default)]
struct AncestorOverflowState {
    clips_left: bool,
    clips_right: bool,
    clips_top: bool,
    clips_bottom: bool,

    warned_left: bool,
    warned_right: bool,
    warned_top: bool,
    warned_bottom: bool,

    allow_overflow: bool,
}

#[derive(Clone)]
struct AncestorContainer {
    identifier: String,
    rect: kurbo::Rect,
    clips_left: bool,
    clips_right: bool,
    clips_top: bool,
    clips_bottom: bool,
    warned_left: bool,
    warned_right: bool,
    warned_top: bool,
    warned_bottom: bool,
}

fn is_ignored_tag(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "narrator" | "audio" | "slot" | "script" | "particles" | "camera"
    )
}

fn is_styled_container(node: &ResolvedNode) -> bool {
    if is_ignored_tag(&node.tag) {
        return false;
    }
    if let Some(style) = &node.node.style {
        let has_bg = style.background.is_some()
            || style.background_color.is_some()
            || style.background_image.is_some()
            || style.box_shadow.is_some();

        let has_border = style.border.is_some()
            || style.border_color.is_some()
            || style.border_width.is_some()
            || style.border_top.is_some()
            || style.border_right.is_some()
            || style.border_bottom.is_some()
            || style.border_left.is_some()
            || style.border_top_width.is_some()
            || style.border_right_width.is_some()
            || style.border_bottom_width.is_some()
            || style.border_left_width.is_some()
            || style.border_top_color.is_some()
            || style.border_right_color.is_some()
            || style.border_bottom_color.is_some()
            || style.border_left_color.is_some();

        let has_clip = matches!(
            style.overflow,
            Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll | Overflow::Auto)
        ) || matches!(
            style.overflow_x,
            Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll | Overflow::Auto)
        ) || matches!(
            style.overflow_y,
            Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll | Overflow::Auto)
        );

        has_bg || has_border || has_clip
    } else {
        false
    }
}

fn node_allows_overflow(node: &ResolvedNode) -> bool {
    if node.node.allow_overflow == Some(true) {
        return true;
    }
    if node
        .node
        .attrs
        .get("allowOverflow")
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        return true;
    }
    if node
        .node
        .attrs
        .get("allow_overflow")
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        return true;
    }
    false
}

/// Checks all scenes and overlays in a resolved project for element bounds that
/// overflow the canvas ([0, 0, width, height]).
///
/// Returns non-blocking validation warnings with exact RFC 6902 JSON pointer paths.
pub fn check_project_overflows(
    project: &ResolvedProject,
    font_registry: &FontRegistry,
    layout_cache: &SceneLayoutCache,
) -> Vec<ValidationError> {
    let mut issues = Vec::new();
    let width = project.width as f32;
    let height = project.height as f32;

    for (s_idx, scene) in project.scenes.iter().enumerate() {
        let scene_issues = check_scene_overflows(
            &scene.id,
            Some(s_idx),
            &scene.nodes,
            width,
            height,
            font_registry,
            layout_cache,
        );
        issues.extend(scene_issues);
    }

    if !project.overlays.is_empty() {
        let overlay_issues = check_scene_overflows(
            OVERLAYS_LAYOUT_KEY,
            None,
            &project.overlays,
            width,
            height,
            font_registry,
            layout_cache,
        );
        issues.extend(overlay_issues);
    }

    issues
}

/// Checks a slice of resolved nodes within a scene or overlay layer for canvas boundary overflow.
pub fn check_scene_overflows(
    scene_id: &str,
    scene_index: Option<usize>,
    scene_nodes: &[ResolvedNode],
    width: f32,
    height: f32,
    font_registry: &FontRegistry,
    layout_cache: &SceneLayoutCache,
) -> Vec<ValidationError> {
    if scene_nodes.is_empty() {
        return Vec::new();
    }

    let node_refs: Vec<&ResolvedNode> = scene_nodes.iter().collect();
    let layout = layout_cache.get_or_compute(scene_id, &node_refs, width, height, font_registry);

    let mut issues = Vec::new();
    let root_state = AncestorOverflowState::default();

    for (n_idx, node) in scene_nodes.iter().enumerate() {
        let base_path = match scene_index {
            Some(s_idx) => format!("/scenes/{}/nodes/{}", s_idx, n_idx),
            None => format!("/overlays/{}", n_idx),
        };
        check_node_overflow_recursive(
            node,
            &base_path,
            scene_id,
            scene_index,
            width,
            height,
            &layout.abs_node_bounds,
            root_state,
            None,
            &mut issues,
        );
    }

    issues
}

fn check_node_overflow_recursive(
    node: &ResolvedNode,
    current_path: &str,
    scene_id: &str,
    scene_index: Option<usize>,
    width: f32,
    height: f32,
    abs_bounds: &std::collections::HashMap<String, kurbo::Rect>,
    ancestor_state: AncestorOverflowState,
    ancestor_container: Option<AncestorContainer>,
    issues: &mut Vec<ValidationError>,
) {
    // Hidden nodes (display: none) do not paint and produce no overflow
    if let Some(style) = &node.node.style {
        if style.display == Some(j2v_types::style::Display::None) {
            return;
        }
    }

    let allows_overflow = ancestor_state.allow_overflow || node_allows_overflow(node);
    let mut child_state = ancestor_state;
    child_state.allow_overflow = allows_overflow;

    let node_key = get_node_key(node);
    let identifier = match node.id.as_deref().or_else(|| node.node.id.as_deref()) {
        Some(id) if !id.is_empty() => format!("{}#{}", node.tag, id),
        _ => format!("'{}' node", node.tag),
    };

    let mut child_container = ancestor_container.clone();

    if let Some(rect) = abs_bounds.get(&node_key) {
        let is_visual = !is_ignored_tag(&node.tag) && rect.width() > 0.0 && rect.height() > 0.0;

        if is_visual && !allows_overflow {
            // 1. Check against video canvas boundary (e.g. 1920x1080)
            let mut edges = Vec::new();

            if rect.x0 < -OVERFLOW_TOLERANCE && !ancestor_state.clips_left && !ancestor_state.warned_left {
                let amt = (-rect.x0).round() as i64;
                edges.push(format!("left (overflows by {}px)", amt));
            }
            if rect.y0 < -OVERFLOW_TOLERANCE && !ancestor_state.clips_top && !ancestor_state.warned_top {
                let amt = (-rect.y0).round() as i64;
                edges.push(format!("top (overflows by {}px)", amt));
            }
            if rect.x1 > (width as f64) + OVERFLOW_TOLERANCE && !ancestor_state.clips_right && !ancestor_state.warned_right {
                let amt = (rect.x1 - (width as f64)).round() as i64;
                edges.push(format!("right (overflows by {}px)", amt));
            }
            if rect.y1 > (height as f64) + OVERFLOW_TOLERANCE && !ancestor_state.clips_bottom && !ancestor_state.warned_bottom {
                let amt = (rect.y1 - (height as f64)).round() as i64;
                edges.push(format!("bottom (overflows by {}px)", amt));
            }

            if !edges.is_empty() {
                issues.push(ValidationError {
                    path: current_path.to_string(),
                    message: format!(
                        "Element {} bounds [{:.0}, {:.0}, {:.0}, {:.0}] exceed video boundary ({}x{}) on {}",
                        identifier,
                        rect.x0, rect.y0, rect.x1, rect.y1,
                        width as u32, height as u32,
                        edges.join(", ")
                    ),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(
                        "Adjust position/size, wrap in a container with 'overflow': 'hidden', or set 'allowOverflow': true to allow intentional bleed.".to_string(),
                    ),
                    scene: if scene_id == OVERLAYS_LAYOUT_KEY {
                        None
                    } else {
                        Some(scene_id.to_string())
                    },
                    scene_index,
                    node_id: node.id.clone().or_else(|| node.node.id.clone()),
                    node_tag: Some(node.tag.clone()),
                    file: None,
                });

                // Suppress duplicate warnings on the same edges for descendants
                if rect.x0 < -OVERFLOW_TOLERANCE {
                    child_state.warned_left = true;
                }
                if rect.y0 < -OVERFLOW_TOLERANCE {
                    child_state.warned_top = true;
                }
                if rect.x1 > (width as f64) + OVERFLOW_TOLERANCE {
                    child_state.warned_right = true;
                }
                if rect.y1 > (height as f64) + OVERFLOW_TOLERANCE {
                    child_state.warned_bottom = true;
                }
            }

            // 2. Check against intermediate styled card / stage / container bounds
            if let Some(ref container) = ancestor_container {
                let mut container_edges = Vec::new();

                if rect.x0 < container.rect.x0 - OVERFLOW_TOLERANCE && !container.clips_left && !container.warned_left {
                    let amt = (container.rect.x0 - rect.x0).round() as i64;
                    container_edges.push(format!("left (overflows by {}px)", amt));
                }
                if rect.y0 < container.rect.y0 - OVERFLOW_TOLERANCE && !container.clips_top && !container.warned_top {
                    let amt = (container.rect.y0 - rect.y0).round() as i64;
                    container_edges.push(format!("top (overflows by {}px)", amt));
                }
                if rect.x1 > container.rect.x1 + OVERFLOW_TOLERANCE && !container.clips_right && !container.warned_right {
                    let amt = (rect.x1 - container.rect.x1).round() as i64;
                    container_edges.push(format!("right (overflows by {}px)", amt));
                }
                if rect.y1 > container.rect.y1 + OVERFLOW_TOLERANCE && !container.clips_bottom && !container.warned_bottom {
                    let amt = (rect.y1 - container.rect.y1).round() as i64;
                    container_edges.push(format!("bottom (overflows by {}px)", amt));
                }

                if !container_edges.is_empty() {
                    issues.push(ValidationError {
                        path: current_path.to_string(),
                        message: format!(
                            "Element {} bounds [{:.0}, {:.0}, {:.0}, {:.0}] exceed parent container {} bounds [{:.0}, {:.0}, {:.0}, {:.0}] on {}",
                            identifier,
                            rect.x0, rect.y0, rect.x1, rect.y1,
                            container.identifier,
                            container.rect.x0, container.rect.y0, container.rect.x1, container.rect.y1,
                            container_edges.join(", ")
                        ),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some(
                            "Adjust position/size, expand parent container, wrap in a container with 'overflow': 'hidden', or set 'allowOverflow': true to allow intentional bleed.".to_string(),
                        ),
                        scene: if scene_id == OVERLAYS_LAYOUT_KEY {
                            None
                        } else {
                            Some(scene_id.to_string())
                        },
                        scene_index,
                        node_id: node.id.clone().or_else(|| node.node.id.clone()),
                        node_tag: Some(node.tag.clone()),
                        file: None,
                    });

                    // Suppress duplicate warnings on the same edges for descendants
                    if let Some(ref mut c) = child_container {
                        if rect.x0 < container.rect.x0 - OVERFLOW_TOLERANCE {
                            c.warned_left = true;
                        }
                        if rect.y0 < container.rect.y0 - OVERFLOW_TOLERANCE {
                            c.warned_top = true;
                        }
                        if rect.x1 > container.rect.x1 + OVERFLOW_TOLERANCE {
                            c.warned_right = true;
                        }
                        if rect.y1 > container.rect.y1 + OVERFLOW_TOLERANCE {
                            c.warned_bottom = true;
                        }
                    }
                }
            }
        }

        // Check if this node clips its children (overflow: hidden or clip)
        if let Some(style) = &node.node.style {
            let h_clip = matches!(style.overflow, Some(Overflow::Hidden | Overflow::Clip))
                || matches!(style.overflow_x, Some(Overflow::Hidden | Overflow::Clip));
            let v_clip = matches!(style.overflow, Some(Overflow::Hidden | Overflow::Clip))
                || matches!(style.overflow_y, Some(Overflow::Hidden | Overflow::Clip));

            if h_clip {
                if rect.x0 >= -OVERFLOW_TOLERANCE {
                    child_state.clips_left = true;
                }
                if rect.x1 <= (width as f64) + OVERFLOW_TOLERANCE {
                    child_state.clips_right = true;
                }
            }
            if v_clip {
                if rect.y0 >= -OVERFLOW_TOLERANCE {
                    child_state.clips_top = true;
                }
                if rect.y1 <= (height as f64) + OVERFLOW_TOLERANCE {
                    child_state.clips_bottom = true;
                }
            }
        }
    }

    // Determine the ancestor container context for children:
    // If this node is a styled container and has non-empty bounds, it establishes the container boundary for its children.
    let next_container = if let Some(rect) = abs_bounds.get(&node_key) {
        if is_styled_container(node) && rect.width() > 0.0 && rect.height() > 0.0 {
            let (h_clip, v_clip) = if let Some(style) = &node.node.style {
                let h = matches!(style.overflow, Some(Overflow::Hidden | Overflow::Clip))
                    || matches!(style.overflow_x, Some(Overflow::Hidden | Overflow::Clip));
                let v = matches!(style.overflow, Some(Overflow::Hidden | Overflow::Clip))
                    || matches!(style.overflow_y, Some(Overflow::Hidden | Overflow::Clip));
                (h, v)
            } else {
                (false, false)
            };

            Some(AncestorContainer {
                identifier: identifier.clone(),
                rect: *rect,
                clips_left: h_clip,
                clips_right: h_clip,
                clips_top: v_clip,
                clips_bottom: v_clip,
                warned_left: false,
                warned_right: false,
                warned_top: false,
                warned_bottom: false,
            })
        } else {
            child_container
        }
    } else {
        child_container
    };

    for (c_idx, child) in node.children.iter().enumerate() {
        let child_path = format!("{}/children/{}", current_path, c_idx);
        check_node_overflow_recursive(
            child,
            &child_path,
            scene_id,
            scene_index,
            width,
            height,
            abs_bounds,
            child_state,
            next_container.clone(),
            issues,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::style::Style;
    use j2v_types::values::{Color, LengthPercentageAuto};

    fn make_box_node(id: &str, left: f32, top: f32, width: f32, height: f32) -> ResolvedNode {
        let mut style = Style::default();
        style.position = Some(j2v_types::style::Position::Absolute);
        style.left = Some(LengthPercentageAuto::Points(left));
        style.top = Some(LengthPercentageAuto::Points(top));
        style.width = Some(LengthPercentageAuto::Points(width));
        style.height = Some(LengthPercentageAuto::Points(height));
        style.background_color = Some(Color::new(1.0, 0.0, 0.0, 1.0));

        let node = j2v_types::Node {
            tag: "div".to_string(),
            id: Some(id.to_string()),
            style: Some(style),
            ..Default::default()
        };

        ResolvedNode {
            id: Some(id.to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        }
    }

    #[test]
    fn test_in_bounds_node_produces_no_warning() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let node = make_box_node("box1", 100.0, 100.0, 200.0, 200.0);
        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_right_and_bottom_overflow_warning() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        // 1800 + 300 = 2100 > 1920 (overflows by 180px)
        // 950 + 200 = 1150 > 1080 (overflows by 70px)
        let node = make_box_node("card", 1800.0, 950.0, 300.0, 200.0);
        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert_eq!(w.path, "/scenes/0/nodes/0");
        assert_eq!(w.node_id.as_deref(), Some("card"));
        assert!(w.message.contains("right (overflows by 180px)"));
        assert!(w.message.contains("bottom (overflows by 70px)"));
        assert_eq!(w.severity, ValidationSeverity::Warning);
    }

    #[test]
    fn test_left_and_top_overflow_warning() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let node = make_box_node("card", -50.0, -30.0, 100.0, 100.0);
        let warnings = check_scene_overflows(
            "scene1",
            Some(1),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert_eq!(w.path, "/scenes/1/nodes/0");
        assert!(w.message.contains("left (overflows by 50px)"));
        assert!(w.message.contains("top (overflows by 30px)"));
    }

    #[test]
    fn test_allow_overflow_suppresses_warning() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let mut node = make_box_node("card", 1800.0, 100.0, 300.0, 200.0);
        node.node.allow_overflow = Some(true);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_attrs_allow_overflow_suppresses_warning() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let mut node = make_box_node("glow", -100.0, 100.0, 200.0, 200.0);
        node.node
            .attrs
            .insert("allowOverflow".to_string(), serde_json::Value::Bool(true));

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_overflow_hidden_parent_clips_child() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        // Parent is 500x500 within canvas [100, 100, 600, 600] and clips overflow
        let mut parent = make_box_node("parent", 100.0, 100.0, 500.0, 500.0);
        parent.node.style.as_mut().unwrap().overflow = Some(Overflow::Hidden);

        // Child is 3000px wide, which would overflow 1920 if unclipped
        let child = make_box_node("wide_child", 0.0, 0.0, 3000.0, 100.0);
        parent.children.push(child);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[parent],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_parent_child_deduplication() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        // Parent overflows right
        let mut parent = make_box_node("parent", 1800.0, 100.0, 300.0, 200.0);
        // Child also overflows right inside parent
        let child = make_box_node("child", 50.0, 10.0, 200.0, 50.0);
        parent.children.push(child);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[parent],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        // Only the parent warning is emitted, child duplicate on right edge is suppressed
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].node_id.as_deref(), Some("parent"));
    }

    #[test]
    fn test_ignored_tags_do_not_warn() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let mut node = make_box_node("ambient_particles", -500.0, -500.0, 3000.0, 3000.0);
        node.tag = "particles".to_string();
        node.node.tag = "particles".to_string();

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[node],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_intermediate_card_overflow_detected() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        // Intermediate card #s1-stage (100, 100, 800, 600 -> rect: [100, 100, 900, 700])
        let mut stage = make_box_node("s1-stage", 100.0, 100.0, 800.0, 600.0);
        stage.node.style.as_mut().unwrap().background_color = Some(Color::new(0.1, 0.1, 0.1, 1.0));

        // Child #s1-card-spec inside #s1-stage (starts at 50, 50 relative, height 590 -> abs: top 150, bottom 740)
        // 740 exceeds stage bottom (700) by 40px, but is well within 1080p canvas!
        let card = make_box_node("s1-card-spec", 50.0, 50.0, 400.0, 590.0);
        stage.children.push(card);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[stage],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert_eq!(w.path, "/scenes/0/nodes/0/children/0");
        assert_eq!(w.node_id.as_deref(), Some("s1-card-spec"));
        assert!(w.message.contains("exceed parent container div#s1-stage bounds"));
        assert!(w.message.contains("bottom (overflows by 40px)"));
        assert_eq!(w.severity, ValidationSeverity::Warning);
    }

    #[test]
    fn test_intermediate_card_overflow_with_overflow_hidden_clips() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        // Same stage, but with overflow: hidden
        let mut stage = make_box_node("s1-stage", 100.0, 100.0, 800.0, 600.0);
        stage.node.style.as_mut().unwrap().background_color = Some(Color::new(0.1, 0.1, 0.1, 1.0));
        stage.node.style.as_mut().unwrap().overflow = Some(Overflow::Hidden);

        let card = make_box_node("s1-card-spec", 50.0, 50.0, 400.0, 590.0);
        stage.children.push(card);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[stage],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_intermediate_card_allow_overflow_suppresses() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let mut stage = make_box_node("s1-stage", 100.0, 100.0, 800.0, 600.0);
        stage.node.style.as_mut().unwrap().background_color = Some(Color::new(0.1, 0.1, 0.1, 1.0));

        let mut card = make_box_node("s1-card-spec", 50.0, 50.0, 400.0, 590.0);
        card.node.allow_overflow = Some(true);
        stage.children.push(card);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[stage],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 0);
    }

    #[test]
    fn test_unstyled_wrapper_preserves_ancestor_container() {
        let font_reg = FontRegistry::new();
        let layout_cache = SceneLayoutCache::new();

        let mut stage = make_box_node("s1-stage", 100.0, 100.0, 800.0, 600.0);
        stage.node.style.as_mut().unwrap().background_color = Some(Color::new(0.1, 0.1, 0.1, 1.0));

        // Unstyled wrapper
        let mut wrapper = ResolvedNode {
            id: Some("wrapper".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some("wrapper".to_string()),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let card = make_box_node("s1-card-spec", 50.0, 50.0, 400.0, 590.0);
        wrapper.children.push(card);
        stage.children.push(wrapper);

        let warnings = check_scene_overflows(
            "scene1",
            Some(0),
            &[stage],
            1920.0,
            1080.0,
            &font_reg,
            &layout_cache,
        );

        assert_eq!(warnings.len(), 1);
        let w = &warnings[0];
        assert_eq!(w.node_id.as_deref(), Some("s1-card-spec"));
        assert!(w.message.contains("exceed parent container div#s1-stage bounds"));
        assert!(w.message.contains("bottom (overflows by 40px)"));
    }
}
