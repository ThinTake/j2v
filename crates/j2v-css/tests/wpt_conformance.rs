//! Phase 7A: in-repo curated WPT computed-style conformance suite.
//!
//! Ports high-signal subtests from Web Platform Tests (WPT) suites covering
//! Phases 1-2 (cascade layers, nesting, Selectors L4, media/supports) into
//! load-time computed-style assertions. Every active test must pass; future
//! phases unlock the ignored roadmap tests at the bottom (tagged by phase).
//!
//! Harness note: `background-color` is the probe property in most tests
//! because `compute_node_styles` materializes inherited text properties
//! (including `color`) onto every node, which would blur negative
//! assertions. Unmatched `background-color` stays `None`.

use std::collections::HashMap;

use j2v_css::apply_project_stylesheets;
use j2v_types::{
    compute_node_styles_with_theme_and_props, Color, LengthPercentageAuto, Node, Project,
    ProjectMeta, Scene, Style, StyleContext,
};

fn cascade_and_compute(css: &str, nodes: Vec<Node>, w: u32, h: u32) -> Vec<Node> {
    let mut project = Project {
        version: "1.0".to_string(),
        meta: ProjectMeta {
            width: w,
            height: h,
            ..Default::default()
        },
        styles: vec![css.to_string()],
        scenes: vec![Scene {
            id: "s1".into(),
            duration: Some("1s".into()),
            background: None,
            transition: None,
            beats: vec![],
            nodes,
        }],
        ..Default::default()
    };
    let _ = apply_project_stylesheets(&mut project);
    // `apply_project_stylesheets` applies rules but discards the compiled
    // sheet; recompile (cheap, load-time only) to recover `@property`
    // registrations for the computed-style pass.
    let meta_ctx = j2v_css::CompileContext::from_meta(&project.meta);
    let sheet = j2v_css::compile_stylesheets_with_context(&project.styles, &meta_ctx);
    let ctx = StyleContext::new(w as f32, h as f32, 16.0);
    let mut out = project.scenes.remove(0).nodes;
    compute_node_styles_with_theme_and_props(
        &mut out,
        &ctx,
        None,
        &sheet.registered_properties,
    );
    out
}

/// Default 800x600 viewport (landscape, >= 500px and < 1000px wide).
fn run(css: &str, nodes: Vec<Node>) -> Vec<Node> {
    cascade_and_compute(css, nodes, 800, 600)
}

fn el(tag: &str, id: Option<&str>, class: Option<&str>) -> Node {
    let mut attrs = HashMap::new();
    if let Some(c) = class {
        attrs.insert(
            "class".to_string(),
            serde_json::Value::String(c.to_string()),
        );
    }
    Node {
        tag: tag.to_string(),
        id: id.map(|s| s.to_string()),
        attrs,
        ..Default::default()
    }
}

fn el_attrs(tag: &str, pairs: &[(&str, &str)]) -> Node {
    let mut attrs = HashMap::new();
    for (k, v) in pairs {
        attrs.insert(k.to_string(), serde_json::Value::String(v.to_string()));
    }
    Node {
        tag: tag.to_string(),
        attrs,
        ..Default::default()
    }
}

fn with_children(mut node: Node, children: Vec<Node>) -> Node {
    node.children = children;
    node
}

fn with_content(mut node: Node, content: &str) -> Node {
    node.content = Some(content.to_string());
    node
}

fn with_bg(mut node: Node, c: Color) -> Node {
    node.style = Some(Style {
        background_color: Some(c),
        ..Default::default()
    });
    node
}

fn bg_is(node: &Node, r: f32, g: f32, b: f32) -> bool {
    node.style
        .as_ref()
        .and_then(|s| s.background_color)
        .is_some_and(|c| (c.r - r).abs() < 0.01 && (c.g - g).abs() < 0.01 && (c.b - b).abs() < 0.01)
}

fn color_is(node: &Node, r: f32, g: f32, b: f32) -> bool {
    node.style
        .as_ref()
        .and_then(|s| s.color)
        .is_some_and(|c| (c.r - r).abs() < 0.01 && (c.g - g).abs() < 0.01 && (c.b - b).abs() < 0.01)
}

/// Indices whose background is exactly red (#ff0000).
fn red_indices(nodes: &[Node]) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| bg_is(n, 1.0, 0.0, 0.0))
        .map(|(i, _)| i)
        .collect()
}

fn kids(tags: &[&str]) -> Vec<Node> {
    tags.iter().map(|t| el(t, None, None)).collect()
}

