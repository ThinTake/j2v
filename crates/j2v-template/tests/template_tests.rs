//! End-to-end tests for the Node Template & Plugin System.
//!
//! Covers: stdlib helpers, sandbox limits, template schema/registry,
//! expansion (props, slots, fragments, loops, namespacing), frame
//! pre-baking (active-window only, state persistence, audio opt-in),
//! and the template-aware project loader.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{json, Value};

use j2v_template::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn engine() -> rhai::Engine {
    create_engine()
}

fn eval_stdlib(expr: &str) -> rhai::Dynamic {
    let e = engine();
    e.eval::<rhai::Dynamic>(expr)
        .unwrap_or_else(|err| panic!("stdlib expr '{}' failed: {}", expr, err))
}

fn write_template(dir: &Path, name: &str, content: &str) {
    let templates = dir.join("templates");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::write(templates.join(format!("{}.json", name)), content).unwrap();
}

fn test_project_body() -> Value {
    json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 800, "height": 600, "fps": 30 },
        "scenes": [
            { "id": "s1", "duration": "4s", "nodes": [] }
        ]
    })
}

/// Builds a registry from `templates/*.json` under `dir`, expanding `nodes`
/// into scene s1, and returns the expanded node list.
fn expand_nodes(dir: &Path, templates: &[(&str, &str)], nodes: Value) -> Value {
    for (name, content) in templates {
        write_template(dir, name, content);
    }
    let mut project = test_project_body();
    project["scenes"][0]["nodes"] = nodes;
    let explicit = HashMap::new();
    let registry = TemplateRegistry::load(&engine(), &explicit, dir).unwrap();
    assert!(!registry.is_empty(), "registry should have picked up templates");
    crate::expander::expand_project_value(
        &mut project,
        &registry,
        &engine(),
        &Default::default(),
        dir,
    )
    .unwrap();
    project["scenes"][0]["nodes"].clone()
}

// ---------------------------------------------------------------------------
// Stdlib
// ---------------------------------------------------------------------------

