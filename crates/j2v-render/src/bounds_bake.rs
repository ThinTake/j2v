//! Layout-backed two-pass baking for runtime CSS / Rhai clock + bounds refs.
//!
//! Runs before `j2v_template` frame pre-baking: assigns deterministic synthetic
//! IDs to id-less nodes, checks per-scene layout dependency cycles, computes one
//! base layout pass per scene/overlay, resolves static `el(...)` references
//! (including static `@keyframes`), then hands a lazy, cache-backed
//! [`FrameBakeLayout`] provider to the frame pre-baker so `bounds()` / dynamic
//! `el(...)` / clock-var CSS pre-bake into O(1) node frame tables. Skia workers
//! execute zero Rhai and zero CSS expression parsing.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use crate::fonts::FontRegistry;
use crate::layout_bridge::{
    compute_scene_layout, compute_scene_layout_at, get_node_key, node_has_layout_animations,
    ComputedSceneLayout, OVERLAYS_LAYOUT_KEY,
};
use crate::painter::eval_node_anim_with_keyframes;
use crate::svg::SvgCache;
use crate::target::{parse_target_selector, resolve_target_rect, SubTarget, TargetResolveContext};
use j2v_template::FrameBakeLayout;
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::animation::PropertyAnimation;
use j2v_types::computed::DEFAULT_ROOT_FONT_SIZE;
use j2v_types::{
    apply_declaration, contains_el_fn, contains_time_var, extract_el_refs,
    is_layout_affecting_style_prop, norm_key, split_top_level_args, BoundsLookup, ElementBounds,
    StyleContext,
};

/// Fast-path check: true when any node uses runtime clock CSS vars, `el(...)`
/// references, bounds-related Rhai scripts, or runtime animation expressions.
pub fn project_needs_layout_for_bake(project: &ResolvedProject) -> bool {
    project
        .scenes
        .iter()
        .any(|sc| sc.nodes.iter().any(node_tree_needs_layout))
        || project.overlays.iter().any(node_tree_needs_layout)
        || project.keyframes.values().any(|rule| {
            rule.stops.iter().any(|stop| {
                stop.style
                    .raw_css_decls
                    .values()
                    .any(|raw| contains_time_var(raw) || contains_el_fn(raw))
            })
        })
}

fn script_uses_bounds(src: &str) -> bool {
    src.contains("bounds(")
        || src.contains("visual_bounds(")
        || src.contains("self_bounds(")
        || src.contains("parent_bounds(")
        || src.contains("bounds_or(")
}

fn anim_uses_runtime_exprs(anim: &PropertyAnimation) -> bool {
    anim.properties.values().any(|kf| {
        [kf.from.as_ref(), Some(&kf.to)]
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .any(|s| contains_time_var(s) || contains_el_fn(s))
    })
}

fn node_tree_needs_layout(node: &ResolvedNode) -> bool {
    let runtime_script = node.node.on_frame.as_deref().is_some_and(script_uses_bounds)
        || node.node.script.as_deref().is_some_and(script_uses_bounds)
        || node
            .node
            .frame_exprs
            .values()
            .any(|s| script_uses_bounds(s));
    let runtime_css = node.node.style.as_ref().is_some_and(|s| {
        s.raw_css_decls
            .values()
            .any(|v| contains_time_var(v) || contains_el_fn(v))
    });
    let runtime_anim = node.node.animations.iter().any(anim_uses_runtime_exprs);
    runtime_script
        || runtime_css
        || runtime_anim
        || node.children.iter().any(node_tree_needs_layout)
}

// ---------------------------------------------------------------------------
// Deterministic synthetic IDs for id-less nodes
// ---------------------------------------------------------------------------

fn collect_existing_ids(nodes: &[ResolvedNode], used: &mut HashSet<String>) {
    for node in nodes {
        if let Some(id) = node.id.as_deref().or(node.node.id.as_deref()) {
            used.insert(id.to_string());
        }
        collect_existing_ids(&node.children, used);
    }
}

fn assign_ids_in_slice(nodes: &mut [ResolvedNode], used: &mut HashSet<String>, counter: &mut u64) {
    for node in nodes.iter_mut() {
        if node.id.is_none() && node.node.id.is_none() {
            loop {
                let candidate = format!("__j2v_n{}", *counter);
                *counter += 1;
                if used.insert(candidate.clone()) {
                    node.id = Some(candidate);
                    break;
                }
            }
        }
        assign_ids_in_slice(&mut node.children, used, counter);
    }
}

/// Assigns deterministic unique `ResolvedNode.id` values to nodes without an
/// explicit `id` (leaving `node.node.id` untouched). Ensures `self_bounds()`,
/// `parent_bounds()`, static layout, dynamic layout, and frame baking all
/// share identical keys instead of raw pointer addresses (`{:p}`).
fn assign_missing_node_ids(project: &mut ResolvedProject) {
    let mut used = HashSet::new();
    for scene in &project.scenes {
        collect_existing_ids(&scene.nodes, &mut used);
    }
    collect_existing_ids(&project.overlays, &mut used);
    let mut counter = 0u64;
    for scene in &mut project.scenes {
        assign_ids_in_slice(&mut scene.nodes, &mut used, &mut counter);
    }
    assign_ids_in_slice(&mut project.overlays, &mut used, &mut counter);
}

// ---------------------------------------------------------------------------
// Per-scene cycle detection
// ---------------------------------------------------------------------------

/// Detects cycles in layout-affecting `el(...)` dependencies within each scene
/// and within overlays independently, returning a `TemplateError::Bake` naming
/// the cycle path.
pub fn check_layout_el_cycles(
    project: &ResolvedProject,
) -> Result<(), j2v_template::TemplateError> {
    for scene in &project.scenes {
        let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
        collect_layout_el_graph(&scene.nodes, &mut graph);
        check_single_graph(graph)?;
    }
    let mut overlay_graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
    collect_layout_el_graph(&project.overlays, &mut overlay_graph);
    check_single_graph(overlay_graph)?;
    Ok(())
}

fn check_single_graph(
    mut graph: BTreeMap<String, Vec<String>>,
) -> Result<(), j2v_template::TemplateError> {
    for deps in graph.values_mut() {
        deps.sort();
        deps.dedup();
    }
    let mut state: HashMap<String, u8> = HashMap::new();
    let mut stack: Vec<String> = Vec::new();
    let keys: Vec<String> = graph.keys().cloned().collect();
    for start in keys {
        if state.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        if let Some(cycle) = dfs_cycle(&start, &graph, &mut state, &mut stack) {
            let path = cycle.join(" -> ");
            return Err(j2v_template::TemplateError::Bake {
                node: cycle.first().cloned().unwrap_or_default(),
                at: String::new(),
                reason: format!("cyclic layout reference detected: {}", path),
            });
        }
    }
    Ok(())
}

fn collect_layout_el_graph(nodes: &[ResolvedNode], graph: &mut BTreeMap<String, Vec<String>>) {
    for node in nodes {
        let id = node.id.clone().or_else(|| node.node.id.clone());
        if let Some(id) = id {
            let mut refs: Vec<String> = Vec::new();
            if let Some(style) = &node.node.style {
                for (prop, raw) in &style.raw_css_decls {
                    if is_layout_affecting_style_prop(prop) && contains_el_fn(raw) {
                        refs.extend(
                            extract_el_refs(raw)
                                .into_iter()
                                .map(|r| parse_target_selector(&r).node_id),
                        );
                    }
                }
            }
            for anim in &node.node.animations {
                for (prop, kf) in &anim.properties {
                    if !is_layout_affecting_style_prop(prop) {
                        continue;
                    }
                    for val in [kf.from.as_ref(), Some(&kf.to)].into_iter().flatten() {
                        if let Some(s) = val.as_str() {
                            if contains_el_fn(s) {
                                refs.extend(
                                    extract_el_refs(s)
                                        .into_iter()
                                        .map(|r| parse_target_selector(&r).node_id),
                                );
                            }
                        }
                    }
                }
            }
            refs.retain(|r| !r.is_empty());
            graph.entry(id).or_default().extend(refs);
        }
        collect_layout_el_graph(&node.children, graph);
    }
}

fn dfs_cycle(
    node: &str,
    graph: &BTreeMap<String, Vec<String>>,
    state: &mut HashMap<String, u8>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    state.insert(node.to_string(), 1);
    stack.push(node.to_string());
    if let Some(deps) = graph.get(node) {
        for dep in deps {
            match state.get(dep).copied().unwrap_or(0) {
                1 => {
                    let pos = stack.iter().position(|s| s == dep).unwrap_or(0);
                    let mut cycle: Vec<String> = stack[pos..].to_vec();
                    cycle.push(dep.clone());
                    return Some(cycle);
                }
                0 => {
                    if let Some(cycle) = dfs_cycle(dep, graph, state, stack) {
                        return Some(cycle);
                    }
                }
                _ => {}
            }
        }
    }
    stack.pop();
    state.insert(node.to_string(), 2);
    None
}

// ---------------------------------------------------------------------------
// Layout snapshots, caching, and bounds lookup
// ---------------------------------------------------------------------------

struct BakedLayouts {
    scenes: HashMap<String, Arc<ComputedSceneLayout>>,
    overlays: Arc<ComputedSceneLayout>,
}

fn compute_all_layouts(project: &ResolvedProject, fonts: &FontRegistry) -> BakedLayouts {
    let w = project.width as f32;
    let h = project.height as f32;
    let mut scenes = HashMap::new();
    for scene in &project.scenes {
        let refs: Vec<&ResolvedNode> = scene.nodes.iter().collect();
        scenes.insert(
            scene.id.clone(),
            Arc::new(compute_scene_layout(&refs, w, h, fonts)),
        );
    }
    let refs: Vec<&ResolvedNode> = project.overlays.iter().collect();
    let overlays = Arc::new(compute_scene_layout(&refs, w, h, fonts));
    BakedLayouts { scenes, overlays }
}

fn build_id_paths(nodes: &[ResolvedNode], prefix: &mut Vec<usize>, out: &mut HashMap<String, Vec<usize>>) {
    for (idx, node) in nodes.iter().enumerate() {
        prefix.push(idx);
        if let Some(id) = node.id.as_deref() {
            out.entry(id.to_string()).or_insert_with(|| prefix.clone());
        }
        if let Some(id) = node.node.id.as_deref() {
            out.entry(id.to_string()).or_insert_with(|| prefix.clone());
        }
        build_id_paths(&node.children, prefix, out);
        prefix.pop();
    }
}

fn node_at_path<'a>(nodes: &'a [ResolvedNode], path: &[usize]) -> Option<&'a ResolvedNode> {
    let (&first, rest) = path.split_first()?;
    let mut cur = nodes.get(first)?;
    for &idx in rest {
        cur = cur.children.get(idx)?;
    }
    Some(cur)
}

fn node_at_path_mut<'a>(nodes: &'a mut [ResolvedNode], path: &[usize]) -> Option<&'a mut ResolvedNode> {
    let (&first, rest) = path.split_first()?;
    let mut cur = nodes.get_mut(first)?;
    for &idx in rest {
        cur = cur.children.get_mut(idx)?;
    }
    Some(cur)
}

struct ScopeSnapshot {
    key: String,
    start_time: f64,
    duration: f64,
    nodes: RefCell<Arc<Vec<ResolvedNode>>>,
    id_paths: HashMap<String, Vec<usize>>,
    bake_order: Vec<Vec<usize>>,
    static_layout: RefCell<Arc<ComputedSceneLayout>>,
}