// ---------------------------------------------------------------------------
// css/css-cascade/
// ---------------------------------------------------------------------------

// WPT: css/css-cascade/layer-basic.html
#[test]
fn cascade_layer_statement_order_beats_block_order() {
    // `@layer a, b;` fixes order a < b, so b wins normally even though
    // the `a` block appears later in source order.
    let out = run(
        "@layer a, b; \
         @layer b { .t { background-color: #ff0000; } } \
         @layer a { .t { background-color: #0000ff; } }",
        vec![el("div", None, Some("t"))],
    );
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        "later-declared layer b must win"
    );
}

// WPT: css/css-cascade/layer-order.html
#[test]
fn cascade_layer_block_order_without_statement() {
    // Without a statement, first appearance fixes order: b < a, so a wins.
    let out = run(
        "@layer b { .t { background-color: #ff0000; } } \
         @layer a { .t { background-color: #0000ff; } }",
        vec![el("div", None, Some("t"))],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "later-appearing layer a must win"
    );
}

// WPT: css/css-cascade/layer-nesting.html
#[test]
fn cascade_nested_layer_a_b() {
    // Nested layer `a.b` is ordered after its parent layer `a`.
    let out = run(
        "@layer a { .t { background-color: #0000ff; } \
                    @layer b { .t { background-color: #ff0000; } } }",
        vec![el("div", None, Some("t"))],
    );
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        "nested a.b must beat outer a"
    );
}

// WPT: css/css-cascade/layer-anonymous.html
#[test]
fn cascade_anonymous_layer() {
    // Each anonymous layer block is its own layer, in appearance order.
    let out = run(
        "@layer { .t { background-color: #ff0000; } } \
         @layer { .t { background-color: #0000ff; } }",
        vec![el("div", None, Some("t"))],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "second anonymous layer must win"
    );
}

// WPT: css/css-cascade/layer.html
#[test]
fn cascade_unlayered_beats_layered_regardless_of_specificity() {
    let out = run(
        "@layer a { #hero.t.x { background-color: #ff0000; } } \
         .t { background-color: #0000ff; }",
        vec![el("div", Some("hero"), Some("t x"))],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "unlayered must beat layered #id rule"
    );
}

// WPT: css/css-cascade/layer-important.html
#[test]
fn cascade_important_reverses_layer_order() {
    // For !important the earlier-declared layer (a) is strongest.
    let out = run(
        "@layer a, b; \
         @layer b { .t { background-color: #ff0000 !important; } } \
         @layer a { .t { background-color: #0000ff !important; } }",
        vec![el("div", None, Some("t"))],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "earlier layer a must win !important"
    );
}

// WPT: css/css-cascade/layer-important.html
#[test]
fn cascade_layered_important_beats_unlayered_important() {
    let out = run(
        "@layer a { .t { background-color: #ff0000 !important; } } \
         .t { background-color: #0000ff !important; }",
        vec![el("div", None, Some("t"))],
    );
    assert!(bg_is(&out[0], 1.0, 0.0, 0.0), "layered !important must win");
}

// WPT: css/css-cascade/cascade-all.html
#[test]
fn cascade_inline_style_beats_unlayered_author_rule() {
    let node = with_bg(el("div", None, Some("t")), Color::new(0.0, 0.0, 1.0, 1.0));
    let out = run(".t { background-color: #ff0000; }", vec![node]);
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "inline style must win over normal rule"
    );
}

// WPT: css/css-cascade/cascade-all.html
#[test]
fn cascade_author_important_beats_inline_style() {
    let node = with_bg(el("div", None, Some("t")), Color::new(0.0, 0.0, 1.0, 1.0));
    let out = run(".t { background-color: #ff0000 !important; }", vec![node]);
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        "author !important must beat inline"
    );
}

// WPT: css/css-cascade/specificity.html
#[test]
fn cascade_selector_list_uses_max_matching_specificity() {
    // `.foo, #hero`: the matching #hero (1-0-0) sets the rule specificity,
    // beating a later plain `.foo` rule.
    let out = run(
        ".foo, #hero { background-color: #ff0000; } \
         .foo { background-color: #00ff00; }",
        vec![el("div", Some("hero"), Some("foo"))],
    );
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        "max matching specificity must win"
    );
}

// ---------------------------------------------------------------------------
// css/css-nesting/
// ---------------------------------------------------------------------------