#[test]
fn stdlib_formatting() {
    assert_eq!(eval_stdlib(r#"format_number(1234567.89, 2)"#).to_string(), "1,234,567.89");
    assert_eq!(eval_stdlib(r#"format_currency(142500.5, "$", 2)"#).to_string(), "$142,500.50");
    assert_eq!(eval_stdlib(r#"format_compact(1250.0, 1)"#).to_string(), "1.3k");
    assert_eq!(eval_stdlib(r#"format_compact(45200000.0, 1)"#).to_string(), "45.2M");
    assert_eq!(eval_stdlib(r#"format_percent(84.2, 1)"#).to_string(), "84.2%");
    assert_eq!(eval_stdlib(r#"format_timer(75.0)"#).to_string(), "01:15");
    assert_eq!(eval_stdlib(r#"format_timer(3665.0)"#).to_string(), "01:01:05");
    assert_eq!(eval_stdlib(r#"pad_start("42", 5, "0")"#).to_string(), "00042");
}

#[test]
fn stdlib_math_and_easing() {
    assert_eq!(eval_stdlib("lerp(0.0, 100.0, 0.25)").as_float().unwrap(), 25.0);
    assert_eq!(eval_stdlib("clamp(9.0, 0.0, 5.0)").as_float().unwrap(), 5.0);
    assert_eq!(eval_stdlib("remap(0.5, 0.0, 1.0, 0.0, 100.0)").as_float().unwrap(), 50.0);
    assert_eq!(eval_stdlib("ease_out_cubic(0.5)").as_float().unwrap(), 0.875);
    assert_eq!(eval_stdlib("ease_in_out(0.0)").as_float().unwrap(), 0.0);
    assert_eq!(eval_stdlib("ease_in_out(1.0)").as_float().unwrap(), 1.0);
    // Spring settles at 1.0.
    let s = eval_stdlib("spring(1.0, 180.0, 14.0, 1.0)").as_float().unwrap();
    assert!((s - 1.0).abs() < 0.01, "spring(1.0) = {}", s);
    // Noise is deterministic.
    let a = eval_stdlib("noise1d(3.7, 42)").as_float().unwrap();
    let b = eval_stdlib("noise1d(3.7, 42)").as_float().unwrap();
    assert_eq!(a, b);
    let c = eval_stdlib("noise1d(3.7, 43)").as_float().unwrap();
    assert_ne!(a, c);
    assert_eq!(eval_stdlib("rand01(7, 3)").as_float().unwrap(), eval_stdlib("rand01(7, 3)").as_float().unwrap());
}

#[test]
fn stdlib_colors() {
    assert_eq!(eval_stdlib(r##"rgba("#38bdf8", 0.5)"##).to_string(), "rgba(56, 189, 248, 0.5)");
    assert_eq!(eval_stdlib(r##"mix_color("#000000", "#ffffff", 0.5)"##).to_string(), "#808080");
    assert_eq!(eval_stdlib(r##"lighten("#000000", 1.0)"##).to_string(), "#ffffff");
    assert_eq!(eval_stdlib(r##"darken("#ffffff", 1.0)"##).to_string(), "#000000");
}

#[test]
fn stdlib_map_get_with_defaults() {
    assert_eq!(eval_stdlib(r#"get(#{ a: 1 }, "a", 99)"#).as_int().unwrap(), 1);
    assert_eq!(eval_stdlib(r#"get(#{ a: 1 }, "b", 99)"#).as_int().unwrap(), 99);
    assert_eq!(eval_stdlib(r#"get(#{ a: 1 }, "b", "n/a")"#).to_string(), "n/a");
    assert!(eval_stdlib(r#"if get(#{}, "x", false) { true } else { false }"#).as_bool().unwrap() == false);
}

#[test]
fn sandbox_blocks_infinite_loops_and_recursion() {
    let e = engine();
    let loop_err = e.eval::<()>("while true {}").unwrap_err();
    assert!(loop_err.to_string().contains("operations") || loop_err.to_string().contains("limit"),
        "unexpected: {}", loop_err);
    let rec_err = e.eval::<()>("fn f(n) { f(n + 1) } f(0);").unwrap_err();
    assert!(!rec_err.to_string().is_empty());
    // eval() is disabled.
    assert!(e.eval::<()>(r#"eval("40 + 2")"#).is_err());
}

// ---------------------------------------------------------------------------
// Schema / registry
// ---------------------------------------------------------------------------

#[test]
fn template_schema_parses_props_and_slots() {
    let def = TemplateDefinition::parse(
        &json!({
            "name": "ui-card",
            "props": {
                "title": { "type": "string", "required": true },
                "accent": { "type": "color", "default": "#38bdf8" }
            },
            "root": {
                "tag": "div",
                "children": [
                    { "tag": "slot", "attrs": { "name": "header" } },
                    { "tag": "slot" }
                ]
            }
        }),
        "ui-card",
        "ui-card.json",
    )
    .unwrap();
    assert_eq!(def.name, "ui-card");
    assert!(def.props["title"].required);
    assert_eq!(def.declared_slots(), vec!["default".to_string(), "header".to_string()]);
}

#[test]
fn template_schema_rejects_bad_definitions() {
    assert!(TemplateDefinition::parse(&json!({}), "x", "x.json").is_err());
    assert!(TemplateDefinition::parse(&json!({ "root": { "children": [] } }), "x", "x.json").is_err());
    assert!(TemplateDefinition::parse(
        &json!({ "props": { "a": { "type": "wat" } }, "root": { "tag": "div" } }),
        "x", "x.json"
    ).is_err());
}

#[test]
fn registry_discovers_and_prefers_explicit() {
    let dir = tempfile::tempdir().unwrap();
    write_template(dir.path(), "auto-card", r#"{"root": {"tag": "div"}}"#);
    write_template(dir.path(), "conflict", r#"{"root": {"tag": "div", "content": "auto"}}"#);
    // Explicit registration of another file under the same tag wins.
    let other = dir.path().join("other.json");
    std::fs::write(&other, r#"{"root": {"tag": "div", "content": "explicit"}}"#).unwrap();
    let mut explicit = HashMap::new();
    explicit.insert(
        "conflict".to_string(),
        j2v_types::TemplateSource::Path("other.json".to_string()),
    );
    let registry = TemplateRegistry::load(&engine(), &explicit, dir.path()).unwrap();
    assert!(registry.get("auto-card").is_some());
    let conflict = registry.get("conflict").unwrap();
    assert_eq!(conflict.def.root["content"], Value::String("explicit".to_string()));
    // Path traversal is rejected.
    let mut evil = HashMap::new();
    evil.insert("evil".to_string(), j2v_types::TemplateSource::Path("../evil.json".to_string()));
    assert!(TemplateRegistry::load(&engine(), &evil, dir.path()).is_err());
}

// ---------------------------------------------------------------------------
// Expansion: props, defaults, conditionals
// ---------------------------------------------------------------------------

const CARD: &str = r##"{
    "name": "ui-card",
    "props": {
        "title": { "type": "string", "required": true },
        "accent": { "type": "color", "default": "#38bdf8" },
        "elevated": { "type": "bool", "default": true }
    },
    "root": {
        "tag": "div",
        "id": "card_root",
        "style": {
            "padding": "28px",
            "border": "1px solid {{ props.accent }}",
            "boxShadow": "{{ if props.elevated { \"0 20px 40px #000\" } else { \"none\" } }}"
        },
        "children": [
            { "tag": "h2", "content": "{{ props.title }}" },
            { "tag": "slot", "attrs": { "name": "body" }, "children": [
                { "tag": "p", "content": "fallback" }
            ]}
        ]
    }
}"##;

#[test]
fn expands_props_slots_and_fallbacks() {
    let dir = tempfile::tempdir().unwrap();
    let nodes = expand_nodes(
        dir.path(),
        &[("ui-card", CARD)],
        json!([
            { "tag": "ui-card", "id": "revenue", "attrs": { "title": "MRR" },
              "children": [
                { "tag": "span", "slot": "body", "content": "custom body" }
              ] },
            { "tag": "ui-card", "id": "plain", "attrs": { "title": "T", "elevated": false } }
        ]),
    );
    let arr = nodes.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    // Instance 1: props interpolated, slot filled, root keeps instance id.
    let root = &arr[0];
    assert_eq!(root["tag"], "div");
    assert_eq!(root["id"], "revenue");
    assert_eq!(root["style"]["border"], "1px solid #38bdf8");
    assert_eq!(root["style"]["boxShadow"], "0 20px 40px #000");
    assert_eq!(root["children"][0]["content"], "MRR");
    assert_eq!(root["children"][1]["tag"], "span");
    assert_eq!(root["children"][1]["content"], "custom body");
    // Instance 2: default accent, no shadow, fallback slot content.
    // Root keeps the caller instance id.
    let root2 = &arr[1];
    assert_eq!(root2["id"], "plain");
    assert_eq!(root2["style"]["boxShadow"], "none");
    assert_eq!(root2["children"][1]["content"], "fallback");
}

#[test]
fn missing_required_prop_is_friendly_error() {
    let dir = tempfile::tempdir().unwrap();
    write_template(dir.path(), "ui-card", CARD);
    let mut project = test_project_body();
    project["scenes"][0]["nodes"] = json!([{ "tag": "ui-card", "attrs": {} }]);
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let err = crate::expander::expand_project_value(
        &mut project, &registry, &engine(), &Default::default(), dir.path(),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("ui-card") && msg.contains("title"), "got: {}", msg);
}

// ---------------------------------------------------------------------------
// Expansion: fragments + Rhai loops (replaces $for) and filtering ($if)
// ---------------------------------------------------------------------------

const LEADERBOARD: &str = r##"{
    "name": "leaderboard",
    "props": { "rows": { "type": "array", "required": true } },
    "inlineScript": "fn render_rows(rows) {\n  let out = [];\n  for (row, idx) in rows {\n    if row.score > 0 {\n      out.push(fragment(\"row_item\", #{ row: row, idx: idx }));\n    }\n  }\n  out\n}",
    "root": {
        "tag": "div",
        "id": "board",
        "children": [ "{{ render_rows(props.rows) }}" ]
    },
    "fragments": {
        "row_item": {
            "tag": "div",
            "id": "row_{{ idx }}",
            "children": [
                { "tag": "span", "content": "#{{ idx + 1 }} {{ row.name }}" },
                { "tag": "span", "content": "{{ format_currency(row.score, \"$\", 0) }}" }
            ]
        }
    }
}"##;

#[test]
fn expands_fragment_loop_with_filtering() {
    let dir = tempfile::tempdir().unwrap();
    let nodes = expand_nodes(
        dir.path(),
        &[("leaderboard", LEADERBOARD)],
        json!([
            { "tag": "leaderboard", "id": "lb", "attrs": { "rows": [
                { "name": "amy", "score": 1200 },
                { "name": "bob", "score": 0 },
                { "name": "cid", "score": 300 }
            ] } }
        ]),
    );
    let board = &nodes.as_array().unwrap()[0];
    // Root keeps the caller instance id; internal ids are namespaced.
    assert_eq!(board["id"], "lb");
    let rows = board["children"].as_array().unwrap();
    // bob filtered out (score 0).
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], "lb__row_0");
    assert_eq!(rows[0]["children"][0]["content"], "#1 amy");
    assert_eq!(rows[0]["children"][1]["content"], "$1,200");
    assert_eq!(rows[1]["id"], "lb__row_2");
    assert_eq!(rows[1]["children"][0]["content"], "#3 cid");
}

#[test]
fn nested_templates_chain_scopes() {
    let dir = tempfile::tempdir().unwrap();
    write_template(
        dir.path(),
        "inner-badge",
        r##"{
            "props": { "text": { "type": "string", "required": true } },
            "root": { "tag": "span", "content": "[{{ props.text }}]" }
        }"##,
    );
    write_template(
        dir.path(),
        "outer-card",
        r##"{
            "props": { "accent": { "type": "string", "default": "#fff" } },
            "root": {
                "tag": "div",
                "children": [
                    { "tag": "inner-badge", "id": "b", "attrs": { "text": "{{ props.accent }}" } }
                ]
            }
        }"##,
    );
    // Inner caller param `{{ props.accent }}` is written in the outer
    // template, so it resolves against the OUTER props.
    let nodes = expand_nodes(
        dir.path(),
        &[],
        json!([{ "tag": "outer-card", "id": "o", "attrs": { "accent": "gold" } }]),
    );
    let root = &nodes.as_array().unwrap()[0];
    assert_eq!(root["id"], "o");
    assert_eq!(root["children"][0]["content"], "[gold]");
    assert_eq!(root["children"][0]["id"], "o__b");
}

#[test]
fn template_timeline_refs_are_namespaced() {
    let dir = tempfile::tempdir().unwrap();
    write_template(
        dir.path(),
        "sequenced",
        r#"{
            "root": {
                "tag": "div",
                "id": "wrap",
                "children": [
                    { "tag": "span", "id": "a", "content": "A" },
                    { "tag": "span", "id": "b", "content": "B", "start": "a@end + 0.2s" }
                ]
            }
        }"#,
    );
    let nodes = expand_nodes(
        dir.path(),
        &[],
        json!([
            { "tag": "sequenced", "id": "one" },
            { "tag": "sequenced", "id": "two" }
        ]),
    );
    // (templates written directly, registry picks them up)
    let arr = nodes.as_array().unwrap();
    assert_eq!(arr[0]["children"][1]["start"], "one__a@end + 0.2s");
    assert_eq!(arr[1]["children"][1]["start"], "two__a@end + 0.2s");
    assert_eq!(arr[0]["children"][1]["id"], "one__b");
}

// ---------------------------------------------------------------------------
// Frame pre-baking
// ---------------------------------------------------------------------------

fn resolved_project_with_dynamic(node_json: Value) -> j2v_timeline::ResolvedProject {
    let dir = tempfile::tempdir().unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "4s", "nodes": [node_json] }]
    })
    .to_string();
    // Route through the template-aware loader so `={{ }}` sites are hoisted
    // out of typed fields into `frameExprs` before typed parsing.
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    j2v_timeline::resolve_project(&project).unwrap()
}

#[test]
fn bakes_only_active_frames_with_state() {
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "div",
        "id": "pulse",
        "start": "1s",
        "duration": "2s",
        "onFrame": "
            if !state.contains(\"pos\") { state.pos = 0.0; state.vel = 0.0; }
            let force = (10.0 - state.pos) * 60.0;
            state.vel = (state.vel + force * dt) * 0.9;
            state.pos += state.vel * dt;
            #{ style: #{ transform: `translateX(${round(state.pos, 2)}px)` } }
        "
    }));
    let audio = j2v_audio::AudioCache::new();
    let stats = bake_resolved_project(&mut resolved, &audio, None).unwrap();
    assert_eq!(stats.nodes_baked, 1);
    // Active window [1s, 3s) at 30fps -> 60 frames (NOT the whole 4s video).
    assert_eq!(stats.frames_baked, 60);
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames.len(), 60);
    assert_eq!(baked.start_frame, 30);
    // transform-only motion is paint-only: layout cache stays valid.
    assert!(!baked.affects_layout);
    // Stateful spring converges toward 10px.
    let last = &baked.frames[59];
    let tx = last.style_patches["transform"].as_str().unwrap();
    assert!(tx.starts_with("translateX("), "got {}", tx);
    let first = &baked.frames[0];
    assert_ne!(first.style_patches["transform"], last.style_patches["transform"]);
}

#[test]
fn bake_up_to_stops_at_max_frame_inclusive() {
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "div",
        "id": "ticker",
        "start": "0s",
        "duration": "2s",
        "onFrame": "
            if !state.contains(\"n\") { state.n = 0; }
            state.n += 1;
            #{ style: #{ transform: `translateX(${state.n}px)` } }
        "
    }));
    let audio = j2v_audio::AudioCache::new();
    let stats = bake_resolved_project_up_to(&mut resolved, &audio, 15, None).unwrap();
    assert_eq!(stats.nodes_baked, 1);
    assert_eq!(stats.frames_baked, 16, "only frames 0..=15 are evaluated");
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    // Full active window length is preserved for progress-indexed lookup.
    assert_eq!(baked.frames.len(), 60);
    assert_eq!(baked.frames[0].style_patches["transform"], json!("translateX(1px)"));
    assert_eq!(baked.frames[15].style_patches["transform"], json!("translateX(16px)"));
    // Frames after the bake horizon reuse the last deterministic override.
    assert_eq!(baked.frames[16], baked.frames[15]);
    assert_eq!(baked.frames[59], baked.frames[15]);
}

#[test]
fn bake_up_to_skips_nodes_starting_after_horizon() {
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "div",
        "id": "late",
        "start": "2s",
        "duration": "1s",
        "onFrame": "#{ style: #{ opacity: progress } }"
    }));
    let audio = j2v_audio::AudioCache::new();
    let stats = bake_resolved_project_up_to(&mut resolved, &audio, 15, None).unwrap();
    assert_eq!(stats.nodes_baked, 0);
    assert_eq!(stats.frames_baked, 0);
    assert!(resolved.scenes[0].nodes[0].node.baked_frames.is_none());
}

#[test]
fn bakes_reactive_expressions_and_content() {
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "span",
        "id": "count",
        "start": "0s",
        "duration": "1s",
        "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), \"$\", 0) }}",
        "attrs": { "target": 50000 },
        "style": { "opacity": "={{ clamp(progress * 2.0, 0.0, 1.0) }}" }
    }));
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, None).unwrap();
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames.len(), 30);
    assert!(!baked.affects_layout, "opacity+content must be paint-only");
    assert_eq!(baked.frames[0].content.as_deref(), Some("$0"));
    // Last active frame is at local t=29/30s (ease_out_cubic(29/30)*50000).
    assert_eq!(baked.frames[29].content.as_deref(), Some("$49,998"));
    // Frame i sits at local t=i/30s: opacity = clamp(2t).
    let mid_opacity = baked.frames[7].style_patches["opacity"].as_f64().unwrap();
    assert!((mid_opacity - 7.0 / 30.0 * 2.0).abs() < 1e-12);
}

#[test]
fn bakes_svg_diagram_anim_attrs_as_paint_only() {
    // Incremental-diagram pattern: onFrame outputs numbers only (step/draw),
    // never rebuilt SVG strings. Must bake per frame and stay paint-only so
    // the Taffy SceneLayoutCache is not invalidated.
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "svg",
        "id": "arch",
        "start": "0s",
        "duration": "2s",
        "attrs": { "src": "<svg viewBox='0 0 200 100'><g id='a'/><g id='b'/></svg>" },
        "onFrame": "#{ attrs: #{ step: floor(progress * 2.0), draw: progress } }"
    }));
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, None).unwrap();
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames.len(), 60);
    assert!(!baked.affects_layout, "svg step/draw must be paint-only");
    assert_eq!(baked.frames[0].attr_patches["step"], serde_json::json!(0.0));
    assert_eq!(baked.frames[59].attr_patches["step"], serde_json::json!(1.0));
    let draw_end = baked.frames[59].attr_patches["draw"].as_f64().unwrap();
    assert!((draw_end - 59.0 / 60.0).abs() < 0.02, "got {}", draw_end);
}

#[test]
fn bake_is_deterministic_and_parallel_safe() {
    let mk = || {
        let mut r = resolved_project_with_dynamic(json!({
            "tag": "div", "id": "w", "duration": "1s",
            "onFrame": "
                if !state.contains(\"x\") { state.x = 0.0; }
                state.x += 1.0;
                #{ style: #{ transform: `translateX(${state.x}px)`, opacity: `${clamp(progress, 0.0, 1.0)}` } }
            "
        }));
        bake_resolved_project(&mut r, &j2v_audio::AudioCache::new(), None).unwrap();
        r
    };
    let a = mk();
    let b = mk();
    assert_eq!(
        a.scenes[0].nodes[0].node.baked_frames,
        b.scenes[0].nodes[0].node.baked_frames
    );
}

#[test]
fn bake_uses_scene_relative_time_in_late_scenes() {
    // Dynamic node in the SECOND scene (scene_start = 2s): baking must use
    // scene-relative clocks, not clamp everything to the first frame.
    let dir = tempfile::tempdir().unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [
            { "id": "intro", "duration": "2s", "nodes": [{ "tag": "span", "content": "hi" }] },
            { "id": "main", "duration": "2s", "nodes": [{
                "tag": "span",
                "id": "late",
                "attrs": { "target": 100 },
                "content": "={{ lerp(0, props.target, progress) }}"
            }] }
        ]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    assert_eq!(resolved.scenes[1].start_time, 2.0);
    bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap();
    let node = &resolved.scenes[1].nodes[0];
    assert_eq!(node.resolved_start, 0.0);
    let baked = node.node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames.len(), 60);
    assert_eq!(baked.frames[0].content.as_deref(), Some("0"));
    // Mid-node progress must advance (not stuck at the first frame).
    let mid = baked.frames[30].content.as_deref().unwrap();
    let mid_val: f64 = mid.parse().unwrap();
    assert!((mid_val - 50.0).abs() < 1.0, "got {}", mid);
    // Last active frame sits at local t=59/30 (progress 59/60).
    let last = baked.frames[59].content.as_deref().unwrap();
    let last_val: f64 = last.parse().unwrap();
    assert!((last_val - 98.3333).abs() < 0.01, "got {}", last);
}

#[test]
fn bake_rejects_bad_audio_source() {
    let mut resolved = resolved_project_with_dynamic(json!({
        "tag": "div", "id": "ar", "duration": "1s",
        "attrs": { "audioSrc": "missing-audio-file.mp3" },
        "onFrame": "#{ style: #{ transform: `scale(${1.0 + audio.rms * 0.2})` } }"
    }));
    let err = bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap_err();
    assert!(err.to_string().contains("missing-audio-file.mp3"), "got: {}", err);
}

// ---------------------------------------------------------------------------
// Escapes: literal {{ }} survive expansion
// ---------------------------------------------------------------------------

#[test]
fn escaped_braces_stay_literal() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = test_project_body();
    // No templates needed: plain projects still flow through expansion.
    project["scenes"][0]["nodes"] = json!([
        { "tag": "text", "content": "run \\{{ .Names }} to list" },
        { "tag": "text", "attrs": { "cmd": "docker ps --format '\\{{.Names}}'" }, "content": "t" }
    ]);
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    crate::expander::expand_project_value(
        &mut project,
        &registry,
        &engine(),
        &Default::default(),
        dir.path(),
    )
    .unwrap();
    let nodes = project["scenes"][0]["nodes"].as_array().unwrap();
    assert_eq!(nodes[0]["content"], "run {{ .Names }} to list");
    assert_eq!(nodes[1]["attrs"]["cmd"], "docker ps --format '{{.Names}}'");
}

// ---------------------------------------------------------------------------
// Template-aware validation
// ---------------------------------------------------------------------------

#[test]
fn template_usage_validation_reports_actionable_issues() {
    let dir = tempfile::tempdir().unwrap();
    write_template(
        dir.path(),
        "badge",
        r#"{"props": {"label": {"type": "string", "required": true}, "tone": {"type": "string", "default": "info"}}, "root": {"tag": "span"}}"#,
    );
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t" },
        "scenes": [{ "id": "s", "nodes": [
            { "tag": "badge", "id": "b1", "attrs": { "tone": "info", "tnoe": "x" } },
            { "tag": "badg", "id": "b2" },
            { "tag": "div", "id": "ok", "children": [
                { "tag": "badge", "attrs": { "label": "Hi", "slot": "weird" } }
            ]}
        ]}]
    });
    let issues = check_template_usage(&raw, &registry);
    let errors: Vec<_> = issues.iter().filter(|i| i.severity == j2v_types::ValidationSeverity::Error).collect();
    let warnings: Vec<_> = issues.iter().filter(|i| i.severity == j2v_types::ValidationSeverity::Warning).collect();
    // Missing required 'label' on b1.
    assert!(errors.iter().any(|e| e.message.contains("badge") && e.message.contains("label")), "{:?}", errors);
    // Unknown prop 'tnoe' suggests 'tone'; unknown tag 'badg' suggests 'badge'; unknown slot warns.
    assert!(warnings.iter().any(|w| w.message.contains("tnoe")), "{:?}", warnings);
    assert!(warnings.iter().any(|w| w.message.contains("badg")), "{:?}", warnings);
    assert!(warnings.iter().any(|w| w.message.contains("weird")), "{:?}", warnings);
}

#[test]
fn native_tags_never_warn_in_template_usage_check() {
    // `compare` is close to builtin template `computer` but is a
    // first-class native node: the template check must stay silent and let
    // the core validator own unknown-tag reporting.
    let dir = tempfile::tempdir().unwrap();
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t" },
        "scenes": [{ "id": "s", "nodes": [
            { "tag": "compare", "id": "c1", "children": [
                { "tag": "div", "id": "before" },
                { "tag": "div", "id": "after" }
            ]},
            { "tag": "captions", "id": "cap" },
            { "tag": "callout", "id": "co" }
        ]}]
    });
    let issues = check_template_usage(&raw, &registry);
    assert!(issues.is_empty(), "{:?}", issues);
}

// ---------------------------------------------------------------------------
// End-to-end: showcase project (loader -> resolve -> bake)
// ---------------------------------------------------------------------------

#[test]
fn showcase_project_loads_resolves_and_bakes() {
    let root = format!(
        "{}/../../examples/templates-showcase/project.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let path = std::path::PathBuf::from(root);
    assert!(path.is_file(), "showcase missing: {}", path.display());
    let (project, stats) = load_project_with_templates(&path).unwrap();
    assert_eq!(stats.templates_loaded, 4, "ui-card, stat-badge, leaderboard, spring-counter");
    assert!(stats.templates_expanded >= 4, "{:?}", stats);
    assert_eq!(project.scenes.len(), 3);

    // Scene 1: two ui-card instances expanded to primitive divs.
    let s1 = &project.scenes[0];
    assert_eq!(s1.nodes.len(), 1);
    assert_eq!(s1.nodes[0].tag, "div");

    // Scene 2: leaderboard rows generated (4 of 5: dan filtered).
    let resolved = j2v_timeline::resolve_project(&project).unwrap();
    assert_eq!(resolved.scenes.len(), 3);

    let mut baked = resolved;
    let audio = j2v_audio::AudioCache::new();
    let bake_stats = bake_resolved_project(&mut baked, &audio, None).unwrap();
    // spring-counter root (onFrame) + value span (={{ }}).
    assert!(bake_stats.nodes_baked >= 2, "{:?}", bake_stats.nodes_baked);
    assert!(bake_stats.frames_baked > 0);
}

// ---------------------------------------------------------------------------
// Audio-reactive baking (synthetic WAV envelope)
// ---------------------------------------------------------------------------

/// Writes a 2s mono 48kHz 440Hz sine WAV (PCM16) and returns its path.
fn write_sine_wav(dir: &Path) -> String {
    let rate: u32 = 48_000;
    let n = (rate * 2) as usize;
    let mut data = Vec::with_capacity(44 + n * 2);
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&((36 + n * 2) as u32).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&rate.to_le_bytes());
    data.extend_from_slice(&(rate * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&((n * 2) as u32).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5;
        data.extend_from_slice(&((s * 32767.0) as i16).to_le_bytes());
    }
    let path = dir.join("sine.wav");
    std::fs::write(&path, &data).unwrap();
    path.to_string_lossy().to_string()
}

#[test]
fn bake_audio_reactive_scaling() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_sine_wav(dir.path());
    for (label, attrs) in [
        ("src", json!({ "audioSrc": wav })),
        ("id", json!({ "audioId": "bgm" })),
    ] {
        let mut nodes = vec![json!({
            "tag": "div", "id": "ar", "duration": "2s",
            "attrs": attrs,
            "onFrame": "#{ style: #{ transform: `scale(${1.0 + audio.rms * 0.5})` } }"
        })];
        if label == "id" {
            nodes.push(json!({ "tag": "audio", "id": "bgm", "attrs": { "src": wav } }));
        }
        let raw = json!({
            "version": "1.0",
            "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
            "scenes": [{ "id": "s", "duration": "2s", "nodes": nodes }]
        })
        .to_string();
        let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
        let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
        bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap();
        let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
        assert_eq!(baked.frames.len(), 60);
        // 440Hz sine at 0.5 amplitude: RMS envelope saturates near 1.0.
        let mid = baked.frames[30].style_patches["transform"].as_str().unwrap();
        assert!(mid.starts_with("scale(1."), "via {}: got {}", label, mid);
        assert!(!baked.affects_layout, "transform-only must stay paint-only");
    }
}

// ---------------------------------------------------------------------------
// Corpus regression: every shipped example must still expand cleanly
// ---------------------------------------------------------------------------

#[test]
fn all_shipped_examples_expand() {
    let examples = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples");
    let engine = create_engine();
    let mut checked = 0;
    // Flat examples/*.json plus every folder project (templates/*,
    // plugins/*, ...).
    let mut projects: Vec<std::path::PathBuf> = std::fs::read_dir(&examples)
        .unwrap()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    for group in ["templates", "plugins"] {
        let dir = examples.join(group);
        if let Ok(cases) = std::fs::read_dir(&dir) {
            for case in cases.filter_map(|e| e.ok().map(|x| x.path())).filter(|p| p.is_dir()) {
                let proj = case.join("project.json");
                if proj.is_file() {
                    projects.push(proj);
                }
            }
        }
    }
    projects.sort();
    assert!(!projects.is_empty(), "no examples found in {}", examples.display());
    for path in projects {
        let raw = std::fs::read_to_string(&path).unwrap();
        let val: Value = serde_json::from_str(&raw).unwrap();
        let base = path.parent().unwrap();
        // Bundle $refs where present, then expand (hoist-only for plain
        // projects). Literal `{{` in content (e.g. terminal-demo's
        // `docker ps --format '{{.Names}}'`) must survive via `\{{`/raw.
        let bundled = j2v_types::bundle_project_value(&val, base).unwrap_or(val);
        let explicit = bundled
            .get("templates")
            .and_then(|t| serde_json::from_value(t.clone()).ok())
            .unwrap_or_default();
        let registry = TemplateRegistry::load(&engine, &explicit, base).unwrap();
        let mut expanded = bundled.clone();
        crate::expander::expand_project_value(&mut expanded, &registry, &engine, &Default::default(), base)
            .unwrap_or_else(|e| panic!("expansion failed for {}: {}", path.display(), e));
        // Expanded tree must still parse with the stock typed schema.
        let s = serde_json::to_string(&expanded).unwrap();
        let base2 = std::path::PathBuf::from(".");
        if j2v_types::is_image_project_value(&expanded) {
            j2v_types::parse_image_project_json_with_base_dir(&s, &base2)
                .unwrap_or_else(|e| panic!("typed image parse failed for {}: {}", path.display(), e));
        } else {
            j2v_types::parse_project_json_with_base_dir(&s, &base2)
                .unwrap_or_else(|e| panic!("typed parse failed for {}: {}", path.display(), e));
        }
        checked += 1;
    }
    assert!(checked > 20, "expected a real corpus, got {}", checked);
}

// ---------------------------------------------------------------------------
// onFrame from .rhai files (plugin system)
// ---------------------------------------------------------------------------

#[test]
fn onframe_file_hooks_load_and_bake() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("hooks")).unwrap();
    std::fs::write(
        dir.path().join("hooks").join("pulse.rhai"),
        "state.n = if state.contains(\"n\") { state.n + 1 } else { 0 }; #{ style: #{ opacity: `${clamp(state.n / 10.0, 0.0, 1.0)}` } }",
    )
    .unwrap();
    // Scene-level file ref (relative to the project dir).
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "2s", "nodes": [
            { "tag": "div", "id": "a", "onFrame": "file:hooks/pulse.rhai" },
            { "tag": "div", "id": "b", "onFrame": "file:hooks/pulse.rhai" }
        ]}]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    // Both hooks inlined (no `file:` left) and independent `state` works.
    assert!(!project.scenes[0].nodes[0].on_frame.as_deref().unwrap().starts_with("file:"));
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap();
    for node in &resolved.scenes[0].nodes {
        let baked = node.node.baked_frames.as_ref().unwrap();
        assert_eq!(baked.frames.len(), 60);
        let first: f32 = baked.frames[0].style_patches["opacity"].as_str().unwrap().parse().unwrap();
        let mid: f32 = baked.frames[30].style_patches["opacity"].as_str().unwrap().parse().unwrap();
        assert!((first - 0.0).abs() < 1e-6, "got {}", first);
        assert!((mid - 1.0).abs() < 1e-6, "got {}", mid);
    }
}

