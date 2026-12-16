//! Node-scoped frame pre-baking.
//!
//! Runs once after DAG timeline resolution, strictly for the frames each
//! dynamic node is active in (`[resolved_start, resolved_end)`). Each node
//! carrying `={{ ... }}` reactive expressions or an `onFrame` hook gets a
//! [`BakedNodeFrames`](j2v_types::BakedNodeFrames) lookup table stored on
//! the node itself, so the parallel Skia render loop performs an O(1) array
//! index per frame with zero Rhai VM involvement.
//!
//! Per-frame script scope (node-local only — scripts never see the scene
//! tree):
//! - `t`: seconds since this node became active.
//! - `dt`: frame delta (`1 / fps`).
//! - `progress`: normalized `0..1` node lifespan progress.
//! - `duration`: resolved node lifespan in seconds.
//! - `frame`: local frame index (`0, 1, ...`).
//! - `global_time` / `global_frame`: video-wide clock.
//! - `fps`, `enter_progress`, `exit_progress`.
//! - `props`: this node's attributes (template params included).
//! - `state`: mutable map persisted across this node's frames (enables
//!   stateful spring physics — baking runs frames sequentially in timeline
//!   order, so multi-threaded rendering later stays deterministic).
//! - `audio`: `{rms, peak, bands}` — only when the node opts in via
//!   `attrs.audioId` (references an `<audio>`/`<narrator>` node id) or
//!   `attrs.audioSrc` (audio file path). Decoded once via `AudioCache`.
//! - `word`: `{index, count, text, start, end, progress, since, next}` —
//!   only when `attrs.audioId` references a `<narrator>` carrying word
//!   timings (see `j2v-audio` alignment). Times are narrator-local seconds;
//!   `index` is -1 when no word is active at this frame.

use std::collections::HashMap;

use j2v_audio::AudioCache;
use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::WordTiming;
use rhai::{Dynamic, Engine, ImmutableString, Map, Scope, AST};
use serde_json::Value;

use crate::engine::{
    compile_script, map_eval_error, MAX_BAKED_BYTES_PROJECT, MAX_BAKED_FRAMES_PER_NODE,
    MAX_BAKED_FRAMES_PROJECT, MAX_BAKE_FPS,
};
use crate::error::{TemplateError, TemplateResult};

#[derive(Debug, Default)]
pub struct BakeStats {
    pub nodes_baked: usize,
    pub frames_baked: u64,
    pub baked_bytes: usize,
}

/// One reactive `={{ ... }}` site inside a node.
struct ReactiveSite {
    /// `Content`, `Style(key)`, or `Attrs(key)`.
    target: SiteTarget,
    ast: AST,
}

#[derive(Clone)]
enum SiteTarget {
    Content,
    Style(String),
    Attrs(String),
}

pub fn bake_resolved_project(
    project: &mut ResolvedProject,
    audio: &AudioCache,
) -> TemplateResult<BakeStats> {
    bake_resolved_project_up_to(project, audio, u64::MAX)
}

/// Pre-bakes reactive expressions / `onFrame` hooks only for frames at or
/// before `max_frame_inclusive` (global frame index). Stateful `onFrame`
/// hooks still step sequentially from frame 0 up to the requested frame.
///
/// Frames after `max_frame_inclusive` stay placeholders (a clone of the last
/// baked override) so `BakedNodeFrames::for_progress` keeps indexing the full
/// active lifespan correctly when sampling the target frame.
pub fn bake_resolved_project_up_to(
    project: &mut ResolvedProject,
    audio: &AudioCache,
    max_frame_inclusive: u64,
) -> TemplateResult<BakeStats> {
    let engine = crate::engine::create_frame_engine();
    let mut stats = BakeStats::default();
    // id -> audio src for `audioId` references.
    let mut audio_sources: HashMap<String, String> = HashMap::new();
    for scene in &project.scenes {
        collect_audio_sources(&scene.nodes, &mut audio_sources);
    }
    collect_audio_sources(&project.overlays, &mut audio_sources);
    // id -> (narrator global start, word timings) for the `word` scope.
    let mut word_sources: HashMap<String, (f64, Vec<WordTiming>)> = HashMap::new();
    for scene in &project.scenes {
        collect_word_sources(&scene.nodes, scene.start_time, &mut word_sources);
    }
    collect_word_sources(&project.overlays, 0.0, &mut word_sources);
    // `<captions audioId="vo">` binding: copy (clock-shifted) narrator words
    // onto the captions node so karaoke works without explicit cue timings.
    bind_captions_words(project, &word_sources);
    let fps = project.fps.max(1);
    // Decoded clips cached per src across all nodes/scenes.
    let mut clips: HashMap<String, j2v_audio::AudioClip> = HashMap::new();

    for scene in &mut project.scenes {
        let scene_start = scene.start_time;
        bake_node_list(
            &mut scene.nodes,
            scene_start,
            fps,
            &engine,
            audio,
            &audio_sources,
            &word_sources,
            &mut clips,
            max_frame_inclusive,
            &mut stats,
        )?;
    }
    bake_node_list(
        &mut project.overlays,
        0.0,
        fps,
        &engine,
        audio,
        &audio_sources,
        &word_sources,
        &mut clips,
        max_frame_inclusive,
        &mut stats,
    )?;
    Ok(stats)
}