// WPT: css/css-nesting/basic.html
#[test]
fn nesting_basic_ampersand_descendant() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b")), el("span", None, None)],
    );
    let out = run(
        ".a { & .b { background-color: #ff0000; } }",
        vec![tree, el("span", None, Some("b"))],
    );
    assert!(
        bg_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "& .b inside .a must match"
    );
    assert!(!bg_is(&out[0].children[1], 1.0, 0.0, 0.0));
    assert!(
        !bg_is(&out[1], 1.0, 0.0, 0.0),
        ".b outside .a must not match"
    );
}

// WPT: css/css-nesting/ampersand-compound.html
#[test]
fn nesting_compound_ampersand() {
    let out = run(
        ".a { &.b { background-color: #ff0000; } }",
        vec![
            el("div", None, Some("a b")),
            el("div", None, Some("a")),
            el("div", None, Some("b")),
        ],
    );
    assert_eq!(
        red_indices(&out),
        vec![0],
        "&.b requires both classes on one element"
    );
}

// WPT: css/css-nesting/implicit-descendant.html
#[test]
fn nesting_implicit_descendant() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b"))],
    );
    let out = run(
        ".a { .b { background-color: #ff0000; } }",
        vec![tree, el("span", None, Some("b"))],
    );
    assert!(
        bg_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "bare nested .b is a descendant"
    );
    assert!(!bg_is(&out[1], 1.0, 0.0, 0.0));
}

// WPT: css/css-nesting/media.html
#[test]
fn nesting_media_inside_style_rule() {
    let css = ".a { @media (min-width: 500px) { & .b { background-color: #ff0000; } } }";
    let make = || {
        vec![with_children(
            el("div", None, Some("a")),
            vec![el("span", None, Some("b"))],
        )]
    };
    let wide = cascade_and_compute(css, make(), 800, 600);
    assert!(
        bg_is(&wide[0].children[0], 1.0, 0.0, 0.0),
        "nested @media must apply at 800px"
    );
    let narrow = cascade_and_compute(css, make(), 300, 600);
    assert!(
        !bg_is(&narrow[0].children[0], 1.0, 0.0, 0.0),
        "nested @media must not apply at 300px"
    );
}

// WPT: css/css-nesting/declarations-after-nested.html
#[test]
fn nesting_declarations_after_nested_rule() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b"))],
    );
    let out = run(
        ".a { & .b { background-color: #ff0000; } background-color: #0000ff; }",
        vec![tree],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        "declaration after nested rule applies to parent"
    );
    assert!(
        bg_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "nested rule still applies to child"
    );
}

// ---------------------------------------------------------------------------
// css/selectors/
// ---------------------------------------------------------------------------

fn parent_with_kids(tags: &[&str]) -> Vec<Node> {
    vec![with_children(el("div", None, None), kids(tags))]
}

// WPT: css/selectors/nth-child-of.html
#[test]
fn selectors_nth_child_2n_plus_1() {
    let out = run(
        "div:nth-child(2n+1) { background-color: #ff0000; }",
        parent_with_kids(&["div"; 5]),
    );
    assert_eq!(red_indices(&out[0].children), vec![0, 2, 4]);
}

// WPT: css/selectors/nth-child-of.html
#[test]
fn selectors_nth_child_even() {
    let out = run(
        "div:nth-child(even) { background-color: #ff0000; }",
        parent_with_kids(&["div"; 5]),
    );
    assert_eq!(red_indices(&out[0].children), vec![1, 3]);
}

// WPT: css/selectors/nth-child-of.html
#[test]
fn selectors_nth_child_minus_n_plus_3() {
    let out = run(
        "div:nth-child(-n+3) { background-color: #ff0000; }",
        parent_with_kids(&["div"; 5]),
    );
    assert_eq!(red_indices(&out[0].children), vec![0, 1, 2]);
}

// WPT: css/selectors/nth-last-child.html
#[test]
fn selectors_nth_last_child() {
    let out = run(
        "div:nth-last-child(2) { background-color: #ff0000; }",
        parent_with_kids(&["div"; 4]),
    );
    assert_eq!(red_indices(&out[0].children), vec![2]);
}

// WPT: css/selectors/first-child.html
#[test]
fn selectors_first_and_last_child() {
    let first = run(
        "div:first-child { background-color: #ff0000; }",
        parent_with_kids(&["div"; 4]),
    );
    assert_eq!(red_indices(&first[0].children), vec![0]);
    let last = run(
        "div:last-child { background-color: #ff0000; }",
        parent_with_kids(&["div"; 4]),
    );
    assert_eq!(red_indices(&last[0].children), vec![3]);
}