impl ScopeSnapshot {
    fn new(
        key: String,
        start_time: f64,
        duration: f64,
        nodes: Vec<ResolvedNode>,
        bake_order: Vec<Vec<usize>>,
        static_layout: Arc<ComputedSceneLayout>,
    ) -> Self {
        let mut id_paths = HashMap::new();
        let mut prefix = Vec::new();
        build_id_paths(&nodes, &mut prefix, &mut id_paths);
        Self {
            key,
            start_time,
            duration,
            nodes: RefCell::new(Arc::new(nodes)),
            id_paths,
            bake_order,
            static_layout: RefCell::new(static_layout),
        }
    }

    fn nodes_arc(&self) -> Arc<Vec<ResolvedNode>> {
        Arc::clone(&self.nodes.borrow())
    }

    fn static_layout_arc(&self) -> Arc<ComputedSceneLayout> {
        Arc::clone(&self.static_layout.borrow())
    }
}

fn single_node_active_state<'a>(
    node: &'a ResolvedNode,
    scene_time: f64,
    fps: u32,
) -> ActiveNodeState<'a> {
    let local_time = (scene_time - node.resolved_start).max(0.0);
    let lifespan = (node.resolved_end - node.resolved_start).max(0.001);
    let progress = (local_time / lifespan).clamp(0.0, 1.0) as f32;

    let parse_secs = |s: &str, default_rel: f64| -> f64 {
        j2v_timeline::parse_time_value(s)
            .ok()
            .map(|tv| match tv {
                j2v_timeline::TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                _ => default_rel,
            })
            .unwrap_or(0.0)
    };

    let enter_dur = node
        .node
        .animation_in
        .as_ref()
        .map(|a| parse_secs(&a.duration, 0.6))
        .unwrap_or(0.0);
    let enter_delay = node
        .node
        .animation_in
        .as_ref()
        .and_then(|a| a.delay.as_deref())
        .map(|d| parse_secs(d, 0.0))
        .unwrap_or(0.0);
    let enter_progress = if enter_dur > 0.0 {
        if local_time < enter_delay {
            0.0
        } else {
            ((local_time - enter_delay) / enter_dur).clamp(0.0, 1.0) as f32
        }
    } else {
        1.0
    };

    let exit_dur = node
        .node
        .animation_out
        .as_ref()
        .map(|a| parse_secs(&a.duration, 0.6))
        .unwrap_or(0.0);
    let time_until_end = node.resolved_end - scene_time;
    let exit_progress = if exit_dur > 0.0 {
        (1.0 - (time_until_end / exit_dur)).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    ActiveNodeState {
        node,
        local_time,
        progress,
        enter_progress,
        exit_progress,
    }
}

fn node_active_at(node: &ResolvedNode, local_time: f64) -> bool {
    if node.resolved_end <= node.resolved_start {
        local_time + 1e-9 >= node.resolved_start
    } else {
        local_time + 1e-9 >= node.resolved_start && local_time < node.resolved_end
    }
}

fn node_is_dynamic_for_bake(node: &ResolvedNode) -> bool {
    if node
        .node
        .baked_frames
        .as_ref()
        .is_some_and(|b| b.affects_layout)
    {
        return true;
    }
    if node
        .node
        .on_frame
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || !node.node.frame_exprs.is_empty()
    {
        return true;
    }
    if node.node.animation_in.is_some() || node.node.animation_out.is_some() {
        return true;
    }
    if let Some(style) = &node.node.style {
        if style.animation.is_some() || style.animation_name.is_some() {
            return true;
        }
        if style.raw_css_decls.values().any(|v| contains_time_var(v)) {
            return true;
        }
    }
    for anim in &node.node.animations {
        for prop in anim.properties.keys() {
            let stripped = prop
                .strip_prefix("style.")
                .or_else(|| prop.strip_prefix("attrs."))
                .or_else(|| prop.strip_prefix("attr."))
                .unwrap_or(prop);
            let norm = norm_key(stripped);
            if is_layout_affecting_style_prop(&norm)
                || matches!(
                    norm.as_str(),
                    "transform"
                        | "opacity"
                        | "translate"
                        | "rotate"
                        | "scale"
                        | "offset"
                        | "offsetpath"
                        | "offsetdistance"
                        | "offsetrotate"
                        | "offsetanchor"
                        | "offsetposition"
                        | "transformorigin"
                )
            {
                return true;
            }
        }
    }
    false
}

fn transform_rect_aabb(
    mat: glam::Mat4,
    origin_x: f64,
    origin_y: f64,
    lx: f32,
    ly: f32,
    rw: f32,
    rh: f32,
    local_x: f64,
    local_y: f64,
) -> ElementBounds {
    let corners = [(lx, ly), (lx + rw, ly), (lx + rw, ly + rh), (lx, ly + rh)];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (cx, cy) in corners {
        let v = mat * glam::Vec4::new(cx, cy, 0.0, 1.0);
        let (px, py) = if v.w.abs() > 1e-9 {
            (v.x / v.w, v.y / v.w)
        } else {
            (v.x, v.y)
        };
        let ax = origin_x as f32 + px;
        let ay = origin_y as f32 + py;
        min_x = min_x.min(ax);
        min_y = min_y.min(ay);
        max_x = max_x.max(ax);
        max_y = max_y.max(ay);
    }
    ElementBounds {
        x: min_x as f64,
        y: min_y as f64,
        width: (max_x - min_x).max(0.0) as f64,
        height: (max_y - min_y).max(0.0) as f64,
        local_x,
        local_y,
    }
}

type LayoutCache = Rc<RefCell<HashMap<(String, i64), Arc<ComputedSceneLayout>>>>;
type VisualMatrixCache = Rc<RefCell<HashMap<(String, i64, String), glam::Mat4>>>;
type FallbackEntry = (Arc<ScopeSnapshot>, Option<Arc<ComputedSceneLayout>>, f64);

struct BoundsCtx {
    width: f32,
    height: f32,
    fps: u32,
    primary_scope: Arc<ScopeSnapshot>,
    primary_layout: RefCell<Option<Arc<ComputedSceneLayout>>>,
    primary_local_time: f64,
    fallbacks: RefCell<Option<Vec<FallbackEntry>>>,
    fallback_scenes: Vec<Arc<ScopeSnapshot>>,
    is_overlay: bool,
    node_key: String,
    parent_key: Option<String>,
    enforce_active: bool,
    fonts: Arc<FontRegistry>,
    svgs: Arc<SvgCache>,
    keyframes: Arc<BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    layout_cache: LayoutCache,
    visual_matrix_cache: VisualMatrixCache,
}

impl BoundsCtx {
    fn layout_for_scope(
        scope: &ScopeSnapshot,
        local_time: f64,
        width: f32,
        height: f32,
        fonts: &FontRegistry,
        fps: u32,
        cache: &LayoutCache,
    ) -> Arc<ComputedSceneLayout> {
        let nodes = scope.nodes_arc();
        let needs_dynamic = nodes.iter().any(node_has_layout_animations);
        if !needs_dynamic {
            return scope.static_layout_arc();
        }
        let frame_idx = (local_time * fps.max(1) as f64).round() as i64;
        let key = (scope.key.clone(), frame_idx);
        if let Some(hit) = cache.borrow().get(&key) {
            return Arc::clone(hit);
        }
        let refs: Vec<&ResolvedNode> = nodes.iter().collect();
        let computed = Arc::new(compute_scene_layout_at(
            &refs, width, height, fonts, local_time, fps,
        ));
        cache.borrow_mut().insert(key, Arc::clone(&computed));
        computed
    }

    fn ensure_primary_layout(&self) -> Arc<ComputedSceneLayout> {
        if let Some(cached) = self.primary_layout.borrow().as_ref() {
            return Arc::clone(cached);
        }
        let layout = Self::layout_for_scope(
            &self.primary_scope,
            self.primary_local_time,
            self.width,
            self.height,
            self.fonts.as_ref(),
            self.fps,
            &self.layout_cache,
        );
        *self.primary_layout.borrow_mut() = Some(Arc::clone(&layout));
        layout
    }

    fn ensure_fallbacks_initialized(&self) {
        if self.fallbacks.borrow().is_some() {
            return;
        }
        let mut entries = Vec::new();
        if self.is_overlay {
            if self.enforce_active {
                if let Some((scope, local_time)) =
                    active_scene_at(&self.fallback_scenes, self.primary_local_time)
                {
                    entries.push((scope, None, local_time));
                }
            } else {
                for scene in &self.fallback_scenes {
                    let layout = scene.static_layout_arc();
                    entries.push((Arc::clone(scene), Some(layout), 0.0));
                }
            }
        }
        *self.fallbacks.borrow_mut() = Some(entries);
    }

    fn query_scope(
        &self,
        scope: &ScopeSnapshot,
        layout: &ComputedSceneLayout,
        local_time: f64,
        selector: &str,
        sel_node_id: &str,
        sub: &SubTarget,
        visual: bool,
    ) -> Option<ElementBounds> {
        let nodes = scope.nodes_arc();
        let path = scope.id_paths.get(sel_node_id)?;
        let node = node_at_path(&nodes, path)?;
        if self.enforce_active && !node_active_at(node, local_time) {
            return None;
        }
        let node_key = get_node_key(node);
        let node_abs = layout
            .abs_node_bounds
            .get(sel_node_id)
            .or_else(|| layout.abs_node_bounds.get(&node_key))
            .copied();
        let rect = if matches!(sub, SubTarget::Whole) {
            node_abs.or_else(|| layout.node_bounds.get(&node_key).copied())?
        } else {
            let _node_abs = node_abs.or_else(|| layout.node_bounds.get(&node_key).copied())?;
            let scene_nodes: Vec<&ResolvedNode> = nodes.iter().collect();
            let node_lt = (local_time - node.resolved_start).max(0.0);
            let mut local_times = HashMap::with_capacity(2);
            local_times.insert(sel_node_id.to_string(), node_lt);
            if node_key != sel_node_id {
                local_times.insert(node_key.clone(), node_lt);
            }
            let tctx = TargetResolveContext {
                scene_nodes: &scene_nodes,
                abs_bounds: &layout.abs_node_bounds,
                font_registry: &self.fonts,
                svg_cache: &self.svgs,
                paragraph_cache: None,
                local_times: Some(&local_times),
            };
            resolve_target_rect(selector, &tctx)?
        };
        let local_rect = if matches!(sub, SubTarget::Whole) {
            layout.node_bounds.get(&node_key).copied().unwrap_or(rect)
        } else {
            rect
        };
        if visual {
            if matches!(sub, SubTarget::Whole) {
                let w = rect.width() as f32;
                let h = rect.height() as f32;
                if w > 0.0 && h > 0.0 {
                    let mat = self.eval_composed_visual_transform(
                        scope,
                        &nodes,
                        path,
                        local_time,
                        layout,
                    );
                    return Some(transform_rect_aabb(
                        mat,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        w,
                        h,
                        local_rect.x0,
                        local_rect.y0,
                    ));
                }
            } else {
                let node_abs = node_abs.unwrap_or(rect);
                let w = node_abs.width() as f32;
                let h = node_abs.height() as f32;
                if w <= 0.0 || h <= 0.0 {
                    return None;
                }
                let mat = self.eval_composed_visual_transform(
                    scope,
                    &nodes,
                    path,
                    local_time,
                    layout,
                );
                return Some(transform_rect_aabb(
                    mat,
                    0.0,
                    0.0,
                    (rect.x0 - node_abs.x0) as f32,
                    (rect.y0 - node_abs.y0) as f32,
                    rect.width() as f32,
                    rect.height() as f32,
                    local_rect.x0,
                    local_rect.y0,
                ));
            }
        }
        Some(ElementBounds {
            x: rect.x0,
            y: rect.y0,
            width: rect.width(),
            height: rect.height(),
            local_x: local_rect.x0,
            local_y: local_rect.y0,
        })
    }

