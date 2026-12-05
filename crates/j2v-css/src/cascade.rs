//! Cascade: apply compiled sheets to the AST at load time.
//!
//! Priority: UA defaults (existing `computed.rs`) < stylesheets (specificity,
//! then source order) < inline `node.style`. This module only fills `None`
//! slots, so inline styles always win. Runs once before timeline evaluation;
//! never per-frame.

use crate::declarations::merge_fill_missing;
use crate::selector::{matches_with_ancestors, node_classes, MatchNode};
use crate::stylesheet::{compile_stylesheets, CompiledSheet, CssDiagnostic};
use j2v_types::node::Node;
use j2v_types::project::Project;
use j2v_types::style::Style;

pub fn apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet) {
    if sheet.is_empty() {
        return;
    }
    let mut ancestors: Vec<Ancestor> = Vec::new();
    for node in nodes {
        apply_to_node(node, sheet, &mut ancestors);
    }
}

/// Compiles `project.styles` and cascades the rules into every scene's
/// nodes in place. Only fills unset (`None`) style slots, so inline node
/// styles always win; applying twice is a no-op. Returns any stylesheet
/// diagnostics for warning surfaces. Runs at load time, never per-frame.
pub fn apply_project_stylesheets(project: &mut Project) -> Vec<CssDiagnostic> {
    let mut diagnostics = Vec::new();

    // 1. User author stylesheets apply first (higher priority than built-ins).
    // Stylesheet/author keyframes are merged into
    // `ResolvedProject.keyframes` by the timeline resolver; keep the author
    // `Project` AST limited to its explicit top-level `keyframes{}` entries.
    if !project.styles.is_empty() {
        let sheet = compile_stylesheets(&project.styles);
        for scene in &mut project.scenes {
            apply_sheets_to_nodes(&mut scene.nodes, &sheet);
        }
        apply_sheets_to_nodes(&mut project.overlays, &sheet);
        diagnostics = sheet.diagnostics;
    }

    // 2. Built-in standard animation library and utility classes (user-agent fallback)
    let builtin_sheet = crate::stylesheet::get_builtin_animation_sheet();
    for scene in &mut project.scenes {
        apply_sheets_to_nodes(&mut scene.nodes, builtin_sheet);
    }
    apply_sheets_to_nodes(&mut project.overlays, builtin_sheet);
    // Built-in keyframes are merged into `ResolvedProject.keyframes` by the
    // timeline resolver. Do not inject them into the author AST, otherwise
    // every project round-trip gains 12 unused keyframe definitions.

    diagnostics
}

struct Ancestor {
    tag: String,
    id: Option<String>,
    classes: Vec<String>,
}