// WPT: css/selectors/only-child.html
#[test]
fn selectors_only_child() {
    let single = run(
        "div:only-child { background-color: #ff0000; }",
        parent_with_kids(&["div"]),
    );
    assert_eq!(red_indices(&single[0].children), vec![0]);
    let many = run(
        "div:only-child { background-color: #ff0000; }",
        parent_with_kids(&["div"; 3]),
    );
    assert_eq!(red_indices(&many[0].children), Vec::<usize>::new());
}

// WPT: css/selectors/first-of-type.html
#[test]
fn selectors_first_and_last_of_type() {
    let tags = ["h1", "p", "h1", "p"];
    let p_first = run(
        "p:first-of-type { background-color: #ff0000; }",
        parent_with_kids(&tags),
    );
    assert_eq!(red_indices(&p_first[0].children), vec![1]);
    let p_last = run(
        "p:last-of-type { background-color: #ff0000; }",
        parent_with_kids(&tags),
    );
    assert_eq!(red_indices(&p_last[0].children), vec![3]);
    let h1_first = run(
        "h1:first-of-type { background-color: #ff0000; }",
        parent_with_kids(&tags),
    );
    assert_eq!(red_indices(&h1_first[0].children), vec![0]);
}

// WPT: css/selectors/nth-of-type.html
#[test]
fn selectors_nth_of_type_2n() {
    let tags = ["h1", "p", "h1", "p", "h1", "p"];
    let p_even = run(
        "p:nth-of-type(2n) { background-color: #ff0000; }",
        parent_with_kids(&tags),
    );
    assert_eq!(red_indices(&p_even[0].children), vec![3]);
    let h1_even = run(
        "h1:nth-of-type(2n) { background-color: #ff0000; }",
        parent_with_kids(&tags),
    );
    assert_eq!(red_indices(&h1_even[0].children), vec![2]);
}

// WPT: css/selectors/empty.html
#[test]
fn selectors_empty() {
    let with_child = with_children(el("div", None, None), vec![el("span", None, None)]);
    let out = run(
        "div:empty { background-color: #ff0000; }",
        vec![
            el("div", None, None),
            with_content(el("div", None, None), "hi"),
            with_child,
        ],
    );
    assert_eq!(
        red_indices(&out),
        vec![0],
        "only the truly empty div is :empty"
    );
}

// WPT: css/selectors/not.html
#[test]
fn selectors_not_selector_list() {
    let out = run(
        "div:not(.a, .b) { background-color: #ff0000; }",
        vec![
            el("div", None, None),
            el("div", None, Some("a")),
            el("div", None, Some("b")),
            el("div", None, Some("a b")),
            el("div", None, Some("c")),
        ],
    );
    assert_eq!(
        red_indices(&out),
        vec![0, 4],
        ":not(.a, .b) negates the whole list"
    );
}

// WPT: css/selectors/is.html
#[test]
fn selectors_is_takes_max_argument_specificity() {
    // Even matching only via `.card`, :is(#hero, .card) carries (1,0,0).
    let out = run(
        ":is(#hero, .card) { background-color: #ff0000; } \
         .card { background-color: #00ff00; }",
        vec![el("div", None, Some("card"))],
    );
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        ":is max specificity must beat later .card"
    );
}

// WPT: css/selectors/where.html
#[test]
fn selectors_where_has_zero_specificity() {
    let out = run(
        "div { background-color: #0000ff; } \
         :where(#hero.card) { background-color: #ff0000; }",
        vec![el("div", Some("hero"), Some("card"))],
    );
    assert!(
        bg_is(&out[0], 0.0, 0.0, 1.0),
        ":where contributes zero specificity"
    );
}

// WPT: css/selectors/sibling-combinators.html
#[test]
fn selectors_sibling_combinators_chained_with_child() {
    let tree = with_children(
        el("div", None, Some("wrap")),
        vec![
            el("div", None, Some("lead")),
            el("p", None, None),
            el("span", None, None),
            el("p", None, None),
        ],
    );
    let out = run(
        ".wrap > .lead + p { background-color: #ff0000; } \
         .wrap > .lead ~ p { color: #0000ff; }",
        vec![tree],
    );
    let kids = &out[0].children;
    assert!(
        bg_is(&kids[1], 1.0, 0.0, 0.0) && color_is(&kids[1], 0.0, 0.0, 1.0),
        "adjacent sibling matches both + and ~"
    );
    assert!(
        !bg_is(&kids[2], 1.0, 0.0, 0.0) && !color_is(&kids[2], 0.0, 0.0, 1.0),
        "the span matches neither"
    );
    assert!(
        !bg_is(&kids[3], 1.0, 0.0, 0.0) && color_is(&kids[3], 0.0, 0.0, 1.0),
        "second p matches ~ but not +"
    );
}

