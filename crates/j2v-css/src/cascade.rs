//! Cascade: apply compiled sheets to the AST at load time.
//!
//! Priority: UA defaults (existing `computed.rs`) < layered stylesheets
//! < unlayered stylesheets < inline `node.style` < `!important` stylesheet
//! rules. Normal rules only fill `None` slots; `!important` overwrites.
//! Runs once before timeline evaluation; never per-frame.

use crate::dom::{DomArena, DomElement};
use crate::stylesheet::{
    compile_stylesheets_with_context, CompileContext, CompiledSheet, CssDiagnostic,
};
use j2v_types::node::Node;
use j2v_types::project::Project;
use j2v_types::style::Style;
use lightningcss::selector::SelectorList;
use lightningcss::stylesheet::ParserOptions;
use lightningcss::traits::ParseWithOptions;
use parcel_selectors::context::{MatchingContext, MatchingMode, QuirksMode};
use parcel_selectors::matching::matches_selector;

fn seed_root_custom_properties(nodes: &mut [Node], sheet: &CompiledSheet) {
    if sheet.root_custom_properties.is_empty() {
        return;
    }
    for node in nodes.iter_mut() {
        let style = node.style.get_or_insert_with(Style::default);
        for (k, v) in &sheet.root_custom_properties {
            style.custom_properties.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

pub fn apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet) {
    if nodes.is_empty() {
        return;
    }
    if sheet.rules.is_empty() {
        seed_root_custom_properties(nodes, sheet);
        return;
    }

    // Re-parse each stored raw selector once; the parsed selectors borrow
    // `&'s str` from `sheet` for the duration of this call only.
    let mut compiled_selectors: Vec<Vec<(lightningcss::selector::Selector<'_>, u32)>> =
        Vec::with_capacity(sheet.rules.len());
    for rule in &sheet.rules {
        let mut parsed = Vec::with_capacity(rule.selectors.len());
        for sel in &rule.selectors {
            if let Ok(list) = SelectorList::parse_string_with_options(
                &sel.raw,
                ParserOptions::default(),
            ) {
                for parsed_sel in list.0 {
                    parsed.push((parsed_sel, sel.specificity));
                }
            }
            // Parse failures were already diagnosed at compile time; skip.
        }
        compiled_selectors.push(parsed);
    }

    // Pass 1: match every rule against every arena element.
    let arena = DomArena::from_nodes(nodes);
    let mut nth_cache = parcel_selectors::NthIndexCache::default();
    let mut resolved: Vec<Option<(Style, Style)>> = Vec::with_capacity(arena.nodes.len());

    type Matched<'a> = (Option<usize>, u32, usize, &'a Style, &'a Style);

    for idx in 0..arena.nodes.len() {
        let el = DomElement { arena: &arena, index: idx };
        let mut ctx = MatchingContext::new(
            MatchingMode::Normal,
            None,
            Some(&mut nth_cache),
            QuirksMode::NoQuirks,
        );
        let mut matched: Vec<Matched<'_>> = Vec::new();
        for (rule, parsed_sels) in sheet.rules.iter().zip(&compiled_selectors) {
            let mut best: Option<u32> = None;
            for (sel, spec) in parsed_sels {
                if matches_selector(sel, 0, None, &el, &mut ctx, &mut |_, _| {}) {
                    if best.map_or(true, |b| *spec > b) {
                        best = Some(*spec);
                    }
                }
            }
            if let Some(spec) = best {
                matched.push((
                    rule.layer_rank,
                    spec,
                    rule.order,
                    &rule.style,
                    &rule.important_style,
                ));
            }
        }
        if matched.is_empty() {
            resolved.push(None);
            continue;
        }

        let mut normal_overlay = Style::default();
        let mut normal: Vec<&Matched<'_>> = matched
            .iter()
            .filter(|m| !m.3.is_empty())
            .collect();
        normal.sort_by(|a, b| {
            a.0.is_none()
                .cmp(&b.0.is_none())
                .then(a.0.unwrap_or(0).cmp(&b.0.unwrap_or(0)))
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        for m in normal {
            normal_overlay.merge_overlay(m.3);
        }

        let mut important_overlay = Style::default();
        let mut important: Vec<&Matched<'_>> = matched
            .iter()
            .filter(|m| !m.4.is_empty())
            .collect();
        important.sort_by(|a, b| {
            a.0.is_some()
                .cmp(&b.0.is_some())
                .then(
                    std::cmp::Reverse(a.0.unwrap_or(0))
                        .cmp(&std::cmp::Reverse(b.0.unwrap_or(0))),
                )
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        for m in important {
            important_overlay.merge_overlay(m.4);
        }

        if normal_overlay.is_empty() && important_overlay.is_empty() {
            resolved.push(None);
        } else {
            resolved.push(Some((normal_overlay, important_overlay)));
        }
    }

    // Pass 2: apply resolved overlays in the same pre-order DFS.
    let mut cursor = 0usize;
    apply_resolved(nodes, &resolved, &mut cursor);
    debug_assert_eq!(cursor, arena.nodes.len());
    // Seed after Pass 2 with fill-missing so inline/rule custom properties win.
    seed_root_custom_properties(nodes, sheet);
}

fn apply_resolved(nodes: &mut [Node], resolved: &[Option<(Style, Style)>], cursor: &mut usize) {
    for node in nodes {
        if let Some(Some((normal, important))) = resolved.get(*cursor) {
            if !normal.is_empty() || !important.is_empty() {
                let style = node.style.get_or_insert_with(Style::default);
                if !normal.is_empty() {
                    style.fill_missing(normal);
                }
                if !important.is_empty() {
                    style.merge_overlay(important);
                }
            }
        }
        *cursor += 1;
        apply_resolved(&mut node.children, resolved, cursor);
    }
}

/// Compiles `project.styles` and cascades the rules into every scene's
/// nodes in place. Normal rules only fill unset (`None`) slots, so inline
/// node styles win over them; `!important` rules overwrite. Applying twice
/// is idempotent. Returns any stylesheet diagnostics for warning surfaces.
/// Runs at load time, never per-frame.
pub fn apply_project_stylesheets(project: &mut Project) -> Vec<CssDiagnostic> {
    let mut diagnostics = Vec::new();

    // 1. User author stylesheets apply first (higher priority than built-ins).
    // Stylesheet/author keyframes are merged into
    // `ResolvedProject.keyframes` by the timeline resolver; keep the author
    // `Project` AST limited to its explicit top-level `keyframes{}` entries.
    if !project.styles.is_empty() {
        let ctx = CompileContext::from_meta(&project.meta);
        let sheet = compile_stylesheets_with_context(&project.styles, &ctx);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stylesheet::compile_stylesheets;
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

    fn is_color(node: &Node, r: f32, g: f32, b: f32) -> bool {
        node.style
            .as_ref()
            .and_then(|s| s.color)
            .is_some_and(|c| (c.r - r).abs() < 0.01 && (c.g - g).abs() < 0.01 && (c.b - b).abs() < 0.01)
    }

    fn parent_with(children: Vec<Node>) -> Node {
        Node {
            tag: "div".to_string(),
            children,
            ..Default::default()
        }
    }

    fn kid(tag: &str) -> Node {
        node_with(tag, None, None)
    }

    fn apply(css: &str, nodes: &mut Vec<Node>) {
        let sheet = compile_stylesheets(&[css.to_string()]);
        apply_sheets_to_nodes(nodes, &sheet);
    }

    #[test]
    fn nth_child_and_first_last_only_child() {
        let cases: &[(&str, &[usize])] = &[
            ("div:first-child { color: #ff0000; }", &[0]),
            ("div:last-child { color: #ff0000; }", &[3]),
            ("div:nth-child(2n) { color: #ff0000; }", &[1, 3]),
            ("div:nth-child(odd) { color: #ff0000; }", &[0, 2]),
            ("div:nth-last-child(2) { color: #ff0000; }", &[2]),
            ("div:only-child { color: #ff0000; }", &[]),
        ];
        for (css, expected) in cases {
            let mut nodes = vec![parent_with(vec![kid("div"), kid("div"), kid("div"), kid("div")])];
            apply(css, &mut nodes);
            for (i, child) in nodes[0].children.iter().enumerate() {
                assert_eq!(
                    is_color(child, 1.0, 0.0, 0.0),
                    expected.contains(&i),
                    "{css} child {i}"
                );
            }
        }
        let mut nodes = vec![parent_with(vec![kid("div")])];
        apply("div:only-child { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn nth_of_type_distinguishes_tags() {
        let mut nodes = vec![parent_with(vec![kid("h1"), kid("p"), kid("h1"), kid("p")])];
        apply("p:nth-of-type(2) { color: #ff0000; }", &mut nodes);
        assert!(!is_color(&nodes[0].children[1], 1.0, 0.0, 0.0));
        assert!(is_color(&nodes[0].children[3], 1.0, 0.0, 0.0));

        let mut nodes = vec![parent_with(vec![kid("h1"), kid("p"), kid("h1"), kid("p")])];
        apply("h1:nth-of-type(2) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0].children[2], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn sibling_combinators_adjacent_and_general() {
        let mut nodes = vec![parent_with(vec![
            node_with("div", None, Some("lead")),
            kid("p"),
            kid("span"),
            kid("p"),
            kid("p"),
        ])];
        apply(
            ".lead + p { color: #ff0000; } .lead ~ p { background-color: #00ff00; }",
            &mut nodes,
        );
        let kids = &nodes[0].children;
        let bg_green = |n: &Node| {
            n.style.as_ref().and_then(|s| s.background_color).is_some_and(|c| {
                (c.r - 0.0).abs() < 0.01 && (c.g - 1.0).abs() < 0.01 && (c.b - 0.0).abs() < 0.01
            })
        };
        assert!(is_color(&kids[1], 1.0, 0.0, 0.0) && bg_green(&kids[1]));
        assert!(!is_color(&kids[2], 1.0, 0.0, 0.0) && !bg_green(&kids[2]));
        assert!(!is_color(&kids[3], 1.0, 0.0, 0.0) && bg_green(&kids[3]));
        assert!(!is_color(&kids[4], 1.0, 0.0, 0.0) && bg_green(&kids[4]));
    }

    #[test]
    fn attribute_selectors_all_operators_and_j2v_fields() {
        fn attr_node(pairs: &[(&str, &str)]) -> Node {
            let mut attrs = std::collections::HashMap::new();
            for (k, v) in pairs {
                attrs.insert(k.to_string(), serde_json::Value::String(v.to_string()));
            }
            Node {
                tag: "div".to_string(),
                attrs,
                ..Default::default()
            }
        }
        let selectors = [
            "[data-tier] { color: #ff0000; }",
            "[data-tier=\"pro\"] { color: #ff0000; }",
            "[data-tier^=\"p\"] { color: #ff0000; }",
            "[data-tier$=\"o\"] { color: #ff0000; }",
            "[data-tier*=\"r\"] { color: #ff0000; }",
            "[data-tags~=\"fast\"] { color: #ff0000; }",
        ];
        for css in selectors {
            let mut nodes = vec![
                attr_node(&[("data-tier", "pro"), ("data-tags", "fast slow")]),
                attr_node(&[("data-tags", "slow")]),
            ];
            apply(css, &mut nodes);
            assert!(is_color(&nodes[0], 1.0, 0.0, 0.0), "{css} must match pro node");
            assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0), "{css} must not match free node");
        }

        let mut themed = attr_node(&[]);
        themed.role = Some("headline".to_string());
        themed.surface = Some("dark".to_string());
        let mut nodes = vec![themed, attr_node(&[])];
        apply("[role=\"headline\"] { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));

        let mut themed = attr_node(&[]);
        themed.role = Some("headline".to_string());
        themed.surface = Some("dark".to_string());
        let mut nodes = vec![themed, attr_node(&[])];
        apply("[surface=\"dark\"] { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));
    }

    #[test]
    fn functional_pseudo_classes_not_is_where_specificity() {
        let mut nodes = vec![
            node_with("div", None, Some("card")),
            node_with("div", None, Some("card muted")),
        ];
        apply(".card:not(.muted) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));

        // `:is(#hero, .card)` takes the (1,0,0) specificity of its strongest
        // argument even when only `.card` matches, beating a later `.card`.
        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply(
            ":is(#hero, .card) { color: #ff0000; } .card { color: #00ff00; }",
            &mut nodes,
        );
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));

        // `:where(#hero.card)` has zero specificity and loses to plain `div`.
        let mut nodes = vec![node_with("div", Some("hero"), Some("card"))];
        apply(
            "div { color: #0000ff; } :where(#hero.card) { color: #ff0000; }",
            &mut nodes,
        );
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0));
    }

    #[test]
    fn empty_and_root_pseudo_classes() {
        let mut with_content = kid("div");
        with_content.content = Some("hi".to_string());
        let mut with_child = kid("div");
        with_child.children = vec![kid("span")];
        let mut nodes = vec![kid("div"), with_content, with_child];
        apply(":empty { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[2], 1.0, 0.0, 0.0));

        let mut nodes = vec![parent_with(vec![kid("div")])];
        apply(":root { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn root_custom_properties_inherit_across_nested_children_and_allow_override() {
        let css = ":root { --c: #ff0000; } \
                   .a { --c: #0000ff; color: var(--c); } \
                   .b { color: var(--c); } \
                   .plain { color: var(--c); }";
        let sheet = compile_stylesheets(&[css.to_string()]);
        assert!(sheet.root_custom_properties.contains_key("--c"), "sheet root vars: {:?}", sheet.root_custom_properties);
        let mut a = node_with("div", None, Some("a"));
        a.children = vec![node_with("span", None, Some("b"))];
        let mut nodes = vec![a, node_with("div", None, Some("plain"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let ctx = j2v_types::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::compute_node_styles(&mut nodes, &ctx);
        assert!(is_color(&nodes[1], 1.0, 0.0, 0.0), ":root var must seed sibling top-level node");
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0), "own --c overrides :root");
        assert!(is_color(&nodes[0].children[0], 0.0, 0.0, 1.0), "child inherits overridden --c");
    }

    #[test]
    fn unsupported_pseudo_element_and_hover_emit_diagnostic_and_never_match() {
        let sheet = compile_stylesheets(&[(
            ".card:hover { color: #ff0000; } \
             .card::before { color: #00ff00; } \
             .card { color: #0000ff; }"
        )
            .to_string()]);
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("interactive/dynamic") && d.message.contains(":hover")), "{:?}", sheet.diagnostics);
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("pseudo-element") && d.message.contains(":before")), "{:?}", sheet.diagnostics);
        assert_eq!(sheet.rules.len(), 1);

        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0));
    }
}