fn apply_to_node(node: &mut Node, sheet: &CompiledSheet, ancestors: &mut Vec<Ancestor>) {
    let classes = node_classes(&node.attrs);
    let match_node = MatchNode {
        tag: &node.tag,
        id: node.id.as_deref(),
        classes: classes.iter().map(|s| s.as_str()).collect(),
    };
    let anc_refs: Vec<MatchNode> = ancestors
        .iter()
        .map(|a| MatchNode {
            tag: &a.tag,
            id: a.id.as_deref(),
            classes: a.classes.iter().map(|s| s.as_str()).collect(),
        })
        .collect();

    // Collect matching rules, sort by (specificity, order), merge low→high.
    // When several selectors of one rule match, the rule applies once with
    // the HIGHEST matching specificity (CSS selector lists take the max).
    let mut matched: Vec<(crate::selector::Specificity, usize, &Style)> = Vec::new();
    for rule in &sheet.rules {
        let mut best: Option<&crate::selector::Specificity> = None;
        for sel in &rule.selectors {
            if matches_with_ancestors(sel, &match_node, &anc_refs) {
                if best.map_or(true, |b| &sel.specificity > b) {
                    best = Some(&sel.specificity);
                }
            }
        }
        if let Some(spec) = best {
            matched.push((spec.clone(), rule.order, &rule.style));
        }
    }
    matched.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    if !matched.is_empty() {
        let mut overlay = Style::default();
        for (_, _, st) in matched {
            // Sheet-on-sheet: later (higher) wins.
            let mut tmp = overlay.clone();
            crate::declarations::merge_overlay(&mut tmp, st);
            overlay = tmp;
        }
        // Sheet-on-inline: only fill missing.
        match node.style.as_mut() {
            Some(existing) => merge_fill_missing(existing, &overlay),
            None => {
                if !overlay.is_empty() {
                    node.style = Some(overlay);
                }
            }
        }
    }

    ancestors.push(Ancestor {
        tag: node.tag.clone(),
        id: node.id.clone(),
        classes,
    });
    for child in &mut node.children {
        apply_to_node(child, sheet, ancestors);
    }
    ancestors.pop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::values::Color;

    fn node_with(tag: &str, id: Option<&str>, class: Option<&str>) -> Node {
        let mut attrs = std::collections::HashMap::new();
        if let Some(c) = class {
            attrs.insert("class".to_string(), serde_json::Value::String(c.to_string()));
        }
        Node {
            tag: tag.to_string(),
            id: id.map(|s| s.to_string()),
            attrs,
            ..Default::default()
        }
    }

    #[test]
    fn selector_list_uses_max_matching_specificity() {
        // `.foo, #hero`: the id selector (1-0-0) must beat the class
        // selector (0-1-0) for node#hero.foo even though it sorts first.
        let sheet = compile_stylesheets(&[
            ".foo, #hero { color: #ff0000; }".to_string(),
            ".foo { color: #00ff00; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 2);
        let mut nodes = vec![node_with("div", Some("hero"), Some("foo"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let color = nodes[0].style.as_ref().and_then(|s| s.color).expect("color applied");
        assert!(
            color.r > 0.9 && color.g < 0.1 && color.b < 0.1,
            "id selector must win, got {:?}",
            color
        );
    }

    #[test]
    fn class_and_tag_selectors_cascade_by_specificity_then_order() {
        let sheet = compile_stylesheets(&[
            "div { color: #0000ff; }".to_string(),
            ".card { color: #00ff00; }".to_string(),
        ]);
        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let color = nodes[0].style.as_ref().and_then(|s| s.color).unwrap();
        assert!(color.g > 0.9 && color.r < 0.1, "class must beat tag, got {:?}", color);
    }

    #[test]
    fn inline_style_always_wins_over_sheets() {
        let sheet = compile_stylesheets(&[".card { color: #ff0000; }".to_string()]);
        let mut node = node_with("div", None, Some("card"));
        node.style = Some(j2v_types::style::Style {
            color: Some(Color::new(0.0, 0.0, 1.0, 1.0)),
            ..Default::default()
        });
        let mut nodes = vec![node];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        assert_eq!(
            nodes[0].style.as_ref().and_then(|s| s.color),
            Some(Color::new(0.0, 0.0, 1.0, 1.0))
        );
    }

    #[test]
    fn test_builtin_utility_classes_apply_without_styles() {
        let mut project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![j2v_types::scene::Scene {
                id: "s1".to_string(),
                duration: Some("3s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![node_with("div", None, Some("animate-spin"))],
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };

        let _ = apply_project_stylesheets(&mut project);
        assert!(project.keyframes.is_empty());
        assert!(crate::stylesheet::get_builtin_animation_sheet()
            .keyframes
            .contains_key("spin"));
        assert!(crate::stylesheet::get_builtin_animation_sheet()
            .keyframes
            .contains_key("bounce"));
        let anim = project.scenes[0].nodes[0]
            .style
            .as_ref()
            .and_then(|s| s.animation.as_deref())
            .expect("animation should be populated");
        assert!(anim.contains("spin") && anim.contains("1s") && anim.contains("linear") && anim.contains("infinite"));
    }
}