// WPT: css/selectors/attribute-selector.html
#[test]
fn selectors_attribute_operators() {
    // (css, matching attrs, non-matching attrs)
    let cases: &[(&str, &[(&str, &str)], &[(&str, &str)])] = &[
        (
            "[data-v] { background-color: #ff0000; }",
            &[("data-v", "x")],
            &[],
        ),
        (
            "[data-v=\"pro\"] { background-color: #ff0000; }",
            &[("data-v", "pro")],
            &[("data-v", "free")],
        ),
        (
            "[data-tags~=\"fast\"] { background-color: #ff0000; }",
            &[("data-tags", "fast slow")],
            &[("data-tags", "slow")],
        ),
        (
            "[lang|=\"en\"] { background-color: #ff0000; }",
            &[("lang", "en-US")],
            &[("lang", "english")],
        ),
        (
            "[data-v^=\"pre\"] { background-color: #ff0000; }",
            &[("data-v", "prefix")],
            &[("data-v", "xprefix")],
        ),
        (
            "[data-v$=\"suf\"] { background-color: #ff0000; }",
            &[("data-v", "xsuf")],
            &[("data-v", "sufx")],
        ),
        (
            "[data-v*=\"mid\"] { background-color: #ff0000; }",
            &[("data-v", "amidb")],
            &[("data-v", "md")],
        ),
    ];
    for (css, yes, no) in cases {
        let out = run(css, vec![el_attrs("div", yes), el_attrs("div", no)]);
        assert_eq!(red_indices(&out), vec![0], "{css}");
    }
}

// WPT: css/selectors/attribute-case-insensitive.html
#[test]
fn selectors_attribute_case_insensitive_flag() {
    let insensitive = run(
        "[data-v=\"ALPHA\" i] { background-color: #ff0000; }",
        vec![el_attrs("div", &[("data-v", "alpha")])],
    );
    assert!(
        bg_is(&insensitive[0], 1.0, 0.0, 0.0),
        "`i` flag must match case-insensitively"
    );
    let sensitive = run(
        "[data-v=\"ALPHA\"] { background-color: #ff0000; }",
        vec![el_attrs("div", &[("data-v", "alpha")])],
    );
    assert!(
        !bg_is(&sensitive[0], 1.0, 0.0, 0.0),
        "without `i` the case must differ"
    );
}

// ---------------------------------------------------------------------------
// css/mediaqueries/ & css/css-conditional/
// ---------------------------------------------------------------------------

// WPT: css/mediaqueries/mq-min-width.html
#[test]
fn media_min_and_max_width_legacy_syntax() {
    let css = "@media (min-width: 1000px) { .a { background-color: #ff0000; } } \
               @media (max-width: 1000px) { .b { background-color: #ff0000; } } \
               @media (width: 800px) { .c { background-color: #ff0000; } }";
    let make = || {
        vec![
            el("div", None, Some("a")),
            el("div", None, Some("b")),
            el("div", None, Some("c")),
        ]
    };
    let at800 = cascade_and_compute(css, make(), 800, 600);
    assert_eq!(red_indices(&at800), vec![1, 2]);
    let at1200 = cascade_and_compute(css, make(), 1200, 600);
    assert_eq!(red_indices(&at1200), vec![0]);
}

// WPT: css/mediaqueries/mq-range.html
#[test]
fn media_range_syntax() {
    let out = run(
        "@media (width >= 500px) { .a { background-color: #ff0000; } } \
         @media (width >= 1000px) { .b { background-color: #ff0000; } } \
         @media (width < 900px) { .c { background-color: #ff0000; } }",
        vec![
            el("div", None, Some("a")),
            el("div", None, Some("b")),
            el("div", None, Some("c")),
        ],
    );
    assert_eq!(red_indices(&out), vec![0, 2]);
}

// WPT: css/mediaqueries/mq-range.html
#[test]
fn media_interval_syntax() {
    let css = "@media (500px <= width <= 1000px) { .a { background-color: #ff0000; } } \
               @media (900px <= width <= 1000px) { .b { background-color: #ff0000; } }";
    let make = || vec![el("div", None, Some("a")), el("div", None, Some("b"))];
    let at800 = cascade_and_compute(css, make(), 800, 600);
    assert_eq!(red_indices(&at800), vec![0]);
    let at950 = cascade_and_compute(css, make(), 950, 600);
    assert_eq!(red_indices(&at950), vec![0, 1]);
}