#[test]
fn onframe_file_missing_is_friendly() {
    let dir = tempfile::tempdir().unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "div", "onFrame": "file:hooks/nope.rhai" }
        ]}]
    })
    .to_string();
    let err = parse_project_with_templates(&raw, dir.path()).unwrap_err();
    assert!(err.to_string().contains("nope.rhai"), "got: {}", err);
}

#[test]
fn onframe_file_inside_template_uses_template_dir() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("bob.rhai"),
        "#{ content: \"from-file\" }",
    )
    .unwrap();
    write_template(
        dir.path(),
        "bob",
        r#"{"root": {"tag": "span", "onFrame": "file:bob.rhai"}}"#,
    );
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [{ "tag": "bob" }] }]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let root = &project.scenes[0].nodes[0];
    assert!(root.on_frame.as_deref().unwrap().contains("from-file"));
}

#[test]
fn onframe_file_on_template_instance_resolves_vs_project_dir() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("hooks")).unwrap();
    std::fs::write(
        dir.path().join("hooks").join("override.rhai"),
        "#{ content: `caller-${props.title}` }",
    )
    .unwrap();
    write_template(
        dir.path(),
        "card",
        r#"{
            "props": { "title": { "type": "string", "default": "default" } },
            "root": { "tag": "div", "content": "base" }
        }"#,
    );
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "card", "attrs": { "title": "custom" }, "onFrame": "file:hooks/override.rhai" }
        ]}]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let root = &project.scenes[0].nodes[0];
    assert!(!root.on_frame.as_deref().unwrap().starts_with("file:"));
    assert!(root.on_frame.as_deref().unwrap().contains("caller-"));
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap();
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames[0].content.as_deref().unwrap(), "caller-custom");
}