    fn eval_composed_visual_transform(
        &self,
        scope: &ScopeSnapshot,
        nodes: &[ResolvedNode],
        path: &[usize],
        local_time: f64,
        layout: &ComputedSceneLayout,
    ) -> glam::Mat4 {
        let mut acc = glam::Mat4::IDENTITY;
        let mut prev_abs = (0.0_f64, 0.0_f64);
        let mut has_boxed_ancestor = false;
        for len in 1..=path.len() {
            let Some(cur) = node_at_path(nodes, &path[..len]) else {
                break;
            };
            if matches!(
                cur.node.style.as_ref().and_then(|s| s.display),
                Some(j2v_types::style::Display::Contents)
            ) {
                continue;
            }
            let cur_key = get_node_key(cur);
            let cur_abs = layout
                .abs_node_bounds
                .get(&cur_key)
                .or_else(|| {
                    cur.id
                        .as_deref()
                        .and_then(|id| layout.abs_node_bounds.get(id))
                })
                .copied();
            let is_fixed = matches!(
                cur.node.style.as_ref().and_then(|s| s.position),
                Some(j2v_types::style::Position::Fixed)
            );
            let (dx, dy) = if !has_boxed_ancestor {
                cur_abs
                    .or_else(|| layout.node_bounds.get(&cur_key).copied())
                    .map(|b| (b.x0, b.y0))
                    .unwrap_or((0.0, 0.0))
            } else if is_fixed {
                cur_abs
                    .or_else(|| layout.node_bounds.get(&cur_key).copied())
                    .map(|b| (b.x0 - prev_abs.0, b.y0 - prev_abs.1))
                    .unwrap_or((0.0, 0.0))
            } else if let Some(b) = layout.node_bounds.get(&cur_key) {
                (b.x0, b.y0)
            } else if let Some(b) = cur_abs {
                (b.x0 - prev_abs.0, b.y0 - prev_abs.1)
            } else {
                (0.0, 0.0)
            };
            let local_mat = self.eval_local_visual_matrix(scope, cur, &cur_key, local_time, layout);
            acc = acc
                * glam::Mat4::from_translation(glam::Vec3::new(dx as f32, dy as f32, 0.0))
                * local_mat;
            if let Some(b) = cur_abs {
                prev_abs = (b.x0, b.y0);
            } else {
                prev_abs = (prev_abs.0 + dx, prev_abs.1 + dy);
            }
            has_boxed_ancestor = true;
        }
        acc
    }

    fn eval_local_visual_matrix(
        &self,
        scope: &ScopeSnapshot,
        node: &ResolvedNode,
        key: &str,
        local_time: f64,
        layout: &ComputedSceneLayout,
    ) -> glam::Mat4 {
        let frame_idx = (local_time * self.fps.max(1) as f64).round() as i64;
        let cache_key = (scope.key.clone(), frame_idx, key.to_string());
        if let Some(&mat) = self.visual_matrix_cache.borrow().get(&cache_key) {
            return mat;
        }
        let state = single_node_active_state(node, local_time, self.fps);
        let mut style = node.node.style.clone().unwrap_or_default();
        let mut attrs = node.node.attrs.clone();
        if !node.node.animations.is_empty() {
            let _ = j2v_animation::interpolate::evaluate_property_animations(
                &mut style,
                &mut attrs,
                &node.node.animations,
                state.local_time,
                self.fps,
            );
        }
        if let Some(baked) = node.node.baked_frames.as_ref() {
            if let Some(ov) = baked.for_progress(state.progress as f64) {
                if ov.content.is_some()
                    || !ov.style_patches.is_empty()
                    || !ov.attr_patches.is_empty()
                {
                    let mut content = node.node.content.clone();
                    j2v_types::apply_frame_override(&mut style, &mut attrs, &mut content, ov);
                }
            }
        }
        let (w, h) = self.node_box_size(layout, node, key);
        let (_, mat) = eval_node_anim_with_keyframes(
            &node.node,
            Some(&style),
            &state,
            w,
            h,
            Some(&self.keyframes),
            self.fps as f32,
        );
        self.visual_matrix_cache.borrow_mut().insert(cache_key, mat);
        mat
    }

    fn node_box_size(
        &self,
        layout: &ComputedSceneLayout,
        node: &ResolvedNode,
        key: &str,
    ) -> (f32, f32) {
        let rect = layout
            .abs_node_bounds
            .get(key)
            .or_else(|| layout.node_bounds.get(key))
            .or_else(|| {
                node.id
                    .as_deref()
                    .and_then(|id| layout.abs_node_bounds.get(id))
            });
        match rect {
            Some(r) => (r.width() as f32, r.height() as f32),
            None => (1.0, 1.0),
        }
    }

    fn bounds_from_layout(&self, key: &str) -> Option<ElementBounds> {
        let layout = self.ensure_primary_layout();
        let rect = layout
            .abs_node_bounds
            .get(key)
            .or_else(|| layout.node_bounds.get(key))
            .copied()?;
        let local = layout.node_bounds.get(key).copied().unwrap_or(rect);
        Some(ElementBounds {
            x: rect.x0,
            y: rect.y0,
            width: rect.width(),
            height: rect.height(),
            local_x: local.x0,
            local_y: local.y0,
        })
    }
}

impl BoundsLookup for BoundsCtx {
    fn get_bounds(&self, selector: &str, visual: bool) -> Option<ElementBounds> {
        let sel = parse_target_selector(selector);
        if sel.node_id.is_empty() {
            return None;
        }
        let primary_layout = self.ensure_primary_layout();
        if let Some(b) = self.query_scope(
            &self.primary_scope,
            &primary_layout,
            self.primary_local_time,
            selector,
            &sel.node_id,
            &sel.sub,
            visual,
        ) {
            return Some(b);
        }
        if !self.is_overlay {
            return None;
        }
        self.ensure_fallbacks_initialized();
        let fb_len = self.fallbacks.borrow().as_ref().map(|v| v.len()).unwrap_or(0);
        for idx in 0..fb_len {
            let (scope, cached_layout, local_time) = {
                let borrow = self.fallbacks.borrow();
                let list = borrow.as_ref()?;
                let (s, l, lt) = &list[idx];
                (Arc::clone(s), l.clone(), *lt)
            };
            let layout = match cached_layout {
                Some(l) => l,
                None => {
                    let computed = Self::layout_for_scope(
                        &scope,
                        local_time,
                        self.width,
                        self.height,
                        self.fonts.as_ref(),
                        self.fps,
                        &self.layout_cache,
                    );
                    if let Some(list) = self.fallbacks.borrow_mut().as_mut() {
                        list[idx].1 = Some(Arc::clone(&computed));
                    }
                    computed
                }
            };
            if let Some(b) = self.query_scope(
                &scope,
                &layout,
                local_time,
                selector,
                &sel.node_id,
                &sel.sub,
                visual,
            ) {
                return Some(b);
            }
        }
        None
    }

    fn self_bounds(&self) -> Option<ElementBounds> {
        if self.node_key.is_empty() {
            return None;
        }
        self.bounds_from_layout(&self.node_key)
    }

    fn parent_bounds(&self) -> Option<ElementBounds> {
        let parent = self.parent_key.as_deref()?;
        self.bounds_from_layout(parent)
    }
}

fn active_scene_at(
    scenes: &[Arc<ScopeSnapshot>],
    global_time: f64,
) -> Option<(Arc<ScopeSnapshot>, f64)> {
    if scenes.is_empty() {
        return None;
    }
    let idx = scenes
        .iter()
        .position(|s| global_time >= s.start_time && global_time < s.start_time + s.duration)
        .or_else(|| scenes.iter().rposition(|s| global_time >= s.start_time))
        .unwrap_or(0);
    let scope = Arc::clone(&scenes[idx]);
    let local_time = global_time - scope.start_time;
    Some((scope, local_time))
}

/// Layout-backed [`FrameBakeLayout`] passed to `j2v_template` pre-baking.
pub struct RenderBakeLayout {
    width: f32,
    height: f32,
    fps: u32,
    fonts: Arc<FontRegistry>,
    svgs: Arc<SvgCache>,
    keyframes: RefCell<Arc<BTreeMap<String, j2v_types::animation::KeyframesRule>>>,
    scenes: Vec<Arc<ScopeSnapshot>>,
    overlays: Option<Arc<ScopeSnapshot>>,
    dynamic_ids: HashMap<(String, String), bool>,
    layout_cache: LayoutCache,
    visual_matrix_cache: VisualMatrixCache,
}