fn collect_audio_sources(nodes: &[ResolvedNode], out: &mut HashMap<String, String>) {
    for n in nodes {
        let id = n.id.clone().or_else(|| n.node.id.clone());
        if let Some(id) = id {
            let src = n.node.attrs.get("src").and_then(|v| v.as_str());
            if let Some(src) = src {
                match n.node.tag.as_str() {
                    "audio" | "narrator" | "video" => {
                        out.entry(id).or_insert_with(|| src.to_string());
                    }
                    _ => {}
                }
            }
        }
        collect_audio_sources(&n.children, out);
    }
}

/// Collects narrator word-timing tables keyed by node id, with each
/// narrator's global start time (scene start + node start; overlays use 0).
/// Cloned once per narrator — never per frame.
fn collect_word_sources(
    nodes: &[ResolvedNode],
    scene_start: f64,
    out: &mut HashMap<String, (f64, Vec<WordTiming>)>,
) {
    for n in nodes {
        let id = n.id.clone().or_else(|| n.node.id.clone());
        if let Some(id) = id {
            if n.node.tag == "narrator" && !n.node.words.is_empty() {
                out.entry(id)
                    .or_insert_with(|| (scene_start + n.resolved_start, n.node.words.clone()));
            }
        }
        collect_word_sources(&n.children, scene_start, out);
    }
}

/// `<captions audioId="vo">` binding: copies the referenced narrator's word
/// table onto the captions node, shifted from the narrator clock into the
/// captions node's local clock (`delta = narrator_global - captions_global`)
/// so the painter can use the spans directly against its own `local_time`.
/// Nodes that already carry words (or reference an unknown/wordless
/// narrator) are left untouched.
fn bind_captions_words(
    project: &mut ResolvedProject,
    word_sources: &HashMap<String, (f64, Vec<WordTiming>)>,
) {
    // Captions-node paths, collected before the mutable pass.
    // `[scene_idx, node_idx, child_idx, ...]`; overlays use `usize::MAX`.
    let mut caption_paths: Vec<(Vec<usize>, f64)> = Vec::new();
    for (si, scene) in project.scenes.iter().enumerate() {
        let mut prefix = vec![si];
        collect_caption_paths(&scene.nodes, scene.start_time, &mut prefix, &mut caption_paths);
    }
    {
        let mut prefix = vec![usize::MAX];
        collect_caption_paths(&project.overlays, 0.0, &mut prefix, &mut caption_paths);
    }
    for (path, cap_start) in caption_paths {
        let node: &mut ResolvedNode = if path[0] == usize::MAX {
            let mut n = &mut project.overlays[path[1]];
            for idx in &path[2..] {
                n = &mut n.children[*idx];
            }
            n
        } else {
            let mut n = &mut project.scenes[path[0]].nodes[path[1]];
            for idx in &path[2..] {
                n = &mut n.children[*idx];
            }
            n
        };
        if !node.node.words.is_empty() {
            continue;
        }
        let audio_id = node
            .node
            .attrs
            .get("audioId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if let Some(id) = audio_id {
            if let Some((narr_start, words)) = word_sources.get(&id) {
                let delta = narr_start - cap_start;
                node.node.words = words
                    .iter()
                    .map(|w| WordTiming {
                        text: w.text.clone(),
                        start: w.start + delta,
                        end: w.end + delta,
                        score: w.score,
                        estimated: w.estimated,
                    })
                    .collect();
            }
        }
    }
}

/// Paths to `captions` nodes carrying a non-empty `audioId` and no words yet.
fn collect_caption_paths(
    nodes: &[ResolvedNode],
    scene_start: f64,
    prefix: &mut Vec<usize>,
    out: &mut Vec<(Vec<usize>, f64)>,
) {
    for (i, n) in nodes.iter().enumerate() {
        prefix.push(i);
        let has_audio_id = n
            .node
            .attrs
            .get("audioId")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if n.node.tag == "captions" && has_audio_id && n.node.words.is_empty() {
            out.push((prefix.clone(), scene_start + n.resolved_start));
        }
        collect_caption_paths(&n.children, scene_start, prefix, out);
        prefix.pop();
    }
}

/// Table-internal tags paint through the custom CSS table algorithm —
/// per-cell frame scripts are not supported (cells measure statically).
/// Authors should use load-time `{{ }}`/fragments for cell content, or put
/// dynamics on the `<table>` node itself / surrounding containers.
const TABLE_INTERNAL_TAGS: &[&str] = &[
    "tr", "th", "td", "thead", "tbody", "tfoot", "caption", "colgroup", "col",
];