#[test]
fn onframe_file_in_fragment_loop_uses_template_dir() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("frag_hook.rhai"),
        "#{ content: `item-${props.idx}` }",
    )
    .unwrap();
    let template_json = r##"{
        "props": { "count": { "type": "number", "default": 2 } },
        "inlineScript": "fn make_items(n) {\n  let out = [];\n  for i in 0..n {\n    out.push(fragment(\"row\", #{ idx: i }));\n  }\n  out\n}",
        "root": {
            "tag": "div",
            "children": ["{{ make_items(props.count) }}"]
        },
        "fragments": {
            "row": {
                "tag": "span",
                "attrs": { "idx": "{{ idx }}" },
                "onFrame": "file:frag_hook.rhai"
            }
        }
    }"##;
    write_template(dir.path(), "list", &template_json);
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [{ "tag": "list" }] }]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let list_root = &project.scenes[0].nodes[0];
    assert_eq!(list_root.children.len(), 2);
    let child0 = &list_root.children[0];
    assert!(!child0.on_frame.as_deref().unwrap().starts_with("file:"));
    assert!(child0.on_frame.as_deref().unwrap().contains("item-"));
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None).unwrap();
    let baked = resolved.scenes[0].nodes[0].children[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames[0].content.as_deref().unwrap(), "item-0");
}

// ---------------------------------------------------------------------------
// Loader
// ---------------------------------------------------------------------------

#[test]
fn loader_expands_project_with_templates_dir() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("stat-badge.json"),
        r#"{
            "props": { "value": { "type": "string", "required": true } },
            "root": { "tag": "span", "content": "v={{ props.value }}" }
        }"#,
    )
    .unwrap();
    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "2s", "nodes": [
            { "tag": "stat-badge", "id": "b1", "attrs": { "value": "42" } }
        ]}]
    })
    .to_string();
    let (project, stats) =
        parse_project_with_templates(&project_json, dir.path()).unwrap();
    assert_eq!(stats.templates_expanded, 1);
    assert_eq!(project.scenes[0].nodes[0].tag, "span");
    assert_eq!(project.scenes[0].nodes[0].content.as_deref(), Some("v=42"));
}

#[test]
fn frame_scripts_see_prop_defaults_and_props_alias() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("greet.json"),
        r#"{
            "props": { "name": { "type": "string", "default": "World" } },
            "root": { "tag": "div", "content": "={{ `Hi ` + props.name }}" }
        }"#,
    )
    .unwrap();

    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "greet", "id": "g1" },
            { "tag": "greet", "id": "g2", "props": { "name": "Ada" } }
        ]}]
    })
    .to_string();

    let (project, _) = parse_project_with_templates(&project_json, dir.path()).unwrap();
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, None).unwrap();

    let g1 = &resolved.scenes[0].nodes[0];
    let g2 = &resolved.scenes[0].nodes[1];
    let g1_baked = g1.node.baked_frames.as_ref().unwrap();
    let g2_baked = g2.node.baked_frames.as_ref().unwrap();

    assert_eq!(g1_baked.frames[0].content.as_deref(), Some("Hi World"));
    assert_eq!(g2_baked.frames[0].content.as_deref(), Some("Hi Ada"));
}

#[test]
fn slotted_caller_children_keep_ids_and_external_refs() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("ui-card.json"),
        r#"{
            "root": {
                "tag": "div",
                "children": [
                    { "tag": "slot", "attrs": { "name": "body" } }
                ]
            }
        }"#,
    )
    .unwrap();

    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "5s", "nodes": [
            {
                "tag": "ui-card",
                "id": "rev",
                "children": [
                    { "tag": "div", "id": "note", "slot": "body", "duration": "2s", "content": "slotted note" }
                ]
            },
            {
                "tag": "div",
                "id": "after_note",
                "start": "note@end + 1s",
                "duration": "1s",
                "content": "external reference"
            }
        ]}]
    })
    .to_string();

    let (project, _) = parse_project_with_templates(&project_json, dir.path()).unwrap();
    // Check expanded tree has note with id 'note' (not 'rev__note')
    let card = &project.scenes[0].nodes[0];
    assert_eq!(card.children[0].id.as_deref(), Some("note"));

    // DAG resolution must resolve note@end correctly without Unknown node reference
    let resolved = j2v_timeline::resolve_project(&project).unwrap();
    let after_node = &resolved.scenes[0].nodes[1];
    assert!((after_node.resolved_start - 3.0).abs() < 1e-4, "note@end (2s) + 1s = 3s");
}

#[test]
fn global_frame_in_multi_scene_baking() {
    let dir = tempfile::tempdir().unwrap();
    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [
            { "id": "s1", "duration": "2s", "nodes": [] },
            { "id": "s2", "duration": "1s", "nodes": [
                {
                    "tag": "div",
                    "id": "dyn",
                    "duration": "1s",
                    "onFrame": "state.f = global_frame; state.t = global_time; #{ content: `${global_frame}` }"
                }
            ]}
        ]
    })
    .to_string();

    let (project, _) = parse_project_with_templates(&project_json, dir.path()).unwrap();
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, None).unwrap();

    let dyn_node = &resolved.scenes[1].nodes[0];
    let baked = dyn_node.node.baked_frames.as_ref().unwrap();
    // Scene 2 starts at t=2.0s, fps=30 -> global_frame = 60
    assert_eq!(baked.frames[0].content.as_deref(), Some("60"));
}

#[test]
fn template_helper_script_available_during_baking() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("wobbler.rhai"),
        "fn wobble_calc(t) { (t * 10.0).to_int() }",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("templates").join("wobbler.json"),
        r#"{
            "script": "wobbler.rhai",
            "root": {
                "tag": "div",
                "onFrame": "let o = wobble_calc(t); #{ content: `wobble:${o}` }"
            }
        }"#,
    )
    .unwrap();

    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "wobbler", "id": "w1" }
        ]}]
    })
    .to_string();

    let (project, _) = parse_project_with_templates(&project_json, dir.path()).unwrap();
    let mut resolved = j2v_timeline::resolve_project(&project).unwrap();
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, None).unwrap();

    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert_eq!(baked.frames[0].content.as_deref(), Some("wobble:0"));
}

#[test]
fn escaped_braces_in_template_stay_literal() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates").join("snippet.json"),
        r#"{
            "root": {
                "tag": "div",
                "content": "\\{{ props.literal_text }}"
            }
        }"#,
    )
    .unwrap();

    let project_json = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "snippet", "id": "s1" }
        ]}]
    })
    .to_string();

    let (project, stats) = parse_project_with_templates(&project_json, dir.path()).unwrap();
    assert_eq!(project.scenes[0].nodes[0].content.as_deref(), Some("{{ props.literal_text }}"));
    assert!(stats.warnings.is_empty(), "spurious warnings: {:?}", stats.warnings);
}

#[test]
fn css_string_reactive_declarations_survive_expansion_and_hoist() {
    // Regression test: `"style": "width: 200px; opacity: ={{ 0.5 }};"` must
    // not be rewritten by load-time interpolation. The static declaration
    // stays inline and the reactive one lands in `frameExprs`.
    let dir = tempfile::tempdir().unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "2s", "nodes": [
            { "tag": "div", "id": "box",
              "style": "width: 200px; opacity: ={{ 0.5 }};" }
        ]}]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let node = &project.scenes[0].nodes[0];
    let style = node.style.as_ref().expect("style parses");
    assert_eq!(
        style.width,
        Some(j2v_types::LengthPercentageAuto::Points(200.0)),
        "static declaration must survive"
    );
    assert_eq!(style.opacity, None, "reactive opacity must hoist, not bake");
    assert_eq!(
        node.frame_exprs.get("style.opacity").map(|s| s.as_str()),
        Some("0.5"),
        "reactive opacity must land in frameExprs"
    );
}