// WPT: css/mediaqueries/mq-orientation.html
#[test]
fn media_orientation_portrait_vs_landscape() {
    let css = "@media (orientation: landscape) { .land { background-color: #ff0000; } } \
               @media (orientation: portrait) { .port { background-color: #ff0000; } }";
    let make = || vec![el("div", None, Some("land")), el("div", None, Some("port"))];
    let landscape = cascade_and_compute(css, make(), 1000, 500);
    assert_eq!(red_indices(&landscape), vec![0]);
    let portrait = cascade_and_compute(css, make(), 500, 1000);
    assert_eq!(red_indices(&portrait), vec![1]);
}

// WPT: css/mediaqueries/mq-not.html
#[test]
fn media_not_all_and() {
    let out = run(
        "@media not all and (min-width: 2000px) { .a { background-color: #ff0000; } } \
         @media not all and (min-width: 100px) { .b { background-color: #ff0000; } }",
        vec![el("div", None, Some("a")), el("div", None, Some("b"))],
    );
    assert_eq!(red_indices(&out), vec![0], "`not` negates the whole query");
}

// WPT: css/css-conditional/supports.html
#[test]
fn supports_known_unknown_and_not() {
    let out = run(
        "@supports (display: grid) { .a { background-color: #ff0000; } } \
         @supports (not-a-prop: 1) { .b { background-color: #ff0000; } } \
         @supports not (not-a-prop: 1) { .c { background-color: #ff0000; } }",
        vec![
            el("div", None, Some("a")),
            el("div", None, Some("b")),
            el("div", None, Some("c")),
        ],
    );
    assert_eq!(red_indices(&out), vec![0, 2]);
}

// ---------------------------------------------------------------------------
// Roadmap tests: un-ignore as Phases 3 / 6B / 6C / 8 land.
// ---------------------------------------------------------------------------

// WPT: css/css-variables/variable-inheritance.html
#[test]
fn variables_inheritance() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b"))],
    );
    let out = run(".a { --c: #ff0000; } .b { color: var(--c); }", vec![tree]);
    assert!(
        color_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "custom property must inherit"
    );
}

// WPT: css/css-variables/variable-override.html
#[test]
fn variables_override() {
    let out = run(
        ".a { --c: #ff0000; } .b { --c: #0000ff; color: var(--c); }",
        vec![el("div", None, Some("a b"))],
    );
    assert!(
        color_is(&out[0], 0.0, 0.0, 1.0),
        "own declaration must override inherited"
    );
}

// WPT: css/css-variables/variable-fallback.html
#[test]
fn variables_nested_fallback() {
    let out = run(
        ".a { color: var(--missing, var(--also-missing, #ff0000)); }",
        vec![el("div", None, Some("a"))],
    );
    assert!(
        color_is(&out[0], 1.0, 0.0, 0.0),
        "nested fallback must resolve"
    );
}

// WPT: css/css-variables/variable-cycle.html
#[test]
fn variables_cycle_invalidation_and_calc_clamp() {
    let out = run(
        ".a { --x: var(--y); --y: var(--x); color: var(--x, #ff0000); \
              width: clamp(10px, 50px, 100px); }",
        vec![el("div", None, Some("a"))],
    );
    assert!(
        color_is(&out[0], 1.0, 0.0, 0.0),
        "cyclic var() is invalid at computed-value time"
    );
    assert_eq!(
        out[0].style.as_ref().and_then(|s| s.width.clone()),
        Some(LengthPercentageAuto::Points(50.0)),
        "clamp() must evaluate"
    );
}

// WPT: css/css-pseudo/before-content.html
#[test]
fn pseudo_before_after_content() {
    // `::before`/`::after` materialize as synthesized children (span/div
    // per non-empty/empty `content`) carrying the pseudo rules' styles;
    // the originating element keeps neither color.
    let out = run(
        ".a::before { content: \"x\"; background-color: #ff0000; } \
         .a::after { content: \"y\"; background-color: #0000ff; }",
        vec![el("div", None, Some("a"))],
    );
    assert_eq!(out[0].children.len(), 2);
    assert!(bg_is(&out[0].children[0], 1.0, 0.0, 0.0), "::before child is red");
    assert!(bg_is(&out[0].children[1], 0.0, 0.0, 1.0), "::after child is blue");
    assert_eq!(out[0].children[0].content.as_deref(), Some("x"));
    assert_eq!(out[0].children[1].content.as_deref(), Some("y"));
    assert!(!bg_is(&out[0], 1.0, 0.0, 0.0), "origin keeps no ::before style");
    assert!(!bg_is(&out[0], 0.0, 0.0, 1.0), "origin keeps no ::after style");
}