#[allow(clippy::too_many_arguments)]
fn bake_node_list(
    nodes: &mut [ResolvedNode],
    scene_start: f64,
    fps: u32,
    engine: &Engine,
    audio: &AudioCache,
    audio_sources: &HashMap<String, String>,
    word_sources: &HashMap<String, (f64, Vec<WordTiming>)>,
    clips: &mut HashMap<String, j2v_audio::AudioClip>,
    max_frame_inclusive: u64,
    stats: &mut BakeStats,
) -> TemplateResult<()> {
    for node in nodes.iter_mut() {
        bake_one_node(
            node,
            scene_start,
            fps,
            engine,
            audio,
            audio_sources,
            word_sources,
            clips,
            max_frame_inclusive,
            stats,
        )?;
        bake_node_list(
            &mut node.children,
            scene_start,
            fps,
            engine,
            audio,
            audio_sources,
            word_sources,
            clips,
            max_frame_inclusive,
            stats,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn bake_one_node(
    node: &mut ResolvedNode,
    scene_start: f64,
    fps: u32,
    engine: &Engine,
    audio: &AudioCache,
    audio_sources: &HashMap<String, String>,
    word_sources: &HashMap<String, (f64, Vec<WordTiming>)>,
    clips: &mut HashMap<String, j2v_audio::AudioClip>,
    max_frame_inclusive: u64,
    stats: &mut BakeStats,
) -> TemplateResult<()> {
    // Collect reactive sites from the hoisted `frameExprs` map
    // (`content` | `style.<prop>` | `attrs.<prop>` -> Rhai source).
    let has_frame_scripts =
        !node.node.frame_exprs.is_empty() || node.node.on_frame.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    // Table internals cannot carry frame scripts (custom table algorithm
    // measures cells statically) — fail fast with guidance instead of
    // rendering stale pixels.
    if has_frame_scripts
        && TABLE_INTERNAL_TAGS.contains(&node.node.tag.to_ascii_lowercase().as_str())
    {
        return Err(TemplateError::Bake {
            node: node_label(node),
            at: String::new(),
            reason: format!(
                "frame scripts (frameExprs/onFrame) are not supported on table-internal '{}' nodes. Use load-time {{{{ ... }}}}/fragment() for cell content, or put dynamics on the 'table' node or surrounding containers.",
                node.node.tag
            ),
        });
    }
    let mut script_ast: Option<AST> = match node.node.script.as_deref() {
        Some(src) if !src.trim().is_empty() => {
            let mut ast = compile_script(engine, src, "<template-script>", &node_label(node))?;
            ast.clear_statements();
            Some(ast)
        }
        _ => None,
    };

    let mut sites: Vec<ReactiveSite> = Vec::new();
    for (path, expr) in &node.node.frame_exprs {
        let target = if path == "content" {
            SiteTarget::Content
        } else if let Some(key) = path.strip_prefix("style.") {
            SiteTarget::Style(key.to_string())
        } else if let Some(key) = path.strip_prefix("attrs.") {
            SiteTarget::Attrs(key.to_string())
        } else {
            return Err(TemplateError::Bake {
                node: node_label(node),
                at: path.clone(),
                reason: format!(
                    "unsupported frameExprs path '{}' (use content, style.<prop>, attrs.<prop>)",
                    path
                ),
            });
        };
        let expr_ast = compile_script(engine, expr, "<frame-expr>", path)?;
        let ast = script_ast.as_mut().map(|s| s.merge(&expr_ast)).unwrap_or(expr_ast);
        sites.push(ReactiveSite { target, ast });
    }

    let hook_ast: Option<AST> = match node.node.on_frame.as_deref() {
        Some(src) if !src.trim().is_empty() => {
            let parsed_ast = compile_script(engine, src, "<onFrame>", &node_label(node))?;
            let ast = script_ast.as_ref().map(|s| s.merge(&parsed_ast)).unwrap_or(parsed_ast);
            Some(ast)
        }
        _ => None,
    };

    if sites.is_empty() && hook_ast.is_none() {
        return Ok(());
    }

    if fps > MAX_BAKE_FPS {
        return Err(TemplateError::ScriptLimitExceeded {
            at: format!("node '{}'", node_label(node)),
            reason: format!(
                "project fps {} exceeds maximum pre-bake fps {}",
                fps, MAX_BAKE_FPS
            ),
        });
    }

    // ---- active frame window (ONLY frames this node is visible in) ----
    let lifespan = (node.resolved_end - node.resolved_start).max(0.0);
    let fps_f = fps as f64;
    let scene_start_frame = (scene_start * fps_f).round().max(0.0) as u64;
    let start_frame = (node.resolved_start * fps_f).floor().max(0.0) as u64;
    let end_frame = (node.resolved_end * fps_f).ceil().max(0.0) as u64;
    let count_u64 = end_frame.saturating_sub(start_frame);
    if count_u64 == 0 {
        return Ok(());
    }
    if count_u64 > MAX_BAKED_FRAMES_PER_NODE as u64 {
        return Err(TemplateError::ScriptLimitExceeded {
            at: format!("node '{}'", node_label(node)),
            reason: format!(
                "node spans {} frames (limit {} per node)",
                count_u64, MAX_BAKED_FRAMES_PER_NODE
            ),
        });
    }
    let node_first_global_frame = scene_start_frame.saturating_add(start_frame);
    if max_frame_inclusive < node_first_global_frame {
        // Node is not active at or before the requested bake horizon.
        return Ok(());
    }
    let bake_count_u64 =
        count_u64.min((max_frame_inclusive - node_first_global_frame).saturating_add(1));
    if bake_count_u64 == 0 {
        return Ok(());
    }
    if stats.frames_baked.saturating_add(bake_count_u64) > MAX_BAKED_FRAMES_PROJECT {
        return Err(TemplateError::ScriptLimitExceeded {
            at: format!("node '{}'", node_label(node)),
            reason: format!(
                "project pre-bake total would exceed {} frames",
                MAX_BAKED_FRAMES_PROJECT
            ),
        });
    }
    let count = count_u64 as usize;
    let bake_count = bake_count_u64 as usize;

    // ---- audio envelope (opt-in only) ----
    let audio_src: Option<String> = node
        .node
        .attrs
        .get("audioSrc")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            node.node
                .attrs
                .get("audioId")
                .and_then(|v| v.as_str())
                .and_then(|id| audio_sources.get(id).cloned())
        });
    let clip: Option<j2v_audio::AudioClip> = match audio_src {
        Some(src) => {
            if let Some(c) = clips.get(&src) {
                Some(c.clone())
            } else {
                match audio.get_stereo(&src, 48_000) {
                    Ok(c) => {
                        clips.insert(src.clone(), c.clone());
                        Some(c)
                    }
                    Err(e) => {
                        return Err(TemplateError::Bake {
                            node: node_label(node),
                            at: String::new(),
                            reason: format!(
                                "audio source '{}' could not be decoded: {}",
                                src, e
                            ),
                        });
                    }
                }
            }
        }
        None => None,
    };

    // ---- static scope parts ----
    let props_dyn = rhai::serde::to_dynamic(&node.node.attrs).unwrap_or(Dynamic::UNIT);
    let props_map = props_dyn.try_cast::<Map>().unwrap_or_default();

    let mut state = Map::new();
    let mut frames = Vec::with_capacity(count);
    let mut affects_layout = false;

    for i in 0..bake_count {
        // `scene_time` and node starts are scene-relative; only `global_time`
        // (used for audio envelopes) adds the scene offset.
        let scene_time = (start_frame + i as u64) as f64 / fps_f;
        let local_time = (scene_time - node.resolved_start).max(0.0);
        let global_time = scene_start + scene_time;
        let progress = if lifespan > 0.0 {
            (local_time / lifespan).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let dt = 1.0 / fps_f;

        let mut scope = Scope::new();
        scope.push("t", local_time);
        scope.push("dt", dt);
        scope.push("progress", progress);
        scope.push("duration", lifespan);
        scope.push("frame", i as i64);
        scope.push("global_time", global_time);
        scope.push("global_frame", (scene_start_frame + start_frame + i as u64) as i64);
        scope.push("fps", fps_f);
        scope.push(
            "enter_progress",
            enter_exit_progress(&node.node, local_time, lifespan, fps, true),
        );
        scope.push(
            "exit_progress",
            enter_exit_progress(&node.node, local_time, lifespan, fps, false),
        );
        scope.push_dynamic("props", Dynamic::from_map(props_map.clone()));
        for (k, v) in props_map.iter() {
            if k != "props" && is_plain_ident(k) && !is_frame_keyword(k) {
                scope.push_dynamic(k.clone(), v.clone());
            }
        }
        scope.push_dynamic("state", Dynamic::from_map(state.clone()));
        // Audio scope (zeros when no source — keeps scripts total).
        let (rms, peak, bands) = audio_levels(clip.as_ref(), global_time);
        let mut audio_map = Map::new();
        audio_map.insert("rms".into(), Dynamic::from(rms as f64));
        audio_map.insert("peak".into(), Dynamic::from(peak as f64));
        let mut band_arr = rhai::Array::new();
        for b in bands {
            band_arr.push(Dynamic::from(b as f64));
        }
        audio_map.insert("bands".into(), Dynamic::from_array(band_arr));
        // Scripts index `audio.bands[i]` for spectrum-driven motion.
        scope.push_dynamic("audio", Dynamic::from_map(audio_map));
        // Word scope (inactive zeros when no word source — keeps scripts
        // total). `audioId` referencing a word-timed narrator yields the
        // active word at this frame plus position context.
        let word_state = word_at_frame(
            node.node.attrs.get("audioId").and_then(|v| v.as_str()),
            word_sources,
            global_time,
        );
        let mut word_map = Map::new();
        word_map.insert("index".into(), Dynamic::from(word_state.index));
        word_map.insert("count".into(), Dynamic::from(word_state.count));
        word_map.insert("text".into(), Dynamic::from(word_state.text));
        word_map.insert("start".into(), Dynamic::from(word_state.start));
        word_map.insert("end".into(), Dynamic::from(word_state.end));
        word_map.insert("progress".into(), Dynamic::from(word_state.progress));
        word_map.insert("since".into(), Dynamic::from(word_state.since));
        word_map.insert("next".into(), Dynamic::from(word_state.next));
        scope.push_dynamic("word", Dynamic::from_map(word_map));

        let mut style_patches: HashMap<String, Value> = HashMap::new();
        let mut attr_patches: HashMap<String, Value> = HashMap::new();
        let mut content: Option<String> = None;

        // 1. Per-property reactive expressions.
        for site in &sites {
            let at = format!("node '{}'", node_label(node));
            let value = engine
                .eval_ast_with_scope::<Dynamic>(&mut scope, &site.ast)
                .map_err(|e| map_eval_error(e, "<frame-expr>", &at))?;
            let json = dynamic_to_json(&value, &at)?;
            match &site.target {
                SiteTarget::Content => {
                    content = Some(dynamic_to_display(&value));
                }
                SiteTarget::Style(key) => {
                    let key = normalize_baked_style_key(&key, &node_label(node), &at)?;
                    if j2v_types::is_layout_affecting_style_prop(&key) {
                        affects_layout = true;
                    }
                    if let Err(e) = serde_json::from_value::<j2v_types::style::Style>(serde_json::json!({ &key: &json })) {
                        return Err(TemplateError::Bake {
                            node: node_label(node),
                            at: format!("style.{}", key),
                            reason: format!("invalid style value {:?}: {}", json, e),
                        });
                    }
                    style_patches.insert(key, json);
                }
                SiteTarget::Attrs(key) => {
                    if !crate::is_paint_only_anim_attr(&key) {
                        affects_layout = true;
                    }
                    attr_patches.insert(key.clone(), json);
                }
            }
        }

        // 2. onFrame hook (runs after, may override site patches).
        if let Some(hook) = &hook_ast {
            let at = format!("node '{}'", node_label(node));
            let out = engine
                .eval_ast_with_scope::<Dynamic>(&mut scope, hook)
                .map_err(|e| map_eval_error(e, "<onFrame>", &at))?;
            if !out.is_unit() {
                if out.is_string() {
                    content = Some(
                        out.try_cast::<ImmutableString>()
                            .map(|s| s.to_string())
                            .unwrap_or_default(),
                    );
                } else if out.is_map() {
                    let map = out.try_cast::<Map>().ok_or_else(|| TemplateError::Bake {
                        node: node_label(node),
                        at: at.clone(),
                        reason: "onFrame map could not be read".to_string(),
                    })?;
                    apply_hook_map(&map, &mut content, &mut style_patches, &mut attr_patches, &mut affects_layout, &at)?;
                } else {
                    return Err(TemplateError::Bake {
                        node: node_label(node),
                        at,
                        reason: "onFrame must return a map (#{content, style, attrs}), a string (content), or ()".to_string(),
                    });
                }
            }
        }

        // 3. Persist mutated `state` for the next frame.
        if let Some(s) = scope.get("state").and_then(|d| d.clone().try_cast::<Map>()) {
            state = s;
        }

        stats.baked_bytes = stats
            .baked_bytes
            .saturating_add(estimate_frame_bytes(&content, &style_patches, &attr_patches));
        if stats.baked_bytes > MAX_BAKED_BYTES_PROJECT {
            return Err(TemplateError::ScriptLimitExceeded {
                at: format!("node '{}'", node_label(node)),
                reason: format!(
                    "pre-baked frame data exceeded {} bytes limit",
                    MAX_BAKED_BYTES_PROJECT
                ),
            });
        }

        frames.push(j2v_types::FrameOverride {
            content,
            style_patches,
            attr_patches,
        });
    }
    // Keep full active-window length for progress-indexed lookups; frames
    // past the bake horizon reuse the last deterministic override.
    if bake_count < count {
        let tail = frames.last().cloned().unwrap_or_default();
        frames.resize(count, tail);
    }

    node.node.baked_frames = Some(j2v_types::BakedNodeFrames {
        start_frame,
        frames,
        affects_layout,
    });
    stats.nodes_baked += 1;
    stats.frames_baked += bake_count as u64;
    Ok(())
}

fn estimate_frame_bytes(
    content: &Option<String>,
    style_patches: &HashMap<String, Value>,
    attr_patches: &HashMap<String, Value>,
) -> usize {
    let mut bytes = content.as_ref().map(|s| s.len()).unwrap_or(0);
    for (k, v) in style_patches.iter().chain(attr_patches.iter()) {
        bytes = bytes.saturating_add(k.len());
        bytes = bytes.saturating_add(estimate_json_bytes(v));
    }
    bytes
}

fn estimate_json_bytes(v: &Value) -> usize {
    match v {
        Value::Null | Value::Bool(_) | Value::Number(_) => 8,
        Value::String(s) => s.len(),
        Value::Array(arr) => arr.iter().map(estimate_json_bytes).sum(),
        Value::Object(map) => map
            .iter()
            .map(|(k, val)| k.len().saturating_add(estimate_json_bytes(val)))
            .sum(),
    }
}

/// Attribute keys that animate presentation without affecting layout.
/// SVG diagram keys (`step`/`progress`/`draw`/…) and the equivalent shape
/// trim keys stay paint-only so the Taffy `SceneLayoutCache` stays hot.
pub fn is_paint_only_anim_attr(key: &str) -> bool {
    // SVG diagram animation keys (mirrors
    // j2v_render::svg::is_paint_only_svg_anim_attr; duplicated here to avoid
    // pulling Skia into the template crate).
    matches!(
        key,
        "step" | "progress" | "reveal" | "draw" | "drawProgress" | "drawIds" | "drawId"
            | "visibleIds" | "highlightIds" | "highlight" | "dimOpacity"
            | "smil" | "speed" | "timeOffset" | "time" | "seek"
            | "trimStart" | "trimEnd" | "trim" | "position" | "zoom" | "panX" | "panY"
            | "mathState" | "mathTransition"
    )
}

fn normalize_baked_style_key(key: &str, node: &str, at: &str) -> Result<String, TemplateError> {
    use j2v_types::validator::fuzzy::{find_best_match, KNOWN_CSS_PROPERTIES};
    // Custom properties pass through untouched (resolved by the renderer).
    if key.trim_start().starts_with("--") {
        return Ok(key.trim().to_string());
    }
    let norm = j2v_types::style::normalize_style_patch_key(key);
    if KNOWN_CSS_PROPERTIES.contains(&norm.as_str()) {
        return Ok(norm);
    }
    let suggestion = find_best_match(&norm, KNOWN_CSS_PROPERTIES, 3)
        .map(|b| format!(" Did you mean '{}'?", b))
        .unwrap_or_default();
    Err(TemplateError::Bake {
        node: node.to_string(),
        at: at.to_string(),
        reason: format!(
            "unknown style property '{}'.{} Use a camelCase (or kebab-case) CSS property from the J2V style schema.",
            key, suggestion
        ),
    })
}

fn apply_hook_map(
    map: &Map,
    content: &mut Option<String>,
    style_patches: &mut HashMap<String, Value>,
    attr_patches: &mut HashMap<String, Value>,
    affects_layout: &mut bool,
    at: &str,
) -> TemplateResult<()> {
    for (k, v) in map.iter() {
        match k.as_str() {
            "content" => {
                if !v.is_unit() {
                    *content = Some(dynamic_to_display(v));
                }
            }
            "style" => {
                if v.is_unit() {
                    continue;
                }
                let obj: Value = rhai::serde::from_dynamic(v).map_err(|e| {
                    TemplateError::Bake {
                        node: at.to_string(),
                        at: at.to_string(),
                        reason: format!("onFrame 'style' must be a map of style properties: {}", e),
                    }
                })?;
                if let Value::Object(m) = obj {
                    for (sk, sv) in m {
                        let sk = normalize_baked_style_key(&sk, at, at)?;
                        if j2v_types::is_layout_affecting_style_prop(&sk) {
                            *affects_layout = true;
                        }
                        if let Err(e) = serde_json::from_value::<j2v_types::style::Style>(serde_json::json!({ &sk: &sv })) {
                            return Err(TemplateError::Bake {
                                node: at.to_string(),
                                at: format!("style.{}", sk),
                                reason: format!("invalid style property {:?} in onFrame hook: {}", sk, e),
                            });
                        }
                        style_patches.insert(sk, sv);
                    }
                }
            }
            "attrs" => {
                if v.is_unit() {
                    continue;
                }
                let obj: Value = rhai::serde::from_dynamic(v).map_err(|e| {
                    TemplateError::Bake {
                        node: at.to_string(),
                        at: at.to_string(),
                        reason: format!("onFrame 'attrs' must be a map: {}", e),
                    }
                })?;
                if let Value::Object(m) = obj {
                    for (ak, av) in m {
                        if !crate::is_paint_only_anim_attr(&ak) {
                            *affects_layout = true;
                        }
                        attr_patches.insert(ak, av);
                    }
                }
            }
            other => {
                return Err(TemplateError::Bake {
                    node: at.to_string(),
                    at: at.to_string(),
                    reason: format!("onFrame returned unknown key '{}' (use content, style, attrs)", other),
                });
            }
        }
    }
    Ok(())
}

fn node_label(node: &ResolvedNode) -> String {
    node.id
        .clone()
        .or_else(|| node.node.id.clone())
        .unwrap_or_else(|| node.tag.clone())
}

fn dynamic_to_json(value: &Dynamic, at: &str) -> TemplateResult<Value> {
    if value.is_unit() {
        return Ok(Value::Null);
    }
    rhai::serde::from_dynamic(value).map_err(|e| TemplateError::Bake {
        node: at.to_string(),
        at: at.to_string(),
        reason: format!("frame expression returned a non-JSON value: {}", e),
    })
}

fn dynamic_to_display(value: &Dynamic) -> String {
    if value.is_unit() {
        return String::new();
    }
    if value.is_string() {
        return value
            .clone()
            .try_cast::<ImmutableString>()
            .map(|s| s.to_string())
            .unwrap_or_default();
    }
    if let Ok(i) = value.as_int() {
        return i.to_string();
    }
    if let Ok(f) = value.as_float() {
        if (f.fract()).abs() < 1e-9 {
            return format!("{}", f.round() as i64);
        }
        let s = format!("{:.4}", f);
        return s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if let Ok(b) = value.as_bool() {
        return b.to_string();
    }
    if let Ok(v) = rhai::serde::from_dynamic::<Value>(value) {
        return match v {
            Value::String(s) => s,
            Value::Null => String::new(),
            other => serde_json::to_string(&other).unwrap_or_default(),
        };
    }
    value.to_string()
}

/// RMS + peak + 8 bands at `time` using the same 50ms window, silence gate,
/// and `(rms * 4.2) ^ 0.75` scaling as `<waveform>`'s PCM branch.
fn audio_levels(clip: Option<&j2v_audio::AudioClip>, time: f64) -> (f32, f32, Vec<f32>) {
    let zeros = vec![0.0f32; 8];
    let clip = match clip {
        Some(c) => c,
        None => return (0.0, 0.0, zeros),
    };
    let ch = match clip.frames.first() {
        Some(c) if !c.is_empty() => c,
        _ => return (0.0, 0.0, zeros),
    };
    let sample_rate = clip.sample_rate as f64;
    if sample_rate <= 0.0 || time < 0.0 || time > clip.duration {
        return (0.0, 0.0, zeros);
    }
    let center = (time * sample_rate).floor() as isize;
    let window = (0.05 * sample_rate).floor() as isize;
    let start = (center - window / 2).max(0) as usize;
    let end = (start as isize + window).min(ch.len() as isize) as usize;
    let span = end.saturating_sub(start);
    if span == 0 {
        return (0.0, 0.0, zeros);
    }
    let step = (span / 8).max(1);
    let mut bands = Vec::with_capacity(8);
    let mut peak = 0.0f64;
    for i in 0..8 {
        let idx = start + i * step;
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for j in 0..step {
            if let Some(&s) = ch.get(idx + j) {
                sum += (s as f64) * (s as f64);
                peak = peak.max((s as f64).abs());
                count += 1;
            }
        }
        let rms = if count > 0 { (sum / count as f64).sqrt() } else { 0.0 };
        bands.push(scale_rms(rms));
    }
    let rms = bands.iter().sum::<f32>() / 8.0;
    (rms, scale_rms(peak) as f32, bands)
}

fn scale_rms(rms: f64) -> f32 {
    if rms < 0.005 {
        0.0
    } else {
        ((rms * 4.2).powf(0.75).clamp(0.0, 1.0) * 1000.0).round() as f32 / 1000.0
    }
}

/// Per-frame word state for the `word` reactive scope.
struct WordFrameState {
    index: i64,
    count: i64,
    text: String,
    start: f64,
    end: f64,
    progress: f64,
    since: f64,
    next: String,
}

fn word_frame_idle() -> WordFrameState {
    WordFrameState {
        index: -1,
        count: 0,
        text: String::new(),
        start: 0.0,
        end: 0.0,
        progress: 0.0,
        since: 0.0,
        next: String::new(),
    }
}

/// Active word for `global_time` given an `audioId` reference. The narrator
/// clock is `global_time - narrator_global_start` (words are stored
/// narrator-local). Binary search over word starts; gaps between words
/// report `index: -1` with `since` measured from the previous word's end.
fn word_at_frame(
    audio_id: Option<&str>,
    word_sources: &HashMap<String, (f64, Vec<WordTiming>)>,
    global_time: f64,
) -> WordFrameState {
    let Some(id) = audio_id else {
        return word_frame_idle();
    };
    let Some((narr_start, words)) = word_sources.get(id) else {
        return word_frame_idle();
    };
    if words.is_empty() {
        return word_frame_idle();
    }
    let t = (global_time - narr_start).max(0.0);
    let count = words.len() as i64;
    // Greatest `i` with `words[i].start <= t`.
    let mut lo = 0usize;
    let mut hi = words.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if words[mid].start <= t {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == 0 {
        return WordFrameState {
            next: words.first().map(|w| w.text.clone()).unwrap_or_default(),
            count,
            ..word_frame_idle()
        };
    }
    let i = lo - 1;
    let w = &words[i];
    let next = words.get(i + 1).map(|n| n.text.clone()).unwrap_or_default();
    if t < w.end {
        let progress = if w.end > w.start {
            ((t - w.start) / (w.end - w.start)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        WordFrameState {
            index: i as i64,
            count,
            text: w.text.clone(),
            start: w.start,
            end: w.end,
            progress,
            since: t - w.start,
            next,
        }
    } else {
        WordFrameState {
            index: -1,
            count,
            text: String::new(),
            start: w.end,
            end: w.end,
            progress: 0.0,
            since: t - w.end,
            next,
        }
    }
}

/// Enter/exit progress parity with `collect_active_nodes` (absolute time
/// strings only; relative anchors fall back to full weight).
fn enter_exit_progress(
    node: &j2v_types::Node,
    local_time: f64,
    lifespan: f64,
    fps: u32,
    is_enter: bool,
) -> f32 {
    let (dur_str, delay_str, present) = if is_enter {
        match node.animation_in.as_ref() {
            Some(a) => (a.duration.clone(), a.delay.clone().unwrap_or_default(), true),
            None => (String::new(), String::new(), false),
        }
    } else {
        match node.animation_out.as_ref() {
            Some(a) => (a.duration.clone(), String::new(), true),
            None => (String::new(), String::new(), false),
        }
    };
    if !present {
        return if is_enter { 1.0 } else { 0.0 };
    }
    let secs = |s: &str| {
        j2v_timeline::parse_time_value(s)
            .ok()
            .map(|tv| match tv {
                j2v_timeline::TimeValue::Absolute { value, unit } => {
                    unit.to_seconds(value, fps)
                }
                _ => 0.0,
            })
            .unwrap_or(0.0)
    };
    let dur = secs(&dur_str);
    if dur <= 0.0 {
        return if is_enter { 1.0 } else { 0.0 };
    }
    if is_enter {
        let delay = if delay_str.is_empty() { 0.0 } else { secs(&delay_str) };
        if local_time < delay {
            0.0
        } else {
            ((local_time - delay) / dur).clamp(0.0, 1.0) as f32
        }
    } else {
        let until_end = lifespan - local_time;
        (1.0 - (until_end / dur)).clamp(0.0, 1.0) as f32
    }
}

fn is_plain_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_frame_keyword(s: &str) -> bool {
    matches!(
        s,
        "t" | "dt" | "progress" | "duration" | "frame" | "global_time" | "global_frame"
            | "fps" | "enter_progress" | "exit_progress" | "props" | "state" | "audio"
            | "word" | "let" | "const" | "if" | "else" | "for" | "while" | "loop" | "in" | "fn"
            | "return" | "break" | "continue" | "true" | "false" | "this"
    )
}

#[cfg(test)]
mod tests {
    use super::normalize_baked_style_key;

    #[test]
    fn kebab_keys_normalize_to_camel() {
        assert_eq!(
            normalize_baked_style_key("background-color", "n", "at").unwrap(),
            "backgroundColor"
        );
        assert_eq!(
            normalize_baked_style_key("style.fontSize", "n", "at").unwrap(),
            "fontSize"
        );
        assert_eq!(
            normalize_baked_style_key("--brand", "n", "at").unwrap(),
            "--brand"
        );
    }

    #[test]
    fn unknown_keys_fail_loudly_with_suggestion() {
        let err = normalize_baked_style_key("colr", "n", "at").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("colr"), "{msg}");
        assert!(msg.contains("color"), "{msg}");
    }

    #[test]
    fn doc_cookbook_rhai_snippets_evaluate_cleanly() {
        let engine = crate::engine::create_frame_engine();
        let mut scope = rhai::Scope::new();
        scope.push("t", 1.25_f64);
        scope.push("progress", 0.42_f64);

        let snippets = [
            // project-schema.md global overlay progress bar
            "`scaleX(${round(progress, 4)})`",
            // graphics-and-fx.md #1 scanner sweep
            "let ids = [\"slot-0\", \"slot-1\", \"slot-2\", \"slot-3\", \"slot-4\"]; let idx = to_int(floor(t * 2.0)) % ids.len(); #{ attrs: #{ highlightIds: [ids[idx]] } }",
            // graphics-and-fx.md #2 physical prop lift transform + opacity
            "let p = (t * 0.9) % 1.0; `translate(${round(p * 180.0, 1)}px, ${round(-sin(p * 3.14159) * 90.0, 1)}px) rotate(${round(p * 12.0, 1)}deg)`",
            "let p = (t * 0.9) % 1.0; round(clamp(1.0 - (p - 0.75) * 4.0, 0.0, 1.0), 2)",
            // graphics-and-fx.md #3 high-frequency pulse
            "let c = to_int(floor(t * 8.0)) % 4; #{ attrs: #{ draw: (t * 1.5) % 1.0, drawIds: [\"bus-traces\"], highlightIds: [`core-${c}`], dimOpacity: 0.45 } }",
        ];

        for (i, src) in snippets.iter().enumerate() {
            let ast = crate::engine::compile_script(
                &engine,
                src,
                &format!("doc_snippet_{i}"),
                "docs",
            )
            .expect("doc snippet must compile");
            let _ = engine
                .eval_ast_with_scope::<rhai::Dynamic>(&mut scope, &ast)
                .unwrap_or_else(|e| panic!("doc snippet {i} failed to eval: {e}"));
        }
    }

    #[test]
    fn smil_playback_attrs_are_paint_only() {
        for key in ["smil", "speed", "timeOffset", "time", "seek"] {
            assert!(
                super::is_paint_only_anim_attr(key),
                "expected '{key}' to be paint-only"
            );
        }
        assert!(!super::is_paint_only_anim_attr("src"));
        assert!(!super::is_paint_only_anim_attr("width"));

        // Ensure apply_hook_map does not mark `affects_layout = true` when
        // baking SMIL playback control attributes via onFrame.
        let mut map = rhai::Map::new();
        let mut attrs_map = rhai::Map::new();
        attrs_map.insert("time".into(), rhai::Dynamic::from_float(1.5));
        attrs_map.insert("speed".into(), rhai::Dynamic::from_float(2.0));
        attrs_map.insert("timeOffset".into(), rhai::Dynamic::from_float(0.5));
        attrs_map.insert("seek".into(), rhai::Dynamic::from_float(0.25));
        attrs_map.insert("smil".into(), rhai::Dynamic::from_bool(true));
        map.insert("attrs".into(), rhai::Dynamic::from(attrs_map));

        let mut content = None;
        let mut style_patches = std::collections::HashMap::new();
        let mut attr_patches = std::collections::HashMap::new();
        let mut affects_layout = false;
        super::apply_hook_map(
            &map,
            &mut content,
            &mut style_patches,
            &mut attr_patches,
            &mut affects_layout,
            "test",
        )
        .unwrap();
        assert!(!affects_layout);
        assert_eq!(attr_patches.len(), 5);
    }
}