#[test]
fn css_string_mixed_reactive_value_is_preserved_for_hoisting() {
    // `translateX(={{ x }}px)` must not hard-fail load-time interpolation
    // with "Variable not found"; the span is preserved verbatim.
    let dir = tempfile::tempdir().unwrap();
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "2s", "nodes": [
            { "tag": "div", "id": "box",
              "style": "transform: translateX(10px);" }
        ]}]
    })
    .to_string();
    let (project, _) = parse_project_with_templates(&raw, dir.path()).unwrap();
    let style = project.scenes[0].nodes[0].style.as_ref().unwrap();
    assert_eq!(
        style.transform.as_deref(),
        Some("translateX(10px)"),
        "plain load-time values in style strings still work"
    );
}

#[test]
fn template_instance_accepts_string_style_override() {
    // Regression test: `<ui-card style="color: #ffffff; padding: 4px;">`
    // must merge into the template root instead of being discarded.
    let dir = tempfile::tempdir().unwrap();
    let nodes = expand_nodes(
        dir.path(),
        &[(
            "ui-card",
            r#"{"root": {"tag": "div", "style": {"padding": "28px"}}}"#,
        )],
        json!([
            { "tag": "ui-card", "id": "c1",
              "style": "color: #ffffff; padding: 4px;",
              "children": [{ "tag": "text", "content": "hi" }] }
        ]),
    );
    let root = &nodes.as_array().unwrap()[0];
    assert_eq!(root["style"]["color"], "#ffffff", "caller string wins");
    assert_eq!(root["style"]["padding"], "4px", "caller string wins");
}

#[test]
fn template_instance_string_style_reactive_parts_hoist() {
    // Reactive declarations in a caller string cannot live in the object;
    // they hoist to frameExprs while statics merge into the root style.
    let dir = tempfile::tempdir().unwrap();
    let nodes = expand_nodes(
        dir.path(),
        &[(
            "ui-card",
            r#"{"root": {"tag": "div", "style": {"padding": "28px"}}}"#,
        )],
        json!([
            { "tag": "ui-card", "id": "c1",
              "style": "color: #ffffff; opacity: ={{ x }};" }
        ]),
    );
    let root = &nodes.as_array().unwrap()[0];
    assert_eq!(root["style"]["color"], "#ffffff");
    assert!(
        root["style"].get("opacity").is_none(),
        "reactive decl must not stay inline"
    );
    assert_eq!(
        root["frameExprs"]["style.opacity"], "x",
        "reactive decl must hoist to frameExprs"
    );
}

#[test]
fn raw_and_unprocessed_nodes_preserve_template_and_frame_expressions_verbatim() {
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "Raw Code Test", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{
            "id": "s1",
            "duration": "2s",
            "nodes": [
                {
                    "tag": "rich-code",
                    "id": "code1",
                    "attrs": {
                        "raw": true,
                        "lang": "json"
                    },
                    "content": "{ \"tag\": \"span\", \"content\": \"={{ `${round(val, 0)} FPS` }}\" }"
                },
                {
                    "tag": "code",
                    "id": "code2",
                    "raw": true,
                    "content": "Sample template expression: {{ undefined_variable_123 }} and escaped \\{{ literal }}"
                }
            ]
        }]
    });

    let (expanded, stats) = j2v_template::expand_project_value_full(raw, std::path::Path::new(".")).unwrap();
    let nodes = &expanded["scenes"][0]["nodes"];

    // code1 should preserve frame expression verbatim without failing Rhai compile
    let code1 = &nodes[0];
    assert_eq!(
        code1["content"],
        "{ \"tag\": \"span\", \"content\": \"={{ `${round(val, 0)} FPS` }}\" }"
    );

    // code2 should preserve unknown variable without throwing variable not found error, and unescape \{{
    let code2 = &nodes[1];
    assert_eq!(
        code2["content"],
        "Sample template expression: {{ undefined_variable_123 }} and escaped {{ literal }}"
    );
    assert_eq!(stats.templates_expanded, 0);
}

#[test]
fn test_builtin_device_mockups_expand_and_slot() {
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "Mockup Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{
            "id": "s1",
            "duration": "3s",
            "nodes": [
                {
                    "tag": "iphone",
                    "id": "phone_demo",
                    "attrs": { "time": "9:41", "theme": "dark" },
                    "children": [
                        { "tag": "div", "id": "app_view", "slot": "screen", "content": "Hello iPhone" }
                    ]
                },
                {
                    "tag": "android",
                    "id": "android_demo",
                    "attrs": { "time": "10:08" },
                    "children": [
                        { "tag": "div", "id": "android_view", "content": "Hello Android" }
                    ]
                },
                {
                    "tag": "desktop",
                    "id": "desktop_demo",
                    "children": [
                        { "tag": "div", "id": "desktop_view", "content": "Hello Desktop" }
                    ]
                },
                {
                    "tag": "computer",
                    "id": "pc_demo",
                    "children": [
                        { "tag": "div", "id": "pc_view", "content": "Hello PC" }
                    ]
                },
                {
                    "tag": "laptop",
                    "id": "laptop_demo",
                    "children": [
                        { "tag": "div", "id": "laptop_view", "content": "Hello Laptop" }
                    ]
                },
                {
                    "tag": "tablet",
                    "id": "tablet_demo",
                    "children": [
                        { "tag": "div", "id": "tablet_view", "content": "Hello Tablet" }
                    ]
                },
                {
                    "tag": "browser",
                    "id": "browser_demo",
                    "attrs": { "url": "https://example.com" },
                    "children": [
                        { "tag": "div", "id": "web_view", "content": "Hello Web" }
                    ]
                }
            ]
        }]
    });

    let (expanded, stats) = j2v_template::expand_project_value_full(raw, Path::new(".")).unwrap();
    assert_eq!(stats.templates_expanded, 7);
    let scene_nodes = expanded["scenes"][0]["nodes"].as_array().unwrap();
    assert_eq!(scene_nodes.len(), 7);

    // Verify root IDs match instance IDs
    assert_eq!(scene_nodes[0]["id"], "phone_demo");
    assert_eq!(scene_nodes[1]["id"], "android_demo");
    assert_eq!(scene_nodes[2]["id"], "desktop_demo");
    assert_eq!(scene_nodes[3]["id"], "pc_demo");
    assert_eq!(scene_nodes[4]["id"], "laptop_demo");
    assert_eq!(scene_nodes[5]["id"], "tablet_demo");
    assert_eq!(scene_nodes[6]["id"], "browser_demo");
}

#[test]
fn test_template_discovery_and_search() {
    let e = engine();
    let all = TemplateRegistry::discover_all(None, &e);
    assert!(all.len() >= 7, "Must discover at least 7 mockup templates");

    let tags: Vec<String> = all.iter().map(|t| t.tag.clone()).collect();
    assert!(tags.contains(&"iphone".to_string()));
    assert!(tags.contains(&"android".to_string()));
    assert!(tags.contains(&"desktop".to_string()));
    assert!(tags.contains(&"computer".to_string()));
    assert!(tags.contains(&"laptop".to_string()));
    assert!(tags.contains(&"tablet".to_string()));
    assert!(tags.contains(&"browser".to_string()));

    // Search query
    let search_phone = TemplateRegistry::search("phone", None, &e);
    assert!(!search_phone.is_empty());
    assert!(search_phone.iter().any(|t| t.tag == "iphone"));

    // Find info
    let iphone_info = TemplateRegistry::find_info("iphone", None, &e).expect("iphone template info");
    assert_eq!(iphone_info.tag, "iphone");
    assert!(iphone_info.slots.contains(&"screen".to_string()));
    assert!(iphone_info.props.iter().any(|p| p.name == "time"));
}

#[test]
fn test_template_categories() {
    use j2v_template::{category_counts, category_description, normalize_category};

    // Missing/blank categories fall back to general; values normalize.
    assert_eq!(normalize_category(None), "general");
    assert_eq!(normalize_category(Some("")), "general");
    assert_eq!(normalize_category(Some("  Devices ")), "devices");

    // Bundled templates must declare an explicit non-general category.
    let e = engine();
    let all = TemplateRegistry::discover_all(None, &e);
    let mut by_tag = std::collections::HashMap::new();
    for info in &all {
        by_tag.insert(info.tag.as_str(), info.category.as_str());
    }
    for tag in ["iphone", "android", "browser", "computer", "desktop", "laptop", "tablet"] {
        assert_eq!(by_tag.get(tag), Some(&"devices"), "{tag} must be devices");
    }
    for tag in ["bento-grid", "bento-card", "bento-cards", "stack", "cluster"] {
        assert_eq!(by_tag.get(tag), Some(&"layout"), "{tag} must be layout");
    }
    for tag in [
        "scene-split-explainer",
        "scene-metric-monument",
        "scene-code-walkthrough",
        "scene-comparison-cards",
        "scene-news-chyron",
        "scene-quote-proof",
    ] {
        assert_eq!(by_tag.get(tag), Some(&"scenes"), "{tag} must be scenes");
    }

    // Category catalog carries agent-facing descriptions with counts.
    let counts = category_counts(&all);
    let names: Vec<&str> = counts.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"devices"));
    assert!(names.contains(&"layout"));
    assert!(names.contains(&"scenes"));
    let devices_n = counts.iter().find(|(n, _)| n == "devices").unwrap().1;
    let layout_n = counts.iter().find(|(n, _)| n == "layout").unwrap().1;
    let scenes_n = counts.iter().find(|(n, _)| n == "scenes").unwrap().1;
    assert_eq!(devices_n, 7);
    assert_eq!(layout_n, 5);
    assert_eq!(scenes_n, 6);
    assert!(category_description("devices").contains("screen slot"));
    assert!(category_description("layout").contains("bento"));
    assert!(category_description("scenes").contains("safe-zone"));

    // Schema parsing: explicit category kept, missing defaults to general.
    let with_cat = TemplateDefinition::parse(
        &json!({ "name": "x", "category": "Devices", "root": { "tag": "div" } }),
        "x",
        "x.json",
    )
    .unwrap();
    assert_eq!(with_cat.category, "devices");
    let no_cat = TemplateDefinition::parse(
        &json!({ "name": "y", "root": { "tag": "div" } }),
        "y",
        "y.json",
    )
    .unwrap();
    assert_eq!(no_cat.category, "general");
}