// WPT: css/css-pseudo/content-attr.html
#[test]
fn pseudo_attr_content() {
    let out = run(
        ".a::after { content: attr(data-label); background-color: #ff0000; }",
        vec![el_attrs("div", &[("class", "a"), ("data-label", "hi")])],
    );
    assert_eq!(out[0].children.len(), 1);
    let after = &out[0].children[0];
    assert_eq!(after.attrs.get("_pseudo").and_then(|v| v.as_str()), Some("after"));
    assert_eq!(after.content.as_deref(), Some("hi"), "attr() must resolve from the origin");
    assert!(bg_is(after, 1.0, 0.0, 0.0), "attr() in generated content must resolve");
    assert!(!bg_is(&out[0], 1.0, 0.0, 0.0), "origin keeps no ::after style");
}

// WPT: css/css-pseudo/first-child.html
#[test]
fn pseudo_first_child_isolation() {
    // Generated content is not an element child for matching: the pseudo
    // node is physically inserted at index 0, but `:first-child` was
    // matched against the original tree, so the first REAL child (now at
    // index 1) is the one painted red and the pseudo node is not.
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, None), el("span", None, None)],
    );
    let out = run(
        ".a::before { content: \"x\"; } .a > :first-child { background-color: #ff0000; }",
        vec![tree],
    );
    assert_eq!(out[0].children.len(), 3);
    assert_eq!(out[0].children[0].content.as_deref(), Some("x"));
    assert_eq!(red_indices(&out[0].children), vec![1]);
}

// WPT: css/css-logical/margin-inline.html
#[test]
fn logical_margin_and_padding_inline_under_rtl() {
    let out = run(
        ".a { direction: rtl; margin-inline-start: 10px; padding-inline-start: 20px; }",
        vec![el("div", None, Some("a"))],
    );
    let style = out[0].style.as_ref().expect("style");
    assert_eq!(style.margin_right, Some(LengthPercentageAuto::Points(10.0)));
    assert_eq!(
        style.padding_right,
        Some(j2v_types::LengthPercentage::Points(20.0))
    );
}

// WPT: css/css-logical/text-align-start.html
#[test]
fn logical_text_align_start() {
    let out = run(
        ".a { direction: rtl; text-align: start; }",
        vec![el("div", None, Some("a"))],
    );
    assert_eq!(
        out[0].style.as_ref().and_then(|s| s.text_align),
        Some(j2v_types::style::TextAlign::Right),
        "start under rtl resolves to right"
    );
}

// WPT: css/css-cascade/css-wide-keywords.html
#[test]
fn cascade_css_wide_keywords() {
    let tree = with_children(
        el("div", None, Some("p")),
        vec![el("span", None, Some("inh")), el("span", None, Some("ini"))],
    );
    let out = run(
        ".p { color: #ff0000; } .inh { color: inherit; } .ini { color: initial; }",
        vec![tree],
    );
    assert!(
        color_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "inherit takes parent color"
    );
    assert!(
        !color_is(&out[0].children[1], 1.0, 0.0, 0.0),
        "initial resets to the initial value"
    );
}

// WPT: css/selectors/has.html
#[test]
fn selectors_has() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b"))],
    );
    let out = run(
        ".a:has(> .b) { background-color: #ff0000; }",
        vec![tree, el("div", None, Some("a"))],
    );
    assert!(
        bg_is(&out[0], 1.0, 0.0, 0.0),
        ":has(> .b) must match the parent"
    );
    assert!(!bg_is(&out[1], 1.0, 0.0, 0.0));
}

// WPT: css/css-properties-values-api/at-property.html
#[test]
fn property_inherits_false() {
    let tree = with_children(
        el("div", None, Some("a")),
        vec![el("span", None, Some("b"))],
    );
    let out = run(
        "@property --x { syntax: \"<color>\"; inherits: false; initial-value: #ff0000; } \
         .a { --x: #00ff00; color: var(--x); } .b { color: var(--x); }",
        vec![tree],
    );
    assert!(color_is(&out[0], 0.0, 1.0, 0.0));
    assert!(
        color_is(&out[0].children[0], 1.0, 0.0, 0.0),
        "inherits:false resets to initial-value"
    );
}