impl RenderBakeLayout {
    fn new(
        project: &ResolvedProject,
        layouts: &BakedLayouts,
        fonts: &FontRegistry,
        svgs: &SvgCache,
    ) -> Self {
        let width = project.width as f32;
        let height = project.height as f32;
        let fps = project.fps.max(1);
        let fonts = Arc::new(fonts.clone());
        let svgs = Arc::new(svgs.clone());
        let mut scenes = Vec::with_capacity(project.scenes.len());
        let mut dynamic_ids = HashMap::new();
        let mut any_scene_dynamic: HashSet<String> = HashSet::new();
        for scene in &project.scenes {
            let mut scope_deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
            collect_scope_deps(
                &scene.nodes,
                &project.keyframes,
                fps,
                &mut scope_deps,
            );
            let mut scope_dyn: HashMap<String, bool> = HashMap::new();
            compute_scope_dynamic_ids(&scene.nodes, &scope_deps, None, &mut scope_dyn);
            for (id, is_dyn) in scope_dyn {
                if is_dyn {
                    any_scene_dynamic.insert(id.clone());
                }
                dynamic_ids.insert((scene.id.clone(), id), is_dyn);
            }
            let bake_order = compute_bake_order(&scene.nodes, &scope_deps);
            let static_layout = layouts
                .scenes
                .get(&scene.id)
                .cloned()
                .unwrap_or_else(|| {
                    let refs: Vec<&ResolvedNode> = scene.nodes.iter().collect();
                    Arc::new(compute_scene_layout(&refs, width, height, fonts.as_ref()))
                });
            scenes.push(Arc::new(ScopeSnapshot::new(
                scene.id.clone(),
                scene.start_time,
                scene.duration,
                scene.nodes.clone(),
                bake_order,
                static_layout,
            )));
        }
        let mut overlay_deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
        collect_scope_deps(
            &project.overlays,
            &project.keyframes,
            fps,
            &mut overlay_deps,
        );
        let mut overlay_dyn: HashMap<String, bool> = HashMap::new();
        compute_scope_dynamic_ids(
            &project.overlays,
            &overlay_deps,
            Some(&any_scene_dynamic),
            &mut overlay_dyn,
        );
        for (id, is_dyn) in overlay_dyn {
            dynamic_ids.insert((OVERLAYS_LAYOUT_KEY.to_string(), id), is_dyn);
        }
        let overlay_bake_order = compute_bake_order(&project.overlays, &overlay_deps);
        let overlays = Some(Arc::new(ScopeSnapshot::new(
            OVERLAYS_LAYOUT_KEY.to_string(),
            0.0,
            project.total_duration,
            project.overlays.clone(),
            overlay_bake_order,
            Arc::clone(&layouts.overlays),
        )));
        Self {
            width,
            height,
            fps,
            fonts,
            svgs,
            keyframes: RefCell::new(Arc::new(project.keyframes.clone())),
            scenes,
            overlays,
            dynamic_ids,
            layout_cache: Rc::new(RefCell::new(HashMap::new())),
            visual_matrix_cache: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    fn scope_by_id(&self, scene_id: Option<&str>) -> Option<Arc<ScopeSnapshot>> {
        match scene_id {
            Some(id) => self.scenes.iter().find(|s| s.key == id).cloned(),
            None => self.overlays.clone(),
        }
    }

    fn invalidate_scope_caches(&self, scope_key: &str) {
        self.layout_cache
            .borrow_mut()
            .retain(|(k, _), _| k != scope_key);
        self.visual_matrix_cache
            .borrow_mut()
            .retain(|(k, _, _), _| k != scope_key);
    }

    fn sync_layouts(&self, layouts: &BakedLayouts) {
        for scene in &self.scenes {
            if let Some(l) = layouts.scenes.get(&scene.key) {
                *scene.static_layout.borrow_mut() = Arc::clone(l);
            }
        }
        if let Some(ov) = &self.overlays {
            *ov.static_layout.borrow_mut() = Arc::clone(&layouts.overlays);
        }
        self.layout_cache.borrow_mut().clear();
        self.visual_matrix_cache.borrow_mut().clear();
    }

    fn sync_node_style(
        &self,
        scope_idx: Option<usize>,
        path: &[usize],
        node: &ResolvedNode,
    ) {
        let target_scope = match scope_idx {
            Some(si) => self.scenes.get(si),
            None => self.overlays.as_ref(),
        };
        if let Some(scope) = target_scope {
            let mut arc = scope.nodes.borrow_mut();
            let vec = Arc::make_mut(&mut *arc);
            if let Some(dst) = node_at_path_mut(vec, path) {
                dst.node.style = node.node.style.clone();
                dst.node.animations = node.node.animations.clone();
            }
        }
    }

    fn sync_keyframes(&self, keyframes: &BTreeMap<String, j2v_types::animation::KeyframesRule>) {
        *self.keyframes.borrow_mut() = Arc::new(keyframes.clone());
    }

    fn make_ctx(
        &self,
        scene_id: Option<&str>,
        node_key: &str,
        parent_key: Option<&str>,
        global_time: f64,
        scene_time: f64,
        enforce_active: bool,
    ) -> Option<BoundsCtx> {
        let primary_scope = self.scope_by_id(scene_id)?;
        let primary_local_time = if scene_id.is_some() {
            scene_time
        } else {
            global_time
        };
        let is_overlay = scene_id.is_none();
        Some(BoundsCtx {
            width: self.width,
            height: self.height,
            fps: self.fps,
            primary_scope,
            primary_layout: RefCell::new(None),
            primary_local_time,
            fallbacks: RefCell::new(None),
            fallback_scenes: if is_overlay {
                self.scenes.clone()
            } else {
                Vec::new()
            },
            is_overlay,
            node_key: node_key.to_string(),
            parent_key: parent_key.map(|s| s.to_string()),
            enforce_active,
            fonts: Arc::clone(&self.fonts),
            svgs: Arc::clone(&self.svgs),
            keyframes: Arc::clone(&self.keyframes.borrow()),
            layout_cache: Rc::clone(&self.layout_cache),
            visual_matrix_cache: Rc::clone(&self.visual_matrix_cache),
        })
    }

    fn lookup_static(
        &self,
        scene_id: Option<&str>,
        node_key: &str,
        parent_key: Option<&str>,
    ) -> Rc<dyn BoundsLookup> {
        match self.make_ctx(scene_id, node_key, parent_key, 0.0, 0.0, false) {
            Some(ctx) => Rc::new(ctx),
            None => Rc::new(EmptyBounds),
        }
    }
}

struct EmptyBounds;

impl BoundsLookup for EmptyBounds {
    fn get_bounds(&self, _selector: &str, _visual: bool) -> Option<ElementBounds> {
        None
    }
    fn self_bounds(&self) -> Option<ElementBounds> {
        None
    }
    fn parent_bounds(&self) -> Option<ElementBounds> {
        None
    }
}

impl j2v_template::FrameBakeLayout for RenderBakeLayout {
    fn lookup_at(
        &self,
        scene_id: Option<&str>,
        node_key: &str,
        parent_key: Option<&str>,
        global_time: f64,
        scene_time: f64,
    ) -> Rc<dyn BoundsLookup> {
        match self.make_ctx(
            scene_id,
            node_key,
            parent_key,
            global_time,
            scene_time,
            true,
        ) {
            Some(ctx) => Rc::new(ctx),
            None => Rc::new(EmptyBounds),
        }
    }

    fn target_is_dynamic(&self, scene_id: Option<&str>, selector: &str) -> bool {
        let sel = parse_target_selector(selector);
        if sel.node_id.is_empty() {
            return false;
        }
        if let Some(sid) = scene_id {
            return self
                .dynamic_ids
                .get(&(sid.to_string(), sel.node_id))
                .copied()
                .unwrap_or(false);
        }
        if let Some(&dyn_flag) = self
            .dynamic_ids
            .get(&(OVERLAYS_LAYOUT_KEY.to_string(), sel.node_id.clone()))
        {
            return dyn_flag;
        }
        self.scenes.iter().any(|scene| {
            self.dynamic_ids
                .get(&(scene.key.clone(), sel.node_id.clone()))
                .copied()
                .unwrap_or(false)
        })
    }

    fn bake_order(&self, scene_id: Option<&str>) -> Option<Vec<Vec<usize>>> {
        let scope = self.scope_by_id(scene_id)?;
        Some(scope.bake_order.clone())
    }

    fn on_node_baked(
        &self,
        scene_id: Option<&str>,
        node_key: &str,
        baked_node: &ResolvedNode,
    ) {
        let Some(scope) = self.scope_by_id(scene_id) else {
            return;
        };
        let Some(path) = scope.id_paths.get(node_key) else {
            return;
        };
        {
            let mut arc = scope.nodes.borrow_mut();
            let vec = Arc::make_mut(&mut *arc);
            if let Some(node) = node_at_path_mut(vec, path) {
                node.node.baked_frames = baked_node.node.baked_frames.clone();
                node.node.animations = baked_node.node.animations.clone();
                node.node.style = baked_node.node.style.clone();
            }
        }
        self.invalidate_scope_caches(&scope.key);
    }
}

fn extract_script_bounds_refs(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'"' || b == b'\'' || b == b'`' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            let prev_ident = start > 0
                && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if !prev_ident {
                let ident = &src[start..i];
                if matches!(ident, "bounds" | "visual_bounds" | "bounds_or") {
                    let mut j = i;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if bytes.get(j) == Some(&b'(') {
                        j += 1;
                        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if let Some(&q) = bytes.get(j) {
                            if q == b'"' || q == b'\'' {
                                j += 1;
                                let lit_start = j;
                                while j < bytes.len() && bytes[j] != q {
                                    if bytes[j] == b'\\' && j + 1 < bytes.len() {
                                        j += 2;
                                        continue;
                                    }
                                    j += 1;
                                }
                                if j < bytes.len() {
                                    let sel = parse_target_selector(&src[lit_start..j]);
                                    if !sel.node_id.is_empty() {
                                        out.push(sel.node_id);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

fn collect_scope_deps(
    nodes: &[ResolvedNode],
    keyframes: &BTreeMap<String, j2v_types::animation::KeyframesRule>,
    fps: u32,
    out: &mut BTreeMap<String, Vec<String>>,
) {
    fn walk(
        nodes: &[ResolvedNode],
        parent_key: Option<&str>,
        keyframes: &BTreeMap<String, j2v_types::animation::KeyframesRule>,
        fps: u32,
        out: &mut BTreeMap<String, Vec<String>>,
    ) {
        for node in nodes {
            let key = get_node_key(node);
            let mut refs: Vec<String> = Vec::new();
            if let Some(style) = &node.node.style {
                for raw in style.raw_css_decls.values() {
                    if contains_el_fn(raw) {
                        refs.extend(
                            extract_el_refs(raw)
                                .into_iter()
                                .map(|r| parse_target_selector(&r).node_id),
                        );
                    }
                }
                for sp in j2v_animation::parse_animation_specs(style, fps as f32) {
                    if let Some(rule) = keyframes.get(&sp.name) {
                        for stop in &rule.stops {
                            for raw in stop.style.raw_css_decls.values() {
                                if contains_el_fn(raw) {
                                    refs.extend(
                                        extract_el_refs(raw)
                                            .into_iter()
                                            .map(|r| parse_target_selector(&r).node_id),
                                    );
                                }
                            }
                        }
                    }
                }
            }
            for anim in &node.node.animations {
                for kf in anim.properties.values() {
                    for val in [kf.from.as_ref(), Some(&kf.to)].into_iter().flatten() {
                        if let Some(s) = val.as_str() {
                            if contains_el_fn(s) {
                                refs.extend(
                                    extract_el_refs(s)
                                        .into_iter()
                                        .map(|r| parse_target_selector(&r).node_id),
                                );
                            }
                        }
                    }
                }
            }
            let mut uses_parent_bounds = false;
            for src in node
                .node
                .on_frame
                .as_deref()
                .into_iter()
                .chain(node.node.script.as_deref())
                .chain(node.node.frame_exprs.values().map(String::as_str))
            {
                if src.contains("parent_bounds(") {
                    uses_parent_bounds = true;
                }
                refs.extend(extract_script_bounds_refs(src));
            }
            if uses_parent_bounds {
                if let Some(pk) = parent_key {
                    refs.push(pk.to_string());
                }
            }
            refs.retain(|r| !r.is_empty() && r != &key);
            refs.sort();
            refs.dedup();
            if !refs.is_empty() {
                out.entry(key.clone()).or_default().extend(refs);
            }
            walk(&node.children, Some(key.as_str()), keyframes, fps, out);
        }
    }
    walk(nodes, None, keyframes, fps, out);
}

fn propagate_dynamic_to_children(
    nodes: &[ResolvedNode],
    parent_dynamic: bool,
    dyn_map: &mut HashMap<String, bool>,
) -> bool {
    let mut changed = false;
    for node in nodes {
        let key = get_node_key(node);
        let cur = dyn_map.get(&key).copied().unwrap_or(false);
        let next = cur || parent_dynamic;
        if next && !cur {
            dyn_map.insert(key.clone(), true);
            changed = true;
        }
        if let Some(id) = node.node.id.as_deref() {
            if id != key {
                let id_cur = dyn_map.get(id).copied().unwrap_or(false);
                if next && !id_cur {
                    dyn_map.insert(id.to_string(), true);
                    changed = true;
                }
            }
        }
        changed |= propagate_dynamic_to_children(&node.children, next, dyn_map);
    }
    changed
}

fn compute_scope_dynamic_ids(
    nodes: &[ResolvedNode],
    scope_deps: &BTreeMap<String, Vec<String>>,
    extra_dynamic: Option<&HashSet<String>>,
    out: &mut HashMap<String, bool>,
) {
    fn seed(nodes: &[ResolvedNode], parent_dyn: bool, out: &mut HashMap<String, bool>) {
        for node in nodes {
            let key = get_node_key(node);
            let is_dyn = parent_dyn || node_is_dynamic_for_bake(node);
            out.insert(key.clone(), is_dyn);
            if let Some(id) = node.node.id.as_deref() {
                if id != key {
                    out.insert(id.to_string(), is_dyn);
                }
            }
            seed(&node.children, is_dyn, out);
        }
    }
    seed(nodes, false, out);

    // Transitive fixed point: a node referencing a dynamic target (or sitting
    // inside a dynamic ancestor) is itself dynamic for downstream consumers.
    loop {
        let mut changed = false;
        for (consumer, targets) in scope_deps {
            if out.get(consumer).copied().unwrap_or(false) {
                continue;
            }
            let dep_is_dynamic = targets.iter().any(|t| {
                out.get(t).copied().unwrap_or(false)
                    || extra_dynamic.is_some_and(|ex| ex.contains(t))
            });
            if dep_is_dynamic {
                out.insert(consumer.clone(), true);
                changed = true;
            }
        }
        if propagate_dynamic_to_children(nodes, false, out) {
            changed = true;
        }
        if !changed {
            break;
        }
    }
}

fn compute_bake_order(
    nodes: &[ResolvedNode],
    scope_deps: &BTreeMap<String, Vec<String>>,
) -> Vec<Vec<usize>> {
    fn collect_paths(
        nodes: &[ResolvedNode],
        prefix: &mut Vec<usize>,
        entries: &mut Vec<(String, Vec<usize>)>,
        id_to_idx: &mut HashMap<String, usize>,
    ) {
        for (i, node) in nodes.iter().enumerate() {
            prefix.push(i);
            let idx = entries.len();
            let key = get_node_key(node);
            id_to_idx.entry(key.clone()).or_insert(idx);
            if let Some(id) = node.node.id.as_deref() {
                id_to_idx.entry(id.to_string()).or_insert(idx);
            }
            entries.push((key, prefix.clone()));
            collect_paths(&node.children, prefix, entries, id_to_idx);
            prefix.pop();
        }
    }
    let mut entries = Vec::new();
    let mut id_to_idx = HashMap::new();
    let mut prefix = Vec::new();
    collect_paths(nodes, &mut prefix, &mut entries, &mut id_to_idx);
    let n = entries.len();
    if n <= 1 || scope_deps.is_empty() {
        return entries.into_iter().map(|(_, p)| p).collect();
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg: Vec<usize> = vec![0; n];
    let mut seen_edges: HashSet<(usize, usize)> = HashSet::new();
    for (consumer_id, targets) in scope_deps {
        let Some(&c_idx) = id_to_idx.get(consumer_id) else {
            continue;
        };
        for target_id in targets {
            let Some(&t_idx) = id_to_idx.get(target_id) else {
                continue;
            };
            if t_idx != c_idx && seen_edges.insert((t_idx, c_idx)) {
                adj[t_idx].push(c_idx);
                in_deg[c_idx] += 1;
            }
        }
    }

    // Kahn's topological sort with document-order tie-breaking.
    let mut ready: BTreeSet<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
    let mut ordered: Vec<usize> = Vec::with_capacity(n);
    let mut emitted = vec![false; n];
    while let Some(u) = ready.pop_first() {
        ordered.push(u);
        emitted[u] = true;
        for &v in &adj[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                ready.insert(v);
            }
        }
    }
    // Any remaining nodes (e.g. mutual non-layout `el-visual` cycle) keep
    // deterministic document order.
    if ordered.len() < n {
        for i in 0..n {
            if !emitted[i] {
                ordered.push(i);
            }
        }
    }
    ordered
        .into_iter()
        .map(|i| entries[i].1.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// Static post-layout resolution + static @keyframes specialization
// ---------------------------------------------------------------------------

struct StaticExpr {
    scope: Option<usize>,
    path: Vec<usize>,
    node_key: String,
    parent_key: Option<String>,
    prop: String,
    compiled: j2v_types::css_math::CompiledRuntimeExpr,
    em_base: f32,
    is_rtl: bool,
    deps: Vec<String>,
    layout_affecting: bool,
    last: Option<String>,
}

fn apply_static_declaration(
    style: &mut j2v_types::style::Style,
    prop: &str,
    val: &str,
    is_rtl: bool,
) {
    let nk = norm_key(prop);
    if let Some(expanded) = j2v_types::style_string::expand_logical_declaration(&nk, val, is_rtl) {
        for (phys, token) in expanded {
            apply_declaration(style, &phys, &token);
        }
    } else {
        apply_declaration(style, prop, val);
    }
}

fn topo_sort_static_exprs(exprs: Vec<StaticExpr>) -> Vec<StaticExpr> {
    let n = exprs.len();
    if n <= 1 {
        return exprs;
    }
    let mut producers: HashMap<(Option<usize>, String), Vec<usize>> = HashMap::new();
    for (i, e) in exprs.iter().enumerate() {
        producers
            .entry((e.scope, e.node_key.clone()))
            .or_default()
            .push(i);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg: Vec<usize> = vec![0; n];
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    for (i, e) in exprs.iter().enumerate() {
        for dep in &e.deps {
            if let Some(prods) = producers.get(&(e.scope, dep.clone())) {
                for &p in prods {
                    if p != i && seen.insert((p, i)) {
                        adj[p].push(i);
                        in_deg[i] += 1;
                    }
                }
            }
        }
    }
    let mut ready: BTreeSet<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut emitted = vec![false; n];
    while let Some(u) = ready.pop_first() {
        order.push(u);
        emitted[u] = true;
        for &v in &adj[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                ready.insert(v);
            }
        }
    }
    if order.len() < n {
        for i in 0..n {
            if !emitted[i] {
                order.push(i);
            }
        }
    }
    let mut slots: Vec<Option<StaticExpr>> = exprs.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

fn collect_static_exprs(
    nodes: &[ResolvedNode],
    scope: Option<usize>,
    scope_id: Option<&str>,
    parent_key: Option<&str>,
    prefix: &mut Vec<usize>,
    layout: &RenderBakeLayout,
    out: &mut Vec<StaticExpr>,
) {
    for (idx, node) in nodes.iter().enumerate() {
        prefix.push(idx);
        let key = get_node_key(node);
        let em_base = node_em_base(node);
        let is_rtl = matches!(
            node.node.style.as_ref().and_then(|s| s.direction),
            Some(j2v_types::style::Direction::Rtl)
        );
        if let Some(style) = &node.node.style {
            for (prop, raw) in &style.raw_css_decls {
                if !contains_el_fn(raw) || contains_time_var(raw) {
                    continue;
                }
                let refs = extract_el_refs(raw);
                if refs.iter().any(|r| layout.target_is_dynamic(scope_id, r)) {
                    continue;
                }
                if let Some(compiled) =
                    j2v_types::css_math::compile_runtime_css_expr(raw, Some(prop))
                {
                    let deps: Vec<String> = refs
                        .into_iter()
                        .map(|r| parse_target_selector(&r).node_id)
                        .filter(|id| !id.is_empty() && id != &key)
                        .collect();
                    out.push(StaticExpr {
                        scope,
                        path: prefix.clone(),
                        node_key: key.clone(),
                        parent_key: parent_key.map(|s| s.to_string()),
                        prop: prop.clone(),
                        compiled,
                        em_base,
                        is_rtl,
                        deps,
                        layout_affecting: is_layout_affecting_style_prop(prop),
                        last: None,
                    });
                }
            }
        }
        collect_static_exprs(
            &node.children,
            scope,
            scope_id,
            Some(key.as_str()),
            prefix,
            layout,
            out,
        );
        prefix.pop();
    }
}

fn animation_is_dynamic_with_layout(
    anim: &PropertyAnimation,
    scene_id: Option<&str>,
    layout: &RenderBakeLayout,
) -> bool {
    for kf in anim.properties.values() {
        for val in [kf.from.as_ref(), Some(&kf.to)].into_iter().flatten() {
            let Some(s) = val.as_str() else { continue };
            if contains_time_var(s) {
                return true;
            }
            if contains_el_fn(s)
                && extract_el_refs(s)
                    .iter()
                    .any(|r| layout.target_is_dynamic(scene_id, r))
            {
                return true;
            }
        }
    }
    false
}

fn node_em_base(node: &ResolvedNode) -> f32 {
    node.node
        .style
        .as_ref()
        .and_then(|s| s.font_size.clone())
        .map(|lp| match lp {
            j2v_types::values::LengthPercentage::Points(p) => p,
            _ => DEFAULT_ROOT_FONT_SIZE,
        })
        .unwrap_or(DEFAULT_ROOT_FONT_SIZE)
}

fn resolve_static_animations_in(
    nodes: &mut [ResolvedNode],
    scope_idx: Option<usize>,
    scope_id: Option<&str>,
    parent_key: Option<&str>,
    prefix: &mut Vec<usize>,
    layout: &RenderBakeLayout,
    style_ctx: &StyleContext,
) -> bool {
    let mut changed = false;
    for (idx, node) in nodes.iter_mut().enumerate() {
        prefix.push(idx);
        let key = get_node_key(node);
        let em_base = node_em_base(node);
        if !node.node.animations.is_empty() {
            let lookup: Option<Rc<dyn BoundsLookup>> = node
                .node
                .animations
                .iter()
                .any(|a| {
                    !animation_is_dynamic_with_layout(a, scope_id, layout)
                        && a.properties.values().any(|kf| {
                            [kf.from.as_ref(), Some(&kf.to)]
                                .into_iter()
                                .flatten()
                                .filter_map(|v| v.as_str())
                                .any(|s| contains_el_fn(s) || contains_time_var(s))
                        })
                })
                .then(|| layout.lookup_static(scope_id, &key, parent_key));
            let mut node_changed = false;
            for anim in node.node.animations.iter_mut() {
                if animation_is_dynamic_with_layout(anim, scope_id, layout) {
                    continue;
                }
                if let Some(lookup) = lookup.as_deref() {
                    node_changed |= j2v_animation::interpolate::resolve_property_animation_exprs(
                        anim,
                        None,
                        Some(lookup),
                        style_ctx,
                        em_base,
                    );
                }
            }
            if node_changed {
                layout.sync_node_style(scope_idx, prefix, node);
                changed = true;
            }
        }
        changed |= resolve_static_animations_in(
            &mut node.children,
            scope_idx,
            scope_id,
            Some(key.as_str()),
            prefix,
            layout,
            style_ctx,
        );
        prefix.pop();
    }
    changed
}

fn keyframe_is_static_el(
    rule: &j2v_types::animation::KeyframesRule,
    scope_id: Option<&str>,
    layout: &RenderBakeLayout,
) -> bool {
    let mut has_el = false;
    for stop in &rule.stops {
        for raw in stop.style.raw_css_decls.values() {
            if contains_time_var(raw) {
                return false;
            }
            if contains_el_fn(raw) {
                if extract_el_refs(raw)
                    .iter()
                    .any(|r| layout.target_is_dynamic(scope_id, r))
                {
                    return false;
                }
                has_el = true;
            }
        }
    }
    has_el
}

fn replace_anim_name_in_shorthand(shorthand: &str, old_name: &str, new_name: &str) -> String {
    split_top_level_args(shorthand)
        .into_iter()
        .map(|part| {
            let mut tokens: Vec<String> = part.split_whitespace().map(str::to_string).collect();
            for tok in tokens.iter_mut().rev() {
                if tok == old_name {
                    *tok = new_name.to_string();
                    break;
                }
            }
            tokens.join(" ")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn specialize_static_keyframes_in(
    nodes: &mut [ResolvedNode],
    scope_idx: Option<usize>,
    scope_id: Option<&str>,
    parent_key: Option<&str>,
    prefix: &mut Vec<usize>,
    layout: &RenderBakeLayout,
    style_ctx: &StyleContext,
    fps: u32,
    keyframes: &mut BTreeMap<String, j2v_types::animation::KeyframesRule>,
) -> bool {
    let mut changed = false;
    for (idx, node) in nodes.iter_mut().enumerate() {
        prefix.push(idx);
        let key = get_node_key(node);
        let em_base = node_em_base(node);
        let specs = node
            .node
            .style
            .as_ref()
            .map(|s| j2v_animation::parse_animation_specs(s, fps as f32))
            .unwrap_or_default();
        let mut renames: Vec<(String, String)> = Vec::new();
        let mut seen = HashSet::new();
        for sp in &specs {
            if !seen.insert(sp.name.clone()) {
                continue;
            }
            let Some(orig_rule) = keyframes.get(&sp.name).cloned() else {
                continue;
            };
            if !keyframe_is_static_el(&orig_rule, scope_id, layout) {
                continue;
            }
            let lookup = layout.lookup_static(scope_id, &key, parent_key);
            let mut resolved_rule = orig_rule;
            for stop in &mut resolved_rule.stops {
                let raw_decls: Vec<(String, String)> = stop
                    .style
                    .raw_css_decls
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                for (prop, raw) in raw_decls {
                    if !contains_el_fn(&raw) {
                        continue;
                    }
                    let target_norm = norm_key(&prop);
                    stop.style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != target_norm);
                    if let Some(resolved) = j2v_types::css_math::resolve_runtime_css_expr_with_prop(
                        &raw,
                        None,
                        Some(&*lookup),
                        style_ctx,
                        em_base,
                        Some(&prop),
                    ) {
                        apply_declaration(&mut stop.style, &prop, &resolved);
                    }
                }
            }
            let scope_tag = scope_id.unwrap_or(OVERLAYS_LAYOUT_KEY);
            let spec_name = format!("__j2v_kf_{}_{}_{}", scope_tag, sp.name, key);
            resolved_rule.name = spec_name.clone();
            keyframes.insert(spec_name.clone(), resolved_rule);
            renames.push((sp.name.clone(), spec_name));
        }
        if !renames.is_empty() {
            if let Some(style) = node.node.style.as_mut() {
                for (old, new) in &renames {
                    if let Some(ref mut sh) = style.animation {
                        *sh = replace_anim_name_in_shorthand(sh, old, new);
                    }
                    if let Some(ref mut names) = style.animation_name {
                        *names = names
                            .split(',')
                            .map(|n| {
                                let t = n.trim();
                                if t == old {
                                    new.as_str()
                                } else {
                                    t
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                    }
                }
            }
            layout.sync_node_style(scope_idx, prefix, node);
            changed = true;
        }
        changed |= specialize_static_keyframes_in(
            &mut node.children,
            scope_idx,
            scope_id,
            Some(key.as_str()),
            prefix,
            layout,
            style_ctx,
            fps,
            keyframes,
        );
        prefix.pop();
    }
    changed
}

fn bake_with_layout_inner(
    project: &mut ResolvedProject,
    audio: &j2v_audio::AudioCache,
    fonts: &FontRegistry,
    svgs: &SvgCache,
    max_frame_inclusive: u64,
) -> Result<j2v_template::BakeStats, j2v_template::TemplateError> {
    if !project_needs_layout_for_bake(project) {
        return j2v_template::bake_resolved_project_up_to(project, audio, max_frame_inclusive, None);
    }
    assign_missing_node_ids(project);
    check_layout_el_cycles(project)?;

    let layouts = compute_all_layouts(project, fonts);
    let layout = RenderBakeLayout::new(project, &layouts, fonts, svgs);

    let mut pending: Vec<StaticExpr> = Vec::new();
    let mut prefix = Vec::new();
    for (si, scene) in project.scenes.iter().enumerate() {
        collect_static_exprs(
            &scene.nodes,
            Some(si),
            Some(scene.id.as_str()),
            None,
            &mut prefix,
            &layout,
            &mut pending,
        );
    }
    collect_static_exprs(
        &project.overlays,
        None,
        None,
        None,
        &mut prefix,
        &layout,
        &mut pending,
    );

    let style_ctx = StyleContext::new(
        project.width as f32,
        project.height as f32,
        DEFAULT_ROOT_FONT_SIZE,
    );

    if !pending.is_empty() {
        let mut pending = topo_sort_static_exprs(pending);
        let max_passes = (pending.len() + 1).clamp(3, 16);
        for _pass in 0..max_passes {
            let mut layout_changed = false;
            for expr in pending.iter_mut() {
                let scene_id = expr
                    .scope
                    .and_then(|si| project.scenes.get(si).map(|s| s.id.as_str()));
                let lookup = layout.lookup_static(
                    scene_id,
                    &expr.node_key,
                    expr.parent_key.as_deref(),
                );
                let resolved = expr.compiled.evaluate(
                    None,
                    Some(&*lookup),
                    &style_ctx,
                    expr.em_base,
                );
                if let Some(res) = &resolved {
                    if expr.layout_affecting && expr.last.as_deref() != Some(res.as_str()) {
                        layout_changed = true;
                    }
                    expr.last = Some(res.clone());
                }
                let node_opt = match expr.scope {
                    Some(si) => project
                        .scenes
                        .get_mut(si)
                        .and_then(|s| node_at_path_mut(&mut s.nodes, &expr.path)),
                    None => node_at_path_mut(&mut project.overlays, &expr.path),
                };
                if let Some(node) = node_opt {
                    if let Some(style) = node.node.style.as_mut() {
                        let target_norm = norm_key(&expr.prop);
                        style
                            .raw_css_decls
                            .retain(|k, _| norm_key(k) != target_norm);
                        if let Some(val) = resolved.as_deref() {
                            apply_static_declaration(style, &expr.prop, val, expr.is_rtl);
                        }
                    }
                    layout.sync_node_style(expr.scope, &expr.path, node);
                }
            }
            if layout_changed {
                let updated = compute_all_layouts(project, fonts);
                layout.sync_layouts(&updated);
            } else {
                break;
            }
        }
    }

    let fps = project.fps.max(1);
    for si in 0..project.scenes.len() {
        let scene_id = project.scenes[si].id.clone();
        resolve_static_animations_in(
            &mut project.scenes[si].nodes,
            Some(si),
            Some(scene_id.as_str()),
            None,
            &mut prefix,
            &layout,
            &style_ctx,
        );
    }
    resolve_static_animations_in(
        &mut project.overlays,
        None,
        None,
        None,
        &mut prefix,
        &layout,
        &style_ctx,
    );

    let mut kf_changed = false;
    for si in 0..project.scenes.len() {
        let scene_id = project.scenes[si].id.clone();
        kf_changed |= specialize_static_keyframes_in(
            &mut project.scenes[si].nodes,
            Some(si),
            Some(scene_id.as_str()),
            None,
            &mut prefix,
            &layout,
            &style_ctx,
            fps,
            &mut project.keyframes,
        );
    }
    kf_changed |= specialize_static_keyframes_in(
        &mut project.overlays,
        None,
        None,
        None,
        &mut prefix,
        &layout,
        &style_ctx,
        fps,
        &mut project.keyframes,
    );
    if kf_changed {
        layout.sync_keyframes(&project.keyframes);
    }

    j2v_template::bake_resolved_project_up_to(project, audio, max_frame_inclusive, Some(&layout))
}

/// Layout-aware frame pre-baking entry point.
pub fn bake_resolved_project_with_layout(
    project: &mut ResolvedProject,
    audio: &j2v_audio::AudioCache,
    fonts: &FontRegistry,
    svgs: &SvgCache,
) -> Result<j2v_template::BakeStats, j2v_template::TemplateError> {
    bake_with_layout_inner(project, audio, fonts, svgs, u64::MAX)
}

/// Layout-aware frame pre-baking up to `max_frame_inclusive` (image exports).
pub fn bake_resolved_project_with_layout_up_to(
    project: &mut ResolvedProject,
    audio: &j2v_audio::AudioCache,
    fonts: &FontRegistry,
    svgs: &SvgCache,
    max_frame_inclusive: u64,
) -> Result<j2v_template::BakeStats, j2v_template::TemplateError> {
    bake_with_layout_inner(project, audio, fonts, svgs, max_frame_inclusive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::values::LengthPercentageAuto;
    use serde_json::json;

    fn parse_resolved(raw: serde_json::Value) -> ResolvedProject {
        let project = j2v_types::parse_project_json(&raw.to_string()).expect("parse project");
        j2v_timeline::resolve_project(&project).expect("resolve project")
    }

    fn bake(project: &mut ResolvedProject) -> j2v_template::BakeStats {
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let audio = j2v_audio::AudioCache::new();
        bake_resolved_project_with_layout(project, &audio, &fonts, &svgs).expect("bake")
    }

    #[test]
    fn static_el_resolves_into_styles_and_animations_with_pass2_layout() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "static-el", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s",
                "duration": "2s",
                "nodes": [
                    { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "100px", "top": "50px", "width": "200px", "height": "100px" } },
                    { "tag": "div", "id": "badge", "style": { "position": "absolute", "left": "calc(el('card', 'right') + 20px)", "top": "el('card', 'bottom')", "width": "50px", "height": "20px" } },
                    {
                        "tag": "div", "id": "moved",
                        "style": { "position": "absolute", "left": "10px", "top": "300px", "width": "100px", "height": "100px" },
                        "animations": [{
                            "trigger": "0s", "duration": "1s",
                            "properties": { "transform": { "from": "translateX(0px)", "to": "translateX(calc(el('card', 'cx') - 100px))" } }
                        }]
                    },
                    { "tag": "div", "id": "follower", "style": { "position": "absolute", "left": "el-visual('moved', 'right')", "top": "300px", "width": "10px", "height": "10px" } }
                ]
            }]
        }));
        assert!(project_needs_layout_for_bake(&resolved));
        let stats = bake(&mut resolved);
        assert!(stats.nodes_baked >= 1);
        let badge = &resolved.scenes[0].nodes[1];
        let style = badge.node.style.as_ref().unwrap();
        assert_eq!(style.left, Some(LengthPercentageAuto::Points(320.0)));
        assert_eq!(style.top, Some(LengthPercentageAuto::Points(150.0)));
        assert!(!style.raw_css_decls.contains_key("left"));
        assert!(!style.raw_css_decls.contains_key("top"));

        let moved = &resolved.scenes[0].nodes[2];
        assert_eq!(
            moved.node.animations[0].properties["transform"].to,
            json!("translateX(100px)")
        );

        let fonts = FontRegistry::new();
        let refs: Vec<&ResolvedNode> = resolved.scenes[0].nodes.iter().collect();
        let layout = compute_scene_layout(&refs, 800.0, 600.0, &fonts);
        let bb = layout.abs_node_bounds.get("badge").expect("badge laid out");
        assert!((bb.x0 - 320.0).abs() < 0.5, "badge x0={}", bb.x0);
        assert!((bb.y0 - 150.0).abs() < 0.5, "badge y0={}", bb.y0);

        let follower = &resolved.scenes[0].nodes[3];
        let baked = follower.node.baked_frames.as_ref().expect("dynamic el baked");
        assert!(baked.affects_layout);
        assert_eq!(baked.frames[0].style_patches["left"], json!("110px"));
        let mid = baked.frames[15].style_patches["left"].as_str().unwrap().to_string();
        let mid_val: f64 = mid.trim_end_matches("px").parse().unwrap();
        assert!((mid_val - 160.0).abs() < 2.0, "mid left={mid}");
    }

    #[test]
    fn dynamic_property_animation_from_to_is_baked_per_frame() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "anim-el", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s",
                "duration": "2s",
                "nodes": [{
                    "tag": "div", "id": "pulse",
                    "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "10px", "height": "10px" },
                    "animations": [{
                        "trigger": "0s", "duration": "2s", "easing": "linear",
                        "properties": { "opacity": { "from": "0", "to": "var(--j2v-progress)" } }
                    }]
                }]
            }]
        }));
        bake(&mut resolved);
        let node = &resolved.scenes[0].nodes[0].node;
        assert!(node.animations.is_empty(), "dynamic animation moved into frame patches");
        let baked = node.baked_frames.as_ref().expect("baked frames");
        let op0: f64 = baked.frames[0].style_patches["opacity"].as_f64().unwrap_or_else(|| {
            baked.frames[0].style_patches["opacity"].as_str().unwrap().parse().unwrap()
        });
        let op30: f64 = baked.frames[30].style_patches["opacity"].as_f64().unwrap_or_else(|| {
            baked.frames[30].style_patches["opacity"].as_str().unwrap().parse().unwrap()
        });
        let op59: f64 = baked.frames[59].style_patches["opacity"].as_f64().unwrap_or_else(|| {
            baked.frames[59].style_patches["opacity"].as_str().unwrap().parse().unwrap()
        });
        assert!(op0.abs() < 1e-3, "op0={op0}");
        assert!((op30 - 0.25).abs() < 1e-2, "op30={op30}");
        assert!((op59 - (59.0 / 60.0) * (59.0 / 60.0)).abs() < 2e-2, "op59={op59}");
    }

    #[test]
    fn rhai_bounds_visual_subtarget_parent_and_overlay_fallback() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "bounds", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s",
                "duration": "2s",
                "nodes": [
                    { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "100px", "top": "100px", "width": "200px", "height": "100px" } },
                    { "tag": "div", "id": "moved", "style": { "position": "absolute", "left": "50px", "top": "50px", "width": "100px", "height": "100px", "transform": "translateX(50px) scale(2)" } },
                    { "tag": "code", "id": "code", "content": "l1\nl2\nl3\nl4", "style": { "position": "absolute", "left": "10px", "top": "400px", "width": "300px", "height": "200px" } },
                    {
                        "tag": "div", "id": "box",
                        "style": { "position": "absolute", "left": "10px", "top": "20px", "width": "400px", "height": "300px" },
                        "children": [{
                            "tag": "div", "id": "probe",
                            "style": { "position": "absolute", "left": "30px", "top": "40px", "width": "50px", "height": "60px" },
                            "onFrame": r##"
                                let b = bounds("card");
                                let v = visual_bounds("moved");
                                let s = self_bounds();
                                let p = parent_bounds();
                                let l1 = bounds("#code:line(1)");
                                let l3 = bounds("#code:line(3)");
                                let fb = bounds_or("missing", #{ left: -9.0 });
                                #{
                                    attrs: #{
                                        card_right: b.right,
                                        card_left: b.left,
                                        moved_v_width: v.width,
                                        moved_v_height: v.height,
                                        self_x: s.x,
                                        parent_y: p.y,
                                        line_dy: l3.y - l1.y,
                                        missing: bounds("missing") == (),
                                        fb_left: fb.left
                                    }
                                }
                            "##
                        }]
                    }
                ]
            }],
            "overlays": [{
                "tag": "div", "id": "ov", "start": "0s", "duration": "2s",
                "onFrame": r#"#{ attrs: #{ card_right_overlay: bounds("card").right } }"#
            }]
        }));
        bake(&mut resolved);
        let probe = &resolved.scenes[0].nodes[3].children[0].node;
        let baked = probe.baked_frames.as_ref().expect("probe baked");
        let p = &baked.frames[0].attr_patches;
        assert!((p["card_right"].as_f64().unwrap() - 300.0).abs() < 0.5, "{:?}", p);
        assert!((p["card_left"].as_f64().unwrap() - 100.0).abs() < 0.5, "{:?}", p);
        assert!((p["moved_v_width"].as_f64().unwrap() - 200.0).abs() < 1.0, "{:?}", p);
        assert!((p["moved_v_height"].as_f64().unwrap() - 200.0).abs() < 1.0, "{:?}", p);
        assert!((p["self_x"].as_f64().unwrap() - 40.0).abs() < 0.5, "{:?}", p);
        assert!((p["parent_y"].as_f64().unwrap() - 20.0).abs() < 0.5, "{:?}", p);
        assert!(p["line_dy"].as_f64().unwrap() > 10.0, "{:?}", p);
        assert_eq!(p["missing"], json!(true));
        assert_eq!(p["fb_left"], json!(-9.0));
        let ov = resolved.overlays[0].node.baked_frames.as_ref().expect("overlay baked");
        assert_eq!(ov.frames[0].attr_patches["card_right_overlay"], json!(300.0));
    }

    #[test]
    fn idless_nodes_get_deterministic_ids_for_self_and_parent_bounds() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "idless", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s",
                "duration": "1s",
                "nodes": [
                    {
                        "tag": "div", "id": "anim-sibling",
                        "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "10px", "height": "10px" },
                        "animations": [{
                            "trigger": "0s", "duration": "1s",
                            "properties": { "width": { "from": "10px", "to": "60px" } }
                        }]
                    },
                    {
                        "tag": "div",
                        "style": { "position": "absolute", "left": "20px", "top": "30px", "width": "200px", "height": "120px" },
                        "children": [{
                            "tag": "div",
                            "style": { "position": "absolute", "left": "15px", "top": "25px", "width": "40px", "height": "50px" },
                            "onFrame": r#"
                                let s = self_bounds();
                                let p = parent_bounds();
                                #{ attrs: #{ sx: s.x, sy: s.y, px: p.x, py: p.y } }
                            "#
                        }]
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        let parent = &resolved.scenes[0].nodes[1];
        let child = &parent.children[0];
        assert!(parent.id.as_deref().is_some_and(|id| id.starts_with("__j2v_n")));
        assert!(child.id.as_deref().is_some_and(|id| id.starts_with("__j2v_n")));
        assert!(parent.node.id.is_none(), "Node.id stays untouched");
        let p = &child.node.baked_frames.as_ref().expect("child baked").frames[0].attr_patches;
        assert!((p["sx"].as_f64().unwrap() - 35.0).abs() < 0.5, "{p:?}");
        assert!((p["sy"].as_f64().unwrap() - 55.0).abs() < 0.5, "{p:?}");
        assert!((p["px"].as_f64().unwrap() - 20.0).abs() < 0.5, "{p:?}");
        assert!((p["py"].as_f64().unwrap() - 30.0).abs() < 0.5, "{p:?}");
    }

    #[test]
    fn on_frame_transform_propagates_to_later_el_visual_consumer() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "live-bake", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s",
                "duration": "1s",
                "nodes": [
                    {
                        "tag": "div", "id": "mover",
                        "style": { "position": "absolute", "left": "10px", "top": "10px", "width": "100px", "height": "40px" },
                        "onFrame": r#"#{ style: #{ transform: `translateX(${round(frame * 2, 0)}px)` } }"#
                    },
                    {
                        "tag": "div", "id": "follower",
                        "style": { "position": "absolute", "left": "el-visual('mover', 'right')", "top": "10px", "width": "20px", "height": "20px" }
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        let baked = resolved.scenes[0].nodes[1]
            .node
            .baked_frames
            .as_ref()
            .expect("follower must bake dynamically when targeting onFrame node");
        assert_eq!(baked.frames[0].style_patches["left"], json!("110px"));
        assert_eq!(baked.frames[10].style_patches["left"], json!("130px"));
    }

    #[test]
    fn cycle_detection_reports_cycle_path_and_is_per_scene() {
        let cycle_resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "cycle", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [
                    { "tag": "div", "id": "card-a", "style": { "width": "el('card-b', 'width')", "height": "10px" } },
                    { "tag": "div", "id": "card-b", "style": { "width": "el('card-a', 'width')", "height": "10px" } }
                ]
            }]
        }));
        let err = check_layout_el_cycles(&cycle_resolved).unwrap_err().to_string();
        assert!(err.contains("card-a -> card-b -> card-a"), "err={err}");

        let cross_scene = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "cross-scene", "width": 800, "height": 600, "fps": 30 },
            "scenes": [
                {
                    "id": "s1", "duration": "1s",
                    "nodes": [
                        { "tag": "div", "id": "card-a", "style": { "width": "el('card-b', 'width')", "height": "10px" } },
                        { "tag": "div", "id": "card-b", "style": { "width": "120px", "height": "10px" } }
                    ]
                },
                {
                    "id": "s2", "duration": "1s",
                    "nodes": [
                        { "tag": "div", "id": "card-a", "style": { "width": "140px", "height": "10px" } },
                        { "tag": "div", "id": "card-b", "style": { "width": "el('card-a', 'width')", "height": "10px" } }
                    ]
                }
            ]
        }));
        assert!(check_layout_el_cycles(&cross_scene).is_ok(), "unrelated scenes must not collide");
    }

    #[test]
    fn fast_path_skips_layout_for_plain_projects() {
        let plain = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "plain", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [{ "tag": "div", "id": "a", "style": { "width": "100px", "height": "50px" } }]
            }]
        }));
        assert!(!project_needs_layout_for_bake(&plain));
        let clock = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "clock", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [{ "tag": "div", "id": "a", "style": { "opacity": "var(--j2v-progress)" } }]
            }]
        }));
        assert!(project_needs_layout_for_bake(&clock));
        let mut plain = plain;
        let stats = bake(&mut plain);
        assert_eq!(stats.nodes_baked, 0, "plain projects skip layout + baking");
    }

    #[test]
    fn dynamic_keyframes_resolve_el_and_clock_per_node_without_mutating_project_rules() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "kf", "width": 800, "height": 600, "fps": 30 },
            "keyframes": {
                "slide": {
                    "name": "slide",
                    "stops": [
                        { "offset": 0.0, "style": { "transform": "translateX(0px)", "opacity": "0" } },
                        { "offset": 1.0, "style": { "transform": "translateX(el('card', 'cx'))", "opacity": "var(--j2v-progress)" } }
                    ]
                }
            },
            "scenes": [{
                "id": "s", "duration": "2s",
                "nodes": [
                    { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "100px", "top": "0px", "width": "200px", "height": "100px" } },
                    {
                        "tag": "div", "id": "kf",
                        "style": {
                            "position": "absolute", "left": "10px", "top": "200px", "width": "100px", "height": "100px",
                            "animationName": "slide", "animationDuration": "2s", "animationTimingFunction": "linear", "animationFillMode": "both"
                        }
                    }
                ]
            }]
        }));
        let original_rule = resolved.keyframes["slide"].clone();
        bake(&mut resolved);
        assert_eq!(resolved.keyframes["slide"], original_rule);
        let node = &resolved.scenes[0].nodes[1].node;
        let style = node.style.as_ref().unwrap();
        assert!(style.animation_name.is_none(), "dynamic keyframes moved to baked frames");
        let baked = node.baked_frames.as_ref().expect("baked keyframes");
        assert_eq!(baked.frames[30].style_patches["transform"], json!("translateX(100px)"));
        let op = baked.frames[30].style_patches["opacity"].as_f64().unwrap_or_else(|| {
            baked.frames[30].style_patches["opacity"].as_str().unwrap().parse().unwrap()
        });
        assert!((op - 0.25).abs() < 1e-2, "op={op}");
    }

    #[test]
    fn static_el_keyframes_specialize_without_per_frame_baking_or_mutating_rule() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "kf-static", "width": 800, "height": 600, "fps": 30 },
            "keyframes": {
                "slideStatic": {
                    "name": "slideStatic",
                    "stops": [
                        { "offset": 0.0, "style": { "transform": "translateX(0px)" } },
                        { "offset": 1.0, "style": { "transform": "translateX(el('card', 'cx'))" } }
                    ]
                }
            },
            "scenes": [{
                "id": "s", "duration": "2s",
                "nodes": [
                    { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "100px", "top": "0px", "width": "200px", "height": "100px" } },
                    {
                        "tag": "div", "id": "kf",
                        "style": {
                            "position": "absolute", "left": "10px", "top": "200px", "width": "100px", "height": "100px",
                            "animationName": "slideStatic", "animationDuration": "2s", "animationTimingFunction": "linear"
                        }
                    }
                ]
            }]
        }));
        let original_rule = resolved.keyframes["slideStatic"].clone();
        bake(&mut resolved);
        assert_eq!(resolved.keyframes["slideStatic"], original_rule);
        let node = &resolved.scenes[0].nodes[1].node;
        assert!(node.baked_frames.is_none(), "static el keyframes should not bake per frame");
        let spec_name = node
            .style
            .as_ref()
            .and_then(|s| s.animation_name.as_deref())
            .expect("specialized animationName");
        assert!(spec_name.starts_with("__j2v_kf_s_slideStatic_"), "spec_name={spec_name}");
        let spec_rule = resolved.keyframes.get(spec_name).expect("specialized rule exists");
        assert_eq!(spec_rule.stops[1].style.transform.as_deref(), Some("translateX(200px)"));
    }

    #[test]
    fn static_keyframes_isolated_across_scenes_and_cubic_bezier_preserved() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "kf-scenes", "width": 800, "height": 600, "fps": 30 },
            "keyframes": {
                "slideStatic": {
                    "name": "slideStatic",
                    "stops": [
                        { "offset": 0.0, "style": { "transform": "translateX(0px)" } },
                        { "offset": 1.0, "style": { "transform": "translateX(el('card', 'right'))" } }
                    ]
                }
            },
            "scenes": [
                {
                    "id": "s1", "duration": "1s",
                    "nodes": [
                        { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "100px", "height": "40px" } },
                        {
                            "tag": "div", "id": "title",
                            "style": {
                                "position": "absolute", "left": "0px", "top": "60px", "width": "80px", "height": "30px",
                                "animation": "2s cubic-bezier(0.4, 0, 0.2, 1) slideStatic"
                            }
                        }
                    ]
                },
                {
                    "id": "s2", "duration": "1s",
                    "nodes": [
                        { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "250px", "height": "40px" } },
                        {
                            "tag": "div", "id": "title",
                            "style": {
                                "position": "absolute", "left": "0px", "top": "60px", "width": "80px", "height": "30px",
                                "animation": "2s cubic-bezier(0.4, 0, 0.2, 1) slideStatic"
                            }
                        }
                    ]
                }
            ]
        }));
        bake(&mut resolved);
        let sh1 = resolved.scenes[0].nodes[1].node.style.as_ref().unwrap().animation.as_deref().unwrap();
        let sh2 = resolved.scenes[1].nodes[1].node.style.as_ref().unwrap().animation.as_deref().unwrap();
        assert!(sh1.contains("cubic-bezier(0.4, 0, 0.2, 1)"), "sh1={sh1}");
        assert!(sh2.contains("cubic-bezier(0.4, 0, 0.2, 1)"), "sh2={sh2}");
        assert!(sh1.contains("__j2v_kf_s1_slideStatic_title"), "sh1={sh1}");
        assert!(sh2.contains("__j2v_kf_s2_slideStatic_title"), "sh2={sh2}");
        assert_eq!(
            resolved.keyframes["__j2v_kf_s1_slideStatic_title"].stops[1].style.transform.as_deref(),
            Some("translateX(100px)")
        );
        assert_eq!(
            resolved.keyframes["__j2v_kf_s2_slideStatic_title"].stops[1].style.transform.as_deref(),
            Some("translateX(250px)")
        );
    }

    #[test]
    fn baked_dynamic_anim_is_not_double_applied_in_el_visual() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "no-double", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "2s",
                "nodes": [
                    {
                        "tag": "div", "id": "mover",
                        "style": { "position": "absolute", "left": "10px", "top": "10px", "width": "100px", "height": "40px" },
                        "animations": [{
                            "trigger": "0s", "duration": "2s", "easing": "linear",
                            "properties": {
                                "transform": {
                                    "from": "translateX(0px)",
                                    "to": "translateX(calc(var(--j2v-progress) * 100px))"
                                }
                            }
                        }]
                    },
                    {
                        "tag": "div", "id": "follower",
                        "style": { "position": "absolute", "left": "el-visual('mover', 'right')", "top": "10px", "width": "20px", "height": "20px" }
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        // At frame 30 (t = 1s, progress = 0.5): `to` resolves to translateX(50px),
        // linear lerp at 0.5 produces translateX(25px), so visual right is 10 + 100 + 25 = 135px
        // (double-application would yield 160px).
        let follower = resolved.scenes[0].nodes[1]
            .node
            .baked_frames
            .as_ref()
            .expect("follower baked");
        let v30: f64 = follower.frames[30].style_patches["left"]
            .as_str()
            .unwrap()
            .trim_end_matches("px")
            .parse()
            .unwrap();
        assert!((v30 - 135.0).abs() < 1.5, "v30={v30}");
        // Baked runtime decls are removed from raw_css_decls so renderers don't keep them around.
        assert!(
            !resolved.scenes[0].nodes[1]
                .node
                .style
                .as_ref()
                .unwrap()
                .raw_css_decls
                .contains_key("left")
        );
    }

    #[test]
    fn reverse_order_and_transitive_dynamic_el_bake_in_dependency_order() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "topo-dyn", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [
                    {
                        "tag": "div", "id": "tail",
                        "style": { "position": "absolute", "left": "el('mid', 'right')", "top": "10px", "width": "20px", "height": "20px" }
                    },
                    {
                        "tag": "div", "id": "mid",
                        "style": { "position": "absolute", "left": "el-visual('mover', 'right')", "top": "10px", "width": "30px", "height": "20px" }
                    },
                    {
                        "tag": "div", "id": "mover",
                        "style": { "position": "absolute", "left": "10px", "top": "10px", "width": "100px", "height": "40px" },
                        "onFrame": r#"#{ style: #{ transform: `translateX(${round(frame * 2, 0)}px)` } }"#
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        let mid_baked = resolved.scenes[0].nodes[1]
            .node
            .baked_frames
            .as_ref()
            .expect("mid baked dynamically");
        let tail_baked = resolved.scenes[0].nodes[0]
            .node
            .baked_frames
            .as_ref()
            .expect("tail baked transitively");
        assert_eq!(mid_baked.frames[10].style_patches["left"], json!("130px"));
        assert_eq!(tail_baked.frames[10].style_patches["left"], json!("160px"));
    }

    #[test]
    fn el_visual_includes_ancestor_transforms() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "ancestor-tf", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [
                    {
                        "tag": "div", "id": "parent",
                        "style": {
                            "position": "absolute", "left": "100px", "top": "50px",
                            "width": "200px", "height": "100px",
                            "transform": "translateX(40px)"
                        },
                        "children": [{
                            "tag": "div", "id": "child",
                            "style": {
                                "position": "absolute", "left": "10px", "top": "20px",
                                "width": "50px", "height": "30px",
                                "transform": "translateY(15px)"
                            }
                        }]
                    },
                    {
                        "tag": "div", "id": "probe",
                        "style": {
                            "position": "absolute",
                            "left": "el-visual('child', 'left')",
                            "top": "el-visual('child', 'top')",
                            "width": "10px", "height": "10px"
                        }
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        let probe = resolved.scenes[0].nodes[1].node.style.as_ref().unwrap();
        // parent(100 + 40) + child(10) = 150px; parent(50) + child(20 + 15) = 85px
        assert_eq!(probe.left, Some(LengthPercentageAuto::Points(150.0)));
        assert_eq!(probe.top, Some(LengthPercentageAuto::Points(85.0)));
    }

    #[test]
    fn static_el_respects_em_base_3hop_chain_and_logical_props() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "static-edge", "width": 800, "height": 600, "fps": 30 },
            "scenes": [{
                "id": "s", "duration": "1s",
                "nodes": [
                    { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "10px", "top": "10px", "width": "100px", "height": "40px" } },
                    { "tag": "div", "id": "hop1", "style": { "position": "absolute", "left": "el('card', 'right')", "top": "10px", "width": "50px", "height": "40px" } },
                    { "tag": "div", "id": "hop2", "style": { "position": "absolute", "left": "el('hop1', 'right')", "top": "10px", "width": "50px", "height": "40px" } },
                    { "tag": "div", "id": "hop3", "style": { "position": "absolute", "left": "el('hop2', 'right')", "top": "10px", "width": "50px", "height": "40px" } },
                    {
                        "tag": "div", "id": "anim-consumer",
                        "style": { "position": "absolute", "left": "0px", "top": "100px", "width": "20px", "height": "20px" },
                        "animations": [{
                            "trigger": "0s", "duration": "1s",
                            "properties": { "transform": { "from": "translateX(0px)", "to": "translateX(el('hop3', 'right'))" } }
                        }]
                    },
                    {
                        "tag": "div", "id": "em-node",
                        "style": {
                            "position": "absolute", "fontSize": "30px",
                            "left": "calc(el('card', 'right') + 2em)",
                            "top": "200px", "width": "20px", "height": "20px"
                        }
                    },
                    {
                        "tag": "div", "id": "rtl-logical",
                        "style": {
                            "direction": "rtl",
                            "margin-inline-start": "el('card', 'width')",
                            "width": "20px", "height": "20px"
                        }
                    }
                ]
            }]
        }));
        bake(&mut resolved);
        // hop1: 110..160, hop2: 160..210, hop3: 210..260 -> anim-consumer sees hop3.right = 260px
        assert_eq!(
            resolved.scenes[0].nodes[4].node.animations[0].properties["transform"].to,
            json!("translateX(260px)")
        );
        // em-node: 110px + 2 * 30px = 170px
        assert_eq!(
            resolved.scenes[0].nodes[5].node.style.as_ref().unwrap().left,
            Some(LengthPercentageAuto::Points(170.0))
        );
        // rtl-logical: margin-inline-start in RTL expands to margin-right = 100px
        let rtl_style = resolved.scenes[0].nodes[6].node.style.as_ref().unwrap();
        assert_eq!(rtl_style.margin_right, Some(LengthPercentageAuto::Points(100.0)));
        assert!(rtl_style.raw_css_decls.is_empty());
    }

    #[test]
    fn css_stylesheet_keyframes_with_runtime_exprs_bake() {
        let mut resolved = parse_resolved(json!({
            "version": "1.0",
            "meta": { "title": "kf-css", "width": 800, "height": 600, "fps": 30 },
            "styles": [
                "@keyframes csskf { from { opacity: 0; } to { opacity: var(--j2v-progress); } }"
            ],
            "scenes": [{
                "id": "s", "duration": "2s",
                "nodes": [{
                    "tag": "div", "id": "box",
                    "style": {
                        "position": "absolute", "left": "0px", "top": "0px", "width": "50px", "height": "50px",
                        "animationName": "csskf", "animationDuration": "2s", "animationTimingFunction": "linear", "animationFillMode": "both"
                    }
                }]
            }]
        }));
        bake(&mut resolved);
        let node = &resolved.scenes[0].nodes[0].node;
        let baked = node.baked_frames.as_ref().expect("css keyframes baked");
        let op = baked.frames[30].style_patches["opacity"].as_f64().unwrap_or_else(|| {
            baked.frames[30].style_patches["opacity"].as_str().unwrap().parse().unwrap()
        });
        assert!((op - 0.25).abs() < 1e-2, "op={op}");
    }

    #[test]
    fn shader_clock_uniforms_use_project_fps_and_global_clock() {
        let u = crate::shader_node::shader_clock_uniforms(0.5, 2.5, 60.0);
        assert!((u.i_time - 0.5).abs() < 1e-6);
        assert!((u.i_time_delta - 1.0 / 60.0).abs() < 1e-6);
        assert_eq!(u.i_frame, 30.0);
        assert_eq!(u.u_frame, 30.0);
        assert!((u.u_global_time - 2.5).abs() < 1e-6);
        assert_eq!(u.u_global_frame, 150.0);
        // No periodic frame stutters at 30fps or 60fps from IEEE-754 floor drift.
        for fps in [30.0_f32, 60.0_f32] {
            for f in 0..600 {
                let t = f as f64 / fps as f64;
                let cu = crate::shader_node::shader_clock_uniforms(t, t, fps);
                assert_eq!(cu.i_frame, f as f32, "fps={fps} f={f}");
                assert_eq!(cu.u_global_frame, f as f32, "fps={fps} f={f}");
            }
        }
    }
}