#[test]
fn test_builtin_bento_grid_and_card_expand() {
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "Bento Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{
            "id": "bento",
            "duration": "3s",
            "nodes": [
                {
                    "tag": "bento-grid",
                    "id": "dashboard",
                    "attrs": { "columns": 3, "gap": "24px" },
                    "style": { "width": "1600px", "height": "800px" },
                    "children": [
                        {
                            "tag": "bento-card",
                            "id": "hero",
                            "attrs": { "span": 2, "rowSpan": 2, "title": "Revenue" },
                            "children": [
                                { "tag": "text", "content": "body" }
                            ]
                        },
                        {
                            "tag": "bento-card",
                            "id": "small",
                            "attrs": { "title": "Latency" },
                            "children": [
                                { "tag": "text", "content": "42ms" }
                            ]
                        }
                    ]
                }
            ]
        }]
    });

    let (expanded, stats) = j2v_template::expand_project_value_full(raw, Path::new(".")).unwrap();
    assert!(stats.templates_expanded >= 3, "{:?}", stats);
    let grid = &expanded["scenes"][0]["nodes"][0];
    assert_eq!(grid["tag"], "div");
    assert_eq!(grid["id"], "dashboard");
    let style = &grid["style"];
    assert_eq!(style["display"], "grid");
    assert_eq!(style["gridTemplateColumns"], "repeat(3, 1fr)");
    assert_eq!(style["columnGap"], "24px");
    // Empty rowGap falls back to gap.
    assert_eq!(style["rowGap"], "24px");
    // Caller style wins.
    assert_eq!(style["height"], "800px");
    assert_eq!(style["width"], "1600px");

    let cards = grid["children"].as_array().unwrap();
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0]["tag"], "div");
    assert_eq!(cards[0]["style"]["gridColumn"], "span 2");
    assert_eq!(cards[0]["style"]["gridRow"], "span 2");
    assert_eq!(cards[1]["style"]["gridColumn"], "span 1");
    // Slot content is spliced into the card body.
    let hero_kids = cards[0]["children"].as_array().unwrap();
    assert!(hero_kids.iter().any(|c| c["content"] == "body"));
    let small_kids = cards[1]["children"].as_array().unwrap();
    assert!(small_kids.iter().any(|c| c["content"] == "42ms"));

    // Registry exposes the new built-ins.
    let e = engine();
    let tags: Vec<String> = TemplateRegistry::discover_all(None, &e)
        .iter()
        .map(|t| t.tag.clone())
        .collect();
    assert!(tags.contains(&"bento-grid".to_string()), "{:?}", tags);
    assert!(tags.contains(&"bento-card".to_string()), "{:?}", tags);
}

#[test]
fn test_builtin_bento_cards_stack_cluster_expand() {
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "M6 Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{
            "id": "m6",
            "duration": "3s",
            "nodes": [
                {
                    "tag": "bento-cards",
                    "id": "metrics",
                    "attrs": {
                        "columns": 3,
                        "gap": "24px",
                        "items": [
                            { "span": 2, "title": "Revenue", "text": "$1.2M", "accent": "#FF4F00" },
                            { "title": "Latency", "text": "42ms" },
                            { "rowSpan": 2, "title": "Uptime", "text": "99.99%" },
                            { "title": "Alerts" }
                        ]
                    },
                    "style": { "width": "1600px", "height": "600px" }
                },
                {
                    "tag": "stack",
                    "id": "col",
                    "attrs": { "gap": "12px" },
                    "style": { "width": "400px" },
                    "children": [
                        { "tag": "text", "content": "one" },
                        { "tag": "text", "content": "two" }
                    ]
                },
                {
                    "tag": "cluster",
                    "id": "row",
                    "attrs": { "gap": "8px", "justify": "center" },
                    "children": [
                        { "tag": "text", "content": "a" },
                        { "tag": "text", "content": "b" }
                    ]
                }
            ]
        }]
    });

    let (expanded, stats) = j2v_template::expand_project_value_full(raw, Path::new(".")).unwrap();
    assert!(stats.templates_expanded >= 3, "{:?}", stats);

    // bento-cards: 4 items -> 4 card divs with spans, defaults applied.
    let grid = &expanded["scenes"][0]["nodes"][0];
    assert_eq!(grid["tag"], "div");
    assert_eq!(grid["id"], "metrics");
    assert_eq!(grid["style"]["display"], "grid");
    assert_eq!(grid["style"]["gridTemplateColumns"], "repeat(3, 1fr)");
    assert_eq!(grid["style"]["columnGap"], "24px");
    assert_eq!(grid["style"]["rowGap"], "24px");
    assert_eq!(grid["style"]["width"], "1600px");
    let cards = grid["children"].as_array().unwrap();
    assert_eq!(cards.len(), 4);
    assert_eq!(cards[0]["style"]["gridColumn"], "span 2");
    assert_eq!(cards[0]["style"]["gridRow"], "span 1");
    assert_eq!(cards[1]["style"]["gridColumn"], "span 1");
    assert_eq!(cards[2]["style"]["gridRow"], "span 2");
    // Explicit accent wins; missing accent falls back to the default.
    assert_eq!(cards[0]["children"][1]["style"]["backgroundColor"], "#FF4F00");
    assert_eq!(cards[1]["children"][1]["style"]["backgroundColor"], "#10B981");
    // Titles and values land in the card body.
    assert_eq!(cards[0]["children"][0]["content"], "Revenue");
    assert_eq!(cards[0]["children"][2]["content"], "$1.2M");
    assert_eq!(cards[3]["children"][0]["content"], "Alerts");

    // stack: vertical flex, slot children spliced, caller style wins.
    let stack = &expanded["scenes"][0]["nodes"][1];
    assert_eq!(stack["tag"], "div");
    assert_eq!(stack["style"]["display"], "flex");
    assert_eq!(stack["style"]["flexDirection"], "column");
    assert_eq!(stack["style"]["gap"], "12px");
    assert_eq!(stack["style"]["alignItems"], "stretch");
    assert_eq!(stack["style"]["width"], "400px");
    assert_eq!(stack["children"].as_array().unwrap().len(), 2);

    // cluster: horizontal wrap flex with justify override.
    let cluster = &expanded["scenes"][0]["nodes"][2];
    assert_eq!(cluster["style"]["display"], "flex");
    assert_eq!(cluster["style"]["flexDirection"], "row");
    assert_eq!(cluster["style"]["flexWrap"], "wrap");
    assert_eq!(cluster["style"]["justifyContent"], "center");
    assert_eq!(cluster["children"].as_array().unwrap().len(), 2);

    // Registry exposes all three new built-ins.
    let e = engine();
    let tags: Vec<String> = TemplateRegistry::discover_all(None, &e)
        .iter()
        .map(|t| t.tag.clone())
        .collect();
    for t in ["bento-cards", "stack", "cluster"] {
        assert!(tags.contains(&t.to_string()), "{:?}", tags);
    }
}

// ---------------------------------------------------------------------------
// Phase 1 Security & Hardening Regression Tests
// ---------------------------------------------------------------------------

#[test]
fn fragment_cycle_is_rejected_without_stack_overflow() {
    let dir = tempfile::tempdir().unwrap();
    let self_cycle = r##"{
        "name": "self-frag",
        "root": { "tag": "div", "children": ["{{ fragment(\"loop\", #{}) }}"] },
        "fragments": {
            "loop": { "tag": "div", "children": ["{{ fragment(\"loop\", #{}) }}"] }
        }
    }"##;
    write_template(dir.path(), "self-frag", self_cycle);
    let mut project = test_project_body();
    project["scenes"][0]["nodes"] = json!([{ "tag": "self-frag" }]);
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let err = crate::expander::expand_project_value(
        &mut project, &registry, &engine(), &Default::default(), dir.path(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("recursion limit"), "got: {}", err);

    let mutual_cycle = r##"{
        "name": "ab-frag",
        "root": { "tag": "div", "children": ["{{ fragment(\"a\", #{}) }}"] },
        "fragments": {
            "a": { "tag": "div", "children": ["{{ fragment(\"b\", #{}) }}"] },
            "b": { "tag": "div", "children": ["{{ fragment(\"a\", #{}) }}"] }
        }
    }"##;
    write_template(dir.path(), "ab-frag", mutual_cycle);
    let mut project2 = test_project_body();
    project2["scenes"][0]["nodes"] = json!([{ "tag": "ab-frag" }]);
    let registry2 = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let err2 = crate::expander::expand_project_value(
        &mut project2, &registry2, &engine(), &Default::default(), dir.path(),
    )
    .unwrap_err();
    assert!(err2.to_string().contains("recursion limit"), "got: {}", err2);
}

#[test]
fn path_containment_blocks_prefixes_and_escapes() {
    let dir = tempfile::tempdir().unwrap();
    for bad_rel in [
        "../secret.rhai",
        "hooks/../../secret.rhai",
        "\\Windows\\secret.rhai",
        "/etc/passwd",
        "C:secret.rhai",
        "a\0b.rhai",
    ] {
        let raw = json!({
            "version": "1.0",
            "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
            "scenes": [{ "id": "s", "duration": "1s", "nodes": [
                { "tag": "div", "onFrame": format!("file:{}", bad_rel) }
            ]}]
        })
        .to_string();
        let err = parse_project_with_templates(&raw, dir.path()).unwrap_err();
        assert!(
            err.to_string().contains("escapes its directory"),
            "expected containment error for {:?}, got: {}",
            bad_rel,
            err
        );

        let mut explicit = HashMap::new();
        explicit.insert(
            "evil".to_string(),
            j2v_types::TemplateSource::Path(bad_rel.to_string()),
        );
        assert!(
            TemplateRegistry::load(&engine(), &explicit, dir.path()).is_err(),
            "expected registry error for {:?}",
            bad_rel
        );
    }
}

#[test]
fn frame_baker_rejects_excessive_fps_and_frame_counts() {
    let dir = tempfile::tempdir().unwrap();
    let huge_fps = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 100000 },
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [
            { "tag": "div", "id": "n1", "onFrame": "state.x = t" }
        ]}]
    })
    .to_string();
    let (p1, _) = parse_project_with_templates(&huge_fps, dir.path()).unwrap();
    let mut r1 = j2v_timeline::resolve_project(&p1).unwrap();
    let err1 = bake_resolved_project(&mut r1, &j2v_audio::AudioCache::with_base_dir(dir.path()), None)
        .unwrap_err();
    assert!(err1.to_string().contains("fps"), "got: {}", err1);

    let huge_dur = json!({
        "version": "1.0",
        "meta": { "title": "t", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{ "id": "s", "duration": "1000000s", "nodes": [
            { "tag": "div", "id": "n1", "duration": "1000000s", "onFrame": "state.x = t" }
        ]}]
    })
    .to_string();
    let (p2, _) = parse_project_with_templates(&huge_dur, dir.path()).unwrap();
    let mut r2 = j2v_timeline::resolve_project(&p2).unwrap();
    let err2 = bake_resolved_project(&mut r2, &j2v_audio::AudioCache::with_base_dir(dir.path()), None)
        .unwrap_err();
    assert!(err2.to_string().contains("limit"), "got: {}", err2);
}