// WPT: css/selectors/has.html (relative scopes + negation)
#[test]
fn selectors_has_scopes_and_negation() {
    // Descendant: grandchild counts.
    let tree = with_children(
        el("div", None, Some("a")),
        vec![with_children(el("div", None, None), vec![el("span", None, Some("b"))])],
    );
    let out = run(".a:has(.b) { background-color: #ff0000; }", vec![tree]);
    assert!(bg_is(&out[0], 1.0, 0.0, 0.0), "descendant :has matches grandchild");

    // Child scope must not match the grandchild.
    let tree = with_children(
        el("div", None, Some("a")),
        vec![with_children(el("div", None, None), vec![el("span", None, Some("b"))])],
    );
    let out = run(".a:has(> .b) { background-color: #ff0000; }", vec![tree]);
    assert!(!bg_is(&out[0], 1.0, 0.0, 0.0), "child :has must not match grandchild");

    // Next sibling and later sibling scopes.
    let tree = with_children(
        el("div", None, Some("wrap")),
        vec![
            el("div", None, Some("lead")),
            el("p", None, None),
            el("p", None, Some("tail")),
        ],
    );
    let out = run(
        ".lead:has(+ p) { background-color: #ff0000; } \
         .lead:has(~ .tail) { color: #0000ff; }",
        vec![tree],
    );
    let lead = &out[0].children[0];
    assert!(bg_is(lead, 1.0, 0.0, 0.0), ":has(+ p) matches next sibling");
    assert!(color_is(lead, 0.0, 0.0, 1.0), ":has(~ .tail) matches later sibling");

    // `:not(:has(...))`.
    let out = run(
        "div:not(:has(.b)) { background-color: #ff0000; }",
        vec![
            el("div", None, None),
            with_children(el("div", None, None), vec![el("span", None, Some("b"))]),
        ],
    );
    assert_eq!(red_indices(&out), vec![0], ":not(:has(.b)) negates");
}

// WPT: css/selectors/nth-child-of.html (`of S` filtering)
#[test]
fn selectors_nth_child_of_and_nth_last_child_of() {
    let tree = with_children(
        el("div", None, None),
        vec![
            el("span", None, Some("item")),
            el("span", None, None),
            el("span", None, Some("item")),
            el("span", None, Some("item")),
        ],
    );
    let out = run(
        "span:nth-child(2 of .item) { background-color: #ff0000; }",
        vec![tree],
    );
    assert_eq!(
        red_indices(&out[0].children),
        vec![2],
        "2nd .item among siblings"
    );

    let tree = with_children(
        el("div", None, None),
        vec![
            el("span", None, Some("item")),
            el("span", None, None),
            el("span", None, Some("item")),
            el("span", None, Some("item")),
        ],
    );
    let out = run(
        "span:nth-last-child(1 of .item) { background-color: #ff0000; }",
        vec![tree],
    );
    assert_eq!(
        red_indices(&out[0].children),
        vec![3],
        "last .item among siblings"
    );
}

// WPT: css/css-contain/container-queries.html (size queries)
#[test]
fn container_size_query_against_definite_ancestor() {
    let make = || {
        vec![with_children(
            el("div", None, Some("box")),
            vec![el("span", None, Some("inner"))],
        )]
    };
    let css = ".box { container-type: inline-size; width: 400px; } \
               @container (min-width: 300px) { .inner { background-color: #ff0000; } } \
               @container (min-width: 500px) { .inner { color: #0000ff; } }";
    let out = run(css, make());
    let inner = &out[0].children[0];
    assert!(bg_is(inner, 1.0, 0.0, 0.0), "400px container satisfies min-width 300px");
    assert!(!color_is(inner, 0.0, 0.0, 1.0), "400px container fails min-width 500px");

    // Named queries only see the named container.
    let named = with_children(
        el("div", None, Some("box")),
        vec![
            el("div", None, Some("side")),
            el("span", None, Some("inner")),
        ],
    );
    let css_named = ".box { container-type: inline-size; width: 400px; } \
                     .side { container-type: inline-size; container-name: sidebar; width: 100px; } \
                     @container sidebar (min-width: 300px) { .inner { background-color: #ff0000; } } \
                     @container (min-width: 300px) { .inner { color: #0000ff; } }";
    // `.inner` is a sibling of `.side`, so its nearest container is `.box`.
    let out = run(css_named, vec![named]);
    let inner = &out[0].children[1];
    assert!(!bg_is(inner, 1.0, 0.0, 0.0), "named query must not use unnamed container");
    assert!(color_is(inner, 0.0, 0.0, 1.0), "unnamed query uses nearest container");
}