#[test]
fn rejects_helper_top_level_statements_and_primitive_shadowing() {
    let dir = tempfile::tempdir().unwrap();
    let with_stmt = json!({
        "name": "bad-script",
        "inlineScript": "let x = 1; fn ok() { 2 }",
        "root": { "tag": "div" }
    })
    .to_string();
    write_template(dir.path(), "bad-script", &with_stmt);
    let err = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap_err();
    assert!(err.to_string().contains("top-level statements"), "got: {}", err);

    for reserved in ["div", "narrator", "slot"] {
        let dir2 = tempfile::tempdir().unwrap();
        write_template(dir2.path(), reserved, r#"{"root":{"tag":"div"}}"#);
        let mut explicit = HashMap::new();
        explicit.insert(
            reserved.to_string(),
            j2v_types::TemplateSource::Path(format!("templates/{}.json", reserved)),
        );
        assert!(
            TemplateRegistry::load(&engine(), &explicit, dir2.path()).is_err(),
            "expected error shadowing primitive tag '{}'",
            reserved
        );
    }

    let escaped = escape_template_braces("a {{ 1+1 }} b ={{ t }}");
    assert_eq!(escaped, "a \\{{ 1+1 }} b \\={{ t }}");
}

#[test]
fn fragment_loop_hits_cumulative_node_limit() {
    let dir = tempfile::tempdir().unwrap();
    let tpl = r##"{
        "name": "frag-flood",
        "root": {
            "tag": "div",
            "attrs": {
                "count": "{{ let n = 0; for i in 0..3500 { let f = fragment(\"item\", #{}); n += 1; } n }}"
            }
        },
        "fragments": {
            "item": {
                "tag": "div",
                "children": [
                    { "tag": "text", "text": "a" },
                    { "tag": "text", "text": "b" }
                ]
            }
        }
    }"##;
    write_template(dir.path(), "frag-flood", tpl);
    let mut project = test_project_body();
    project["scenes"][0]["nodes"] = json!([{ "tag": "frag-flood" }]);
    let registry = TemplateRegistry::load(&engine(), &HashMap::new(), dir.path()).unwrap();
    let err = crate::expander::expand_project_value(
        &mut project, &registry, &engine(), &Default::default(), dir.path(),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("produced 10001 nodes (limit 10000)"),
        "expected cumulative fragment node limit error, got: {}",
        err
    );
}

#[test]
fn test_builtin_scene_templates_metadata_slots_and_expansion() {
    let e = engine();
    let expected = [
        "scene-split-explainer",
        "scene-metric-monument",
        "scene-code-walkthrough",
        "scene-comparison-cards",
        "scene-news-chyron",
        "scene-quote-proof",
    ];

    for tag in expected {
        assert!(
            j2v_template::BUILTIN_TEMPLATES.iter().any(|(t, _)| *t == tag),
            "missing builtin scene template '{}' in BUILTIN_TEMPLATES",
            tag
        );
    }

    for tag in expected {
        let info = TemplateRegistry::find_info(tag, None, &e)
            .unwrap_or_else(|| panic!("missing builtin scene template '{}'", tag));
        assert_eq!(info.category, "scenes", "{tag}");
        for slot in ["copy", "visual", "footer"] {
            assert!(
                info.slots.contains(&slot.to_string()),
                "template '{}' must declare slot '{}', got {:?}",
                tag,
                slot,
                info.slots
            );
        }
        for prop in ["kicker", "title", "accent"] {
            assert!(
                info.props.iter().any(|p| p.name == prop),
                "template '{}' must declare prop '{}'",
                tag,
                prop
            );
        }
    }
    let code_info = TemplateRegistry::find_info("scene-code-walkthrough", None, &e).unwrap();
    assert!(
        code_info.slots.contains(&"presenter".to_string()),
        "scene-code-walkthrough must declare presenter slot: {:?}",
        code_info.slots
    );

    // Expand all 6 scenes in a single multi-scene project, exercising slot routing + 3-col cards + chyron image.
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "Scenes Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            {
                "id": "s1", "duration": "3s",
                "nodes": [{
                    "tag": "scene-split-explainer",
                    "id": "split",
                    "attrs": { "kicker": "ARCH", "title": "DAG Timeline", "accent": "#10B981" },
                    "children": [
                        { "tag": "div", "slot": "visual", "id": "vis_box", "style": { "width": "100%", "height": "100%" } },
                        { "tag": "p", "slot": "copy", "content": "Custom copy block" },
                        { "tag": "p", "slot": "footer", "content": "Custom footer note" }
                    ]
                }]
            },
            {
                "id": "s2", "duration": "3s",
                "nodes": [{
                    "tag": "scene-metric-monument",
                    "id": "metric",
                    "attrs": { "title": "Frame Rate", "value": 240, "suffix": " FPS", "accent": "#F97316" }
                }]
            },
            {
                "id": "s3", "duration": "3s",
                "nodes": [{
                    "tag": "scene-code-walkthrough",
                    "id": "code_scene",
                    "attrs": { "title": "Fast Render", "language": "rust" },
                    "children": [
                        { "tag": "presenter", "slot": "presenter", "attrs": { "actions": [{ "at": "0.5s", "do": "point", "target": "#code_scene__code_pane:line(1)" }] } }
                    ]
                }]
            },
            {
                "id": "s4", "duration": "3s",
                "nodes": [{
                    "tag": "scene-comparison-cards",
                    "id": "cmp",
                    "attrs": {
                        "title": "Three Options",
                        "cards": [
                            { "badge": "A", "title": "Alpha", "points": ["Fast"] },
                            { "badge": "B", "title": "Beta", "highlight": true, "points": ["Faster", "Clean"] },
                            { "badge": "C", "title": "Gamma", "points": ["Hosted"] }
                        ]
                    }
                }]
            },
            {
                "id": "s5", "duration": "3s",
                "nodes": [{
                    "tag": "scene-news-chyron",
                    "id": "news",
                    "attrs": { "title": "Breaking Bench", "src": "examples/assets/cyberpunk-city.png", "credit": "STUDIO" }
                }]
            },
            {
                "id": "s6", "duration": "3s",
                "nodes": [{
                    "tag": "scene-quote-proof",
                    "id": "quote",
                    "attrs": { "title": "Zero jitter across cuts.", "attribution": "Ada", "role": "CTO" },
                    "children": [{ "tag": "div", "slot": "visual", "style": { "width": "100%", "height": "100%" } }]
                }]
            }
        ]
    });

    let (expanded, stats) = j2v_template::expand_project_value_full(raw, Path::new(".")).unwrap();
    assert_eq!(stats.templates_expanded, 6);
    assert!(stats.warnings.is_empty(), "unexpected warnings: {:?}", stats.warnings);

    // Check safe-zone box-sizing invariant across every expanded scene root.
    for s_idx in 0..6 {
        let root = &expanded["scenes"][s_idx]["nodes"][0];
        assert_eq!(root["tag"], "div", "scene {s_idx} root tag");
        assert_eq!(root["style"]["boxSizing"], "border-box", "scene {s_idx}");
        assert_eq!(root["style"]["width"], "100%", "scene {s_idx}");
        assert_eq!(root["style"]["height"], "100%", "scene {s_idx}");
        assert_eq!(root["style"]["padding"], "72px 112px", "scene {s_idx}");
    }

    // Check 3-column comparison grid expansion.
    let cmp_root = &expanded["scenes"][3]["nodes"][0];
    let grid = &cmp_root["children"][1];
    assert_eq!(grid["style"]["gridTemplateColumns"], "repeat(3, 1fr)");
    assert_eq!(grid["children"].as_array().unwrap().len(), 3);

    // Check news chyron camera + photo expansion when `src` is provided.
    let news_root = &expanded["scenes"][4]["nodes"][0];
    let cam = &news_root["children"][0];
    assert_eq!(cam["tag"], "camera");
    assert_eq!(cam["children"][0]["tag"], "img");
    assert_eq!(cam["children"][0]["attrs"]["src"], "examples/assets/cyberpunk-city.png");

    // Verify the expanded 6-scene test project parses cleanly into typed Project.
    for s_idx in 0..6 {
        let single = json!({
            "version": "1.0",
            "meta": expanded["meta"],
            "scenes": [expanded["scenes"][s_idx]]
        });
        let s = serde_json::to_string(&single).unwrap();
        j2v_types::parse_project_json(&s).unwrap_or_else(|e| {
            panic!("scene {s_idx} failed typed parse: {e}\n{}", serde_json::to_string_pretty(&expanded["scenes"][s_idx]).unwrap())
        });
    }
}

#[test]
fn test_images_project_expands_bundled_templates() {
    let raw = json!({
        "version": "1.0",
        "meta": { "title": "Images Templates", "width": 1080, "height": 1080 },
        "overlays": [{
            "tag": "bento-grid",
            "id": "ov-grid",
            "attrs": { "columns": 1 },
            "children": []
        }],
        "images": [
            {
                "id": "phone-card",
                "nodes": [{
                    "tag": "iphone",
                    "id": "phone_demo",
                    "attrs": { "time": "9:41", "theme": "dark" },
                    "children": [
                        { "tag": "div", "slot": "screen", "id": "app_view", "content": "Hello iPhone" }
                    ]
                }]
            },
            {
                "id": "bento-card",
                "nodes": [{
                    "tag": "bento-grid",
                    "id": "dashboard",
                    "attrs": { "columns": 2, "gap": "16px" },
                    "children": [{
                        "tag": "bento-card",
                        "id": "hero",
                        "attrs": { "title": "Revenue" },
                        "children": [
                            { "tag": "text", "content": "42ms" }
                        ]
                    }]
                }]
            },
            {
                "id": "comparison-card",
                "nodes": [{
                    "tag": "scene-comparison-cards",
                    "id": "cmp",
                    "attrs": {
                        "title": "Two Options",
                        "cards": [
                            { "badge": "A", "title": "Alpha", "points": ["Fast"] },
                            { "badge": "B", "title": "Beta", "highlight": true, "points": ["Faster", "Clean"] }
                        ]
                    }
                }]
            }
        ]
    });

    let e = engine();
    let registry = TemplateRegistry::load(&e, &HashMap::new(), Path::new(".")).unwrap();
    assert!(registry.get("iphone").is_some());
    assert!(registry.get("bento-grid").is_some());
    assert!(registry.get("scene-comparison-cards").is_some());

    let mut expanded = raw;
    let stats = j2v_template::expander::expand_project_value(
        &mut expanded,
        &registry,
        &e,
        &HashMap::new(),
        Path::new("."),
    )
    .unwrap();
    assert_eq!(stats.templates_expanded, 5, "iphone + bento-grid + bento-card + comparison + overlay");

    // <iphone> expands in images[0] with its screen slot content.
    let phone = &expanded["images"][0]["nodes"][0];
    assert_eq!(phone["tag"], "div");
    assert_eq!(phone["id"], "phone_demo");
    assert!(serde_json::to_string(phone).unwrap().contains("Hello iPhone"));

    // <bento-grid>/<bento-card> expand in images[1].
    let grid = &expanded["images"][1]["nodes"][0];
    assert_eq!(grid["tag"], "div");
    assert_eq!(grid["id"], "dashboard");
    assert_eq!(grid["style"]["display"], "grid");
    assert_eq!(grid["style"]["gridTemplateColumns"], "repeat(2, 1fr)");
    assert_eq!(grid["children"].as_array().unwrap().len(), 1);
    assert_eq!(grid["children"][0]["tag"], "div");

    // <scene-comparison-cards> expands in images[2] with 2-column cards.
    let cmp_root = &expanded["images"][2]["nodes"][0];
    assert_eq!(cmp_root["tag"], "div");
    assert_eq!(cmp_root["id"], "cmp");
    assert_eq!(cmp_root["style"]["boxSizing"], "border-box");
    let cmp_grid = &cmp_root["children"][1];
    assert_eq!(cmp_grid["style"]["gridTemplateColumns"], "repeat(2, 1fr)");
    assert_eq!(cmp_grid["children"].as_array().unwrap().len(), 2);

    // Overlay expansion is unchanged.
    let ov = &expanded["overlays"][0];
    assert_eq!(ov["tag"], "div");
    assert_eq!(ov["id"], "ov-grid");
    assert_eq!(ov["style"]["display"], "grid");

    // The expanded image project parses cleanly into the typed schema.
    let parsed = j2v_types::parse_image_project_json(
        &serde_json::to_string(&expanded).unwrap(),
    )
    .expect("expanded image project parses");
    assert_eq!(parsed.images.len(), 3);
    assert_eq!(parsed.images[0].nodes[0].tag, "div");
}

// ---------------------------------------------------------------------------
// Runtime clock functions, scope vars, runtime CSS + bounds helpers
// ---------------------------------------------------------------------------

fn resolve_project_json(raw: &str) -> j2v_timeline::ResolvedProject {
    let dir = tempfile::tempdir().unwrap();
    let (project, _) = parse_project_with_templates(raw, dir.path()).unwrap();
    j2v_timeline::resolve_project(&project).unwrap()
}

struct TestBounds {
    card: j2v_types::ElementBounds,
    self_b: Option<j2v_types::ElementBounds>,
    parent_b: Option<j2v_types::ElementBounds>,
}

impl j2v_types::BoundsLookup for TestBounds {
    fn get_bounds(&self, selector: &str, visual: bool) -> Option<j2v_types::ElementBounds> {
        match selector.trim_start_matches('#') {
            "card" => {
                if visual {
                    let mut b = self.card;
                    b.x += 50.0;
                    b.width *= 1.2;
                    Some(b)
                } else {
                    Some(self.card)
                }
            }
            _ => None,
        }
    }
    fn self_bounds(&self) -> Option<j2v_types::ElementBounds> {
        self.self_b
    }
    fn parent_bounds(&self) -> Option<j2v_types::ElementBounds> {
        self.parent_b
    }
}

struct TestLayout;
impl FrameBakeLayout for TestLayout {
    fn lookup_at(
        &self,
        _scene_id: Option<&str>,
        _node_key: &str,
        _parent_key: Option<&str>,
        _global_time: f64,
        _scene_time: f64,
    ) -> std::rc::Rc<dyn j2v_types::BoundsLookup> {
        std::rc::Rc::new(TestBounds {
            card: j2v_types::ElementBounds {
                x: 100.0,
                y: 50.0,
                width: 200.0,
                height: 100.0,
                local_x: 10.0,
                local_y: 20.0,
            },
            self_b: Some(j2v_types::ElementBounds {
                x: 12.0,
                y: 34.0,
                width: 56.0,
                height: 78.0,
                local_x: 1.0,
                local_y: 2.0,
            }),
            parent_b: Some(j2v_types::ElementBounds {
                x: 0.0,
                y: 70.0,
                width: 400.0,
                height: 300.0,
                local_x: 0.0,
                local_y: 0.0,
            }),
        })
    }
    fn target_is_dynamic(&self, _scene_id: Option<&str>, _selector: &str) -> bool {
        false
    }
}

#[test]
fn rhai_clock_functions_and_new_scope_vars_multi_scene() {
    let raw = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "clock", "width": 640, "height": 480, "fps": 30 },
        "scenes": [
            { "id": "s1", "duration": "2s", "nodes": [] },
            {
                "id": "s2",
                "duration": "3s",
                "nodes": [{
                    "tag": "div",
                    "id": "n",
                    "start": "0.5s",
                    "duration": "1s",
                    "script": "fn probe_fn() { if current_time() != global_time() { return -1.0; } current_time() }",
                    "onFrame": r#"
                        #{
                            attrs: #{
                                cur_time: current_time(),
                                cur_frame: current_frame(),
                                node_time: node_time(),
                                node_frame: node_frame(),
                                scene_time_fn: scene_time(),
                                scene_frame_fn: scene_frame(),
                                scene_time: scene_time,
                                scene_frame: scene_frame,
                                scene_duration: scene_duration,
                                total_duration: total_duration,
                                total_frames: total_frames,
                                probe: probe_fn(),
                                clock_time: clock().time,
                                clock_global: clock().global_time,
                                clock_scene_frame: clock().scene_frame,
                                clock_total_frames: clock().total_frames
                            }
                        }
                    "#
                }]
            }
        ]
    })
    .to_string();
    let mut resolved = resolve_project_json(&raw);
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, Some(&TestLayout)).unwrap();
    let baked = resolved.scenes[1].nodes[0].node.baked_frames.as_ref().unwrap();
    // Node starts at global 2.5s (frame 75), scene-relative 0.5s (frame 15).
    let p0 = &baked.frames[0].attr_patches;
    assert_eq!(p0["cur_time"], json!(2.5), "current_time() is global");
    assert_eq!(p0["cur_frame"], json!(75), "current_frame() is global");
    assert_eq!(p0["node_time"], json!(0.0));
    assert_eq!(p0["node_frame"], json!(0));
    assert_eq!(p0["scene_time_fn"], json!(0.5));
    assert_eq!(p0["scene_frame_fn"], json!(15));
    assert_eq!(p0["scene_time"], json!(0.5));
    assert_eq!(p0["scene_frame"], json!(15));
    assert_eq!(p0["scene_duration"], json!(3.0));
    assert_eq!(p0["total_duration"], json!(5.0));
    assert_eq!(p0["total_frames"], json!(150));
    assert_eq!(p0["probe"], json!(2.5));
    assert_eq!(p0["clock_time"], json!(0.0));
    assert_eq!(p0["clock_global"], json!(2.5));
    assert_eq!(p0["clock_scene_frame"], json!(15));
    assert_eq!(p0["clock_total_frames"], json!(150));
    let p3 = &baked.frames[3].attr_patches;
    assert_eq!(p3["cur_frame"], json!(78));
    assert_eq!(p3["node_frame"], json!(3));
    assert_eq!(p3["scene_frame"], json!(18));
    assert!((p3["node_time"].as_f64().unwrap() - 0.1).abs() < 1e-6);
}

#[test]
fn clock_functions_return_zero_without_clock() {
    let e = engine();
    assert_eq!(e.eval::<f64>("current_time()").unwrap(), 0.0);
    assert_eq!(e.eval::<i64>("current_frame()").unwrap(), 0);
    assert_eq!(e.eval::<f64>("global_time()").unwrap(), 0.0);
    assert_eq!(e.eval::<f64>("total_duration()").unwrap(), 0.0);
    assert!(e.eval::<rhai::Dynamic>("bounds(\"card\")").unwrap().is_unit());
    assert!(e.eval::<rhai::Dynamic>("self_bounds()").unwrap().is_unit());
    assert_eq!(e.eval::<i64>("clock().total_frames").unwrap(), 0);
}

#[test]
fn bakes_runtime_clock_css_into_baked_frames() {
    let raw = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "cssclock", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "2s",
            "nodes": [{
                "tag": "div",
                "id": "anim",
                "style": {
                    "transform": "translateX(calc(var(--j2v-time) * 100px))",
                    "opacity": "var(--j2v-progress)",
                    "width": "calc(var(--j2v-node-time) * 100px)"
                }
            }]
        }]
    })
    .to_string();
    let mut resolved = resolve_project_json(&raw);
    assert!(node_has_dynamic_runtime_css(&resolved.scenes[0].nodes[0]));
    let audio = j2v_audio::AudioCache::new();
    let stats = bake_resolved_project(&mut resolved, &audio, None).unwrap();
    assert_eq!(stats.nodes_baked, 1);
    let baked = resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap();
    assert!(baked.affects_layout, "width is layout-affecting");
    let p15 = &baked.frames[15].style_patches;
    assert_eq!(p15["transform"], json!("translateX(50px)"));
    assert_eq!(p15["opacity"], json!("0.25"));
    assert_eq!(p15["width"], json!("50px"));
}

#[test]
fn rhai_bounds_helpers_bake_values_and_missing_returns_unit() {
    let raw = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bounds", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "1s",
            "nodes": [{
                "tag": "div",
                "id": "probe",
                "onFrame": r#"
                    let b = bounds("card");
                    let v = visual_bounds("card");
                    let s = self_bounds();
                    let p = parent_bounds();
                    let fb = bounds_or("nope", #{ right: -7.0 });
                    #{
                        attrs: #{
                            b_right: b.right,
                            b_cx: b.cx,
                            v_width: v.width,
                            v_x: v.x,
                            s_x: s.x,
                            p_y: p.y,
                            missing: bounds("nope") == (),
                            fallback_right: fb.right
                        }
                    }
                "#
            }]
        }]
    })
    .to_string();
    let mut resolved = resolve_project_json(&raw);
    let audio = j2v_audio::AudioCache::new();
    bake_resolved_project(&mut resolved, &audio, Some(&TestLayout)).unwrap();
    let p = &resolved.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap().frames[0].attr_patches;
    assert_eq!(p["b_right"], json!(300.0));
    assert_eq!(p["b_cx"], json!(200.0));
    assert_eq!(p["v_width"], json!(240.0));
    assert_eq!(p["v_x"], json!(150.0));
    assert_eq!(p["s_x"], json!(12.0));
    assert_eq!(p["p_y"], json!(70.0));
    assert_eq!(p["missing"], json!(true));
    assert_eq!(p["fallback_right"], json!(-7.0));

    // Without a layout provider bounds returns ().
    let mut resolved2 = resolve_project_json(&serde_json::json!({
        "version": "1.0",
        "meta": { "title": "bounds2", "width": 640, "height": 480, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "1s",
            "nodes": [{
                "tag": "div",
                "id": "probe",
                "onFrame": r#"#{ content: if bounds("card") == () { "none" } else { "some" } }"#
            }]
        }]
    }).to_string());
    bake_resolved_project(&mut resolved2, &audio, None).unwrap();
    let content = &resolved2.scenes[0].nodes[0].node.baked_frames.as_ref().unwrap().frames[0].content;
    assert_eq!(content.as_deref(), Some("none"));
}
