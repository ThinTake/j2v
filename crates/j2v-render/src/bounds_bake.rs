//! Layout-backed two-pass baking for runtime CSS / Rhai clock + bounds refs.
//!
//! Runs before `j2v_template` frame pre-baking: computes one base layout pass
//! per scene/overlay, resolves static `el(...)` references, checks layout
//! dependency cycles, then hands a [`FrameBakeLayout`] provider to the frame
//! pre-baker so `bounds()` / dynamic `el(...)` / clock-var CSS can pre-bake
//! into O(1) node frame tables. Skia workers execute zero Rhai and zero CSS
//! expression parsing.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use j2v_timeline::query::{collect_active_nodes, ActiveNodeState};
use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::animation::PropertyAnimation;
use j2v_types::{
    apply_declaration, contains_el_fn, contains_time_var, extract_el_refs,
    is_layout_affecting_style_prop, BoundsLookup, ElementBounds, StyleContext,
};
use j2v_types::computed::DEFAULT_ROOT_FONT_SIZE;
use crate::fonts::FontRegistry;
use crate::layout_bridge::{
    compute_scene_layout, compute_scene_layout_at, get_node_key, node_has_layout_animations,
    ComputedSceneLayout, OVERLAYS_LAYOUT_KEY,
};
use crate::painter::eval_node_anim_with_keyframes;
use crate::svg::SvgCache;
use crate::target::{parse_target_selector, resolve_target_rect, SubTarget, TargetResolveContext};
use j2v_template::FrameBakeLayout;

fn norm_key_local(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace(['-', '_'], "")
}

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
                stop.style.raw_css_decls.values().any(|raw| {
                    contains_time_var(raw) || contains_el_fn(raw)
                })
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

/// Detects cycles in layout-affecting `el(...)` dependencies, returning a
/// descriptive `TemplateError::Bake` naming the cycle path.
pub fn check_layout_el_cycles(
    project: &ResolvedProject,
) -> Result<(), j2v_template::TemplateError> {
    let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for scene in &project.scenes {
        collect_layout_el_graph(&scene.nodes, &mut graph);
    }
    collect_layout_el_graph(&project.overlays, &mut graph);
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
        let id = node
            .id
            .clone()
            .or_else(|| node.node.id.clone());
        if let Some(id) = id {
            let mut refs: Vec<String> = Vec::new();
            if let Some(style) = &node.node.style {
                for (prop, raw) in &style.raw_css_decls {
                    if is_layout_affecting_style_prop(prop) && contains_el_fn(raw) {
                        refs.extend(extract_el_refs(raw));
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
                                refs.extend(extract_el_refs(s));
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

struct ScopeSnapshot {
    key: String,
    start_time: f64,
    duration: f64,
    nodes: Arc<Vec<ResolvedNode>>,
    static_layout: Arc<ComputedSceneLayout>,
}

fn find_node_by_id<'a>(nodes: &'a [ResolvedNode], id: &str) -> Option<&'a ResolvedNode> {
    for node in nodes {
        if node.id.as_deref() == Some(id) || node.node.id.as_deref() == Some(id) {
            return Some(node);
        }
        if !node.children.is_empty() {
            if let Some(found) = find_node_by_id(&node.children, id) {
                return Some(found);
            }
        }
    }
    None
}

fn collect_local_times(nodes: &[ResolvedNode], local_time: f64, out: &mut HashMap<String, f64>) {
    for node in nodes {
        if let Some(id) = node.id.clone().or_else(|| node.node.id.clone()) {
            out.insert(id, (local_time - node.resolved_start).max(0.0));
        }
        collect_local_times(&node.children, local_time, out);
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
            let norm = prop
                .strip_prefix("style.")
                .or_else(|| prop.strip_prefix("attrs."))
                .or_else(|| prop.strip_prefix("attr."))
                .unwrap_or(prop)
                .to_ascii_lowercase()
                .replace(['-', '_'], "");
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

struct BoundsCtx {
    primary_scope: Arc<ScopeSnapshot>,
    primary_layout: Arc<ComputedSceneLayout>,
    primary_local_time: f64,
    fallbacks: Vec<(Arc<ScopeSnapshot>, Arc<ComputedSceneLayout>, f64)>,
    node_key: String,
    parent_key: Option<String>,
    enforce_active: bool,
    fonts: Arc<FontRegistry>,
    svgs: Arc<SvgCache>,
    keyframes: Arc<BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: u32,
}

impl BoundsCtx {
    fn layout_for_scope(
        scope: &ScopeSnapshot,
        local_time: f64,
        width: f32,
        height: f32,
        fonts: &FontRegistry,
        fps: u32,
        cache: &RefCell<HashMap<(String, i64), Arc<ComputedSceneLayout>>>,
    ) -> Arc<ComputedSceneLayout> {
        let needs_dynamic = scope
            .nodes
            .iter()
            .any(node_has_layout_animations);
        if !needs_dynamic {
            return Arc::clone(&scope.static_layout);
        }
        let frame_idx = (local_time * fps.max(1) as f64).round() as i64;
        let key = (scope.key.clone(), frame_idx);
        if let Some(hit) = cache.borrow().get(&key) {
            return Arc::clone(hit);
        }
        let refs: Vec<&ResolvedNode> = scope.nodes.iter().collect();
        let computed = Arc::new(compute_scene_layout_at(
            &refs,
            width,
            height,
            fonts,
            local_time,
            fps,
        ));
        cache.borrow_mut().insert(key, Arc::clone(&computed));
        computed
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
        let node = find_node_by_id(&scope.nodes, sel_node_id)?;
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
            let node_abs = node_abs.or_else(|| layout.node_bounds.get(&node_key).copied())?;
            let scene_nodes: Vec<&ResolvedNode> = scope.nodes.iter().collect();
            let mut local_times = HashMap::new();
            collect_local_times(&scope.nodes, local_time, &mut local_times);
            let tctx = TargetResolveContext {
                scene_nodes: &scene_nodes,
                abs_bounds: &layout.abs_node_bounds,
                font_registry: &self.fonts,
                svg_cache: &self.svgs,
                paragraph_cache: None,
                local_times: Some(&local_times),
            };
            let r = resolve_target_rect(selector, &tctx)?;
            let _ = node_abs;
            r
        };
        let local_rect = if matches!(sub, SubTarget::Whole) {
            layout
                .node_bounds
                .get(&node_key)
                .copied()
                .unwrap_or(rect)
        } else {
            rect
        };
        if !matches!(sub, SubTarget::Whole) && visual {
            let node_abs = node_abs.unwrap_or(rect);
            let w = node_abs.width() as f32;
            let h = node_abs.height() as f32;
            if w <= 0.0 || h <= 0.0 {
                return None;
            }
            let mat = self.eval_visual_matrix(node, &scope.nodes, local_time, layout);
            let lx = (rect.x0 - node_abs.x0) as f32;
            let ly = (rect.y0 - node_abs.y0) as f32;
            let rw = rect.width() as f32;
            let rh = rect.height() as f32;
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
                let ax = node_abs.x0 as f32 + px;
                let ay = node_abs.y0 as f32 + py;
                min_x = min_x.min(ax);
                min_y = min_y.min(ay);
                max_x = max_x.max(ax);
                max_y = max_y.max(ay);
            }
            return Some(ElementBounds {
                x: min_x as f64,
                y: min_y as f64,
                width: (max_x - min_x).max(0.0) as f64,
                height: (max_y - min_y).max(0.0) as f64,
                local_x: local_rect.x0,
                local_y: local_rect.y0,
            });
        }
        if visual && matches!(sub, SubTarget::Whole) {
            let w = rect.width() as f32;
            let h = rect.height() as f32;
            if w > 0.0 && h > 0.0 {
                let mat = self.eval_visual_matrix(node, &scope.nodes, local_time, layout);
                let corners = [(0.0f32, 0.0f32), (w, 0.0), (w, h), (0.0, h)];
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
                    let ax = rect.x0 as f32 + px;
                    let ay = rect.y0 as f32 + py;
                    min_x = min_x.min(ax);
                    min_y = min_y.min(ay);
                    max_x = max_x.max(ax);
                    max_y = max_y.max(ay);
                }
                return Some(ElementBounds {
                    x: min_x as f64,
                    y: min_y as f64,
                    width: (max_x - min_x).max(0.0) as f64,
                    height: (max_y - min_y).max(0.0) as f64,
                    local_x: local_rect.x0,
                    local_y: local_rect.y0,
                });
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

    fn eval_visual_matrix(
        &self,
        node: &ResolvedNode,
        scope_nodes: &[ResolvedNode],
        local_time: f64,
        layout: &ComputedSceneLayout,
    ) -> glam::Mat4 {
        let active_states = collect_active_nodes(scope_nodes, local_time, self.fps);
        let key = get_node_key(node);
        let node_local_time = (local_time - node.resolved_start).max(0.0);
        let lifespan = (node.resolved_end - node.resolved_start).max(0.0);
        let progress = if lifespan > 0.0 {
            (node_local_time / lifespan).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let fallback_state = ActiveNodeState {
            node,
            local_time: node_local_time,
            progress: progress as f32,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let state = active_states
            .iter()
            .find(|s| get_node_key(s.node) == key || s.node.id == node.id)
            .unwrap_or(&fallback_state);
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
        let (w, h) = self.node_box_size(layout, node, &key);
        let (_, mat) = eval_node_anim_with_keyframes(
            &node.node,
            Some(&style),
            state,
            w,
            h,
            Some(&self.keyframes),
            self.fps as f32,
        );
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
        let rect = self
            .primary_layout
            .abs_node_bounds
            .get(key)
            .or_else(|| self.primary_layout.node_bounds.get(key))
            .copied()?;
        let local = self
            .primary_layout
            .node_bounds
            .get(key)
            .copied()
            .unwrap_or(rect);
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
        if let Some(b) = self.query_scope(
            &self.primary_scope,
            &self.primary_layout,
            self.primary_local_time,
            selector,
            &sel.node_id,
            &sel.sub,
            visual,
        ) {
            return Some(b);
        }
        for (scope, layout, local_time) in &self.fallbacks {
            if let Some(b) = self.query_scope(
                scope,
                layout,
                *local_time,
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
        let Some(parent) = self.parent_key.as_deref() else {
            return None;
        };
        self.bounds_from_layout(parent)
    }
}

/// Layout-backed [`FrameBakeLayout`] passed to `j2v_template` pre-baking.
pub struct RenderBakeLayout {
    width: f32,
    height: f32,
    fps: u32,
    fonts: Arc<FontRegistry>,
    svgs: Arc<SvgCache>,
    keyframes: Arc<BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    scenes: Vec<Arc<ScopeSnapshot>>,
    overlays: Option<Arc<ScopeSnapshot>>,
    dynamic_ids: HashMap<(String, String), bool>,
    layout_cache: RefCell<HashMap<(String, i64), Arc<ComputedSceneLayout>>>,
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
        let fonts = Arc::new(fonts.clone());
        let svgs = Arc::new(svgs.clone());
        let mut scenes = Vec::with_capacity(project.scenes.len());
        let mut dynamic_ids = HashMap::new();
        for scene in &project.scenes {
            let nodes = Arc::new(scene.nodes.clone());
            collect_dynamic_ids(&nodes, &scene.id, &mut dynamic_ids);
            let static_layout = layouts
                .scenes
                .get(&scene.id)
                .cloned()
                .unwrap_or_else(|| {
                    let refs: Vec<&ResolvedNode> = scene.nodes.iter().collect();
                    Arc::new(compute_scene_layout(&refs, width, height, fonts.as_ref()))
                });
            scenes.push(Arc::new(ScopeSnapshot {
                key: scene.id.clone(),
                start_time: scene.start_time,
                duration: scene.duration,
                nodes,
                static_layout,
            }));
        }
        let overlay_nodes = Arc::new(project.overlays.clone());
        collect_dynamic_ids(&overlay_nodes, OVERLAYS_LAYOUT_KEY, &mut dynamic_ids);
        let overlays = Some(Arc::new(ScopeSnapshot {
            key: OVERLAYS_LAYOUT_KEY.to_string(),
            start_time: 0.0,
            duration: project.total_duration,
            nodes: overlay_nodes,
            static_layout: Arc::clone(&layouts.overlays),
        }));
        Self {
            width,
            height,
            fps: project.fps.max(1),
            fonts,
            svgs,
            keyframes: Arc::new(project.keyframes.clone()),
            scenes,
            overlays,
            dynamic_ids,
            layout_cache: RefCell::new(HashMap::new()),
        }
    }

    fn scope_by_id(&self, scene_id: Option<&str>) -> Option<Arc<ScopeSnapshot>> {
        match scene_id {
            Some(id) => self.scenes.iter().find(|s| s.key == id).cloned(),
            None => self.overlays.clone(),
        }
    }

    fn active_scene_at(&self, global_time: f64) -> Option<(Arc<ScopeSnapshot>, f64)> {
        if self.scenes.is_empty() {
            return None;
        }
        let idx = self
            .scenes
            .iter()
            .position(|s| {
                global_time >= s.start_time && global_time < s.start_time + s.duration
            })
            .or_else(|| {
                self.scenes
                    .iter()
                    .rposition(|s| global_time >= s.start_time)
            })
            .unwrap_or(0);
        let scope = self.scenes[idx].clone();
        let local_time = global_time - scope.start_time;
        Some((scope, local_time))
    }

    fn layout_for(
        &self,
        scope: &ScopeSnapshot,
        local_time: f64,
    ) -> Arc<ComputedSceneLayout> {
        BoundsCtx::layout_for_scope(
            scope,
            local_time,
            self.width,
            self.height,
            self.fonts.as_ref(),
            self.fps,
            &self.layout_cache,
        )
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
        let primary_layout = self.layout_for(&primary_scope, primary_local_time);
        let mut fallbacks = Vec::new();
        if scene_id.is_none() {
            if enforce_active {
                if let Some((scope, local_time)) = self.active_scene_at(global_time) {
                    let layout = self.layout_for(&scope, local_time);
                    fallbacks.push((scope, layout, local_time));
                }
            } else {
                for scene in &self.scenes {
                    let layout = Arc::clone(&scene.static_layout);
                    fallbacks.push((scene.clone(), layout, 0.0));
                }
            }
        }
        Some(BoundsCtx {
            primary_scope,
            primary_layout,
            primary_local_time,
            fallbacks,
            node_key: node_key.to_string(),
            parent_key: parent_key.map(|s| s.to_string()),
            enforce_active,
            fonts: Arc::clone(&self.fonts),
            svgs: Arc::clone(&self.svgs),
            keyframes: Arc::clone(&self.keyframes),
            fps: self.fps,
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
            if let Some(dyn_flag) = self.dynamic_ids.get(&(sid.to_string(), sel.node_id.clone())) {
                return *dyn_flag;
            }
            return false;
        }
        if let Some(dyn_flag) = self
            .dynamic_ids
            .get(&(OVERLAYS_LAYOUT_KEY.to_string(), sel.node_id.clone()))
        {
            return *dyn_flag;
        }
        self.scenes.iter().any(|scene| {
            self.dynamic_ids
                .get(&(scene.key.clone(), sel.node_id.clone()))
                .copied()
                .unwrap_or(false)
        })
    }
}

fn collect_dynamic_ids(
    nodes: &[ResolvedNode],
    scope_key: &str,
    out: &mut HashMap<(String, String), bool>,
) {
    for node in nodes {
        if let Some(id) = node.id.clone().or_else(|| node.node.id.clone()) {
            out.insert((scope_key.to_string(), id), node_is_dynamic_for_bake(node));
        }
        collect_dynamic_ids(&node.children, scope_key, out);
    }
}

// ---------------------------------------------------------------------------
// Static post-layout resolution + bounded fixed-point passes
// ---------------------------------------------------------------------------

struct StaticExpr {
    scope: Option<usize>,
    node_key: String,
    parent_key: Option<String>,
    prop: String,
    raw: String,
    layout_affecting: bool,
    last: Option<String>,
}

fn collect_static_exprs(
    nodes: &[ResolvedNode],
    scope: Option<usize>,
    scope_id: Option<&str>,
    parent_key: Option<&str>,
    layout: &RenderBakeLayout,
    out: &mut Vec<StaticExpr>,
) {
    for node in nodes {
        let key = get_node_key(node);
        if let Some(style) = &node.node.style {
            for (prop, raw) in &style.raw_css_decls {
                if !contains_el_fn(raw) || contains_time_var(raw) {
                    continue;
                }
                let refs = extract_el_refs(raw);
                let target_dynamic = refs
                    .iter()
                    .any(|r| layout.target_is_dynamic(scope_id, r));
                if target_dynamic {
                    continue;
                }
                out.push(StaticExpr {
                    scope,
                    node_key: key.clone(),
                    parent_key: parent_key.map(|s| s.to_string()),
                    prop: prop.clone(),
                    raw: raw.clone(),
                    layout_affecting: is_layout_affecting_style_prop(prop),
                    last: None,
                });
            }
        }
        collect_static_exprs(
            &node.children,
            scope,
            scope_id,
            Some(key.as_str()),
            layout,
            out,
        );
    }
}

fn with_node_mut<F: FnMut(&mut ResolvedNode)>(
    nodes: &mut [ResolvedNode],
    key: &str,
    f: &mut F,
) -> bool {
    for node in nodes.iter_mut() {
        if get_node_key(node) == key {
            f(node);
            return true;
        }
        if !node.children.is_empty() && with_node_mut(&mut node.children, key, f) {
            return true;
        }
    }
    false
}

fn apply_static_expr_to_project(
    project: &mut ResolvedProject,
    scope: Option<usize>,
    node_key: &str,
    prop: &str,
    resolved: Option<&str>,
) {
    let mut apply = |node: &mut ResolvedNode| {
        if let Some(style) = node.node.style.as_mut() {
            let norm = norm_key_local(prop);
            style
                .raw_css_decls
                .retain(|k, _| norm_key_local(k) != norm);
            if let Some(val) = resolved {
                apply_declaration(style, prop, val);
            }
        }
    };
    match scope {
        Some(si) => {
            if let Some(scene) = project.scenes.get_mut(si) {
                with_node_mut(&mut scene.nodes, node_key, &mut apply);
            }
        }
        None => {
            with_node_mut(&mut project.overlays, node_key, &mut apply);
        }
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

fn resolve_static_animations_in(
    nodes: &mut [ResolvedNode],
    scope_id: Option<&str>,
    parent_key: Option<&str>,
    layout: &RenderBakeLayout,
    style_ctx: &StyleContext,
    width: f32,
    height: f32,
    fps: u32,
) {
    for node in nodes.iter_mut() {
        let key = get_node_key(node);
        let em_base = node
            .node
            .style
            .as_ref()
            .and_then(|s| s.font_size.clone())
            .map(|lp| match lp {
                j2v_types::values::LengthPercentage::Points(p) => p,
                _ => DEFAULT_ROOT_FONT_SIZE,
            })
            .unwrap_or(DEFAULT_ROOT_FONT_SIZE);
        if !node.node.animations.is_empty() {
            let lookup: Option<Rc<dyn BoundsLookup>> = node.node.animations.iter().any(|a| {
                !animation_is_dynamic_with_layout(a, scope_id, layout)
                    && a.properties.values().any(|kf| {
                        [kf.from.as_ref(), Some(&kf.to)]
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str())
                            .any(|s| contains_el_fn(s) || contains_time_var(s))
                    })
            }).then(|| layout.lookup_static(scope_id, &key, parent_key));
            for anim in node.node.animations.iter_mut() {
                if animation_is_dynamic_with_layout(anim, scope_id, layout) {
                    continue;
                }
                if let Some(lookup) = lookup.as_deref() {
                    let _ = j2v_animation::interpolate::resolve_property_animation_exprs(
                        anim,
                        None,
                        Some(lookup),
                        style_ctx,
                        em_base,
                    );
                }
            }
        }
        let _ = (width, height, fps);
        resolve_static_animations_in(
            &mut node.children,
            scope_id,
            Some(key.as_str()),
            layout,
            style_ctx,
            width,
            height,
            fps,
        );
    }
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
    check_layout_el_cycles(project)?;

    let mut layouts = compute_all_layouts(project, fonts);
    let mut pending: Vec<StaticExpr> = Vec::new();
    {
        let layout = RenderBakeLayout::new(project, &layouts, fonts, svgs);
        for (si, scene) in project.scenes.iter().enumerate() {
            collect_static_exprs(
                &scene.nodes,
                Some(si),
                Some(scene.id.as_str()),
                None,
                &layout,
                &mut pending,
            );
        }
        collect_static_exprs(
            &project.overlays,
            None,
            None,
            None,
            &layout,
            &mut pending,
        );
    }

    if !pending.is_empty() {
        let style_ctx = StyleContext::new(
            project.width as f32,
            project.height as f32,
            DEFAULT_ROOT_FONT_SIZE,
        );
        for pass in 0..3 {
            let layout = RenderBakeLayout::new(project, &layouts, fonts, svgs);
            let mut layout_changed = false;
            for expr in pending.iter_mut() {
                let scene_id = expr
                    .scope
                    .and_then(|si| project.scenes.get(si).map(|s| s.id.clone()));
                let lookup = layout.lookup_static(
                    scene_id.as_deref(),
                    &expr.node_key,
                    expr.parent_key.as_deref(),
                );
                let resolved = j2v_types::css_math::resolve_runtime_css_expr_with_prop(
                    &expr.raw,
                    None,
                    Some(&*lookup),
                    &style_ctx,
                    DEFAULT_ROOT_FONT_SIZE,
                    Some(&expr.prop),
                );
                if let Some(res) = &resolved {
                    if expr.layout_affecting && expr.last.as_deref() != Some(res.as_str()) {
                        layout_changed = true;
                    }
                    expr.last = Some(res.clone());
                }
                apply_static_expr_to_project(
                    project,
                    expr.scope,
                    &expr.node_key,
                    &expr.prop,
                    resolved.as_deref(),
                );
            }
            drop(layout);
            if layout_changed && pass < 2 {
                layouts = compute_all_layouts(project, fonts);
            } else {
                break;
            }
        }
    }

    {
        let layout = RenderBakeLayout::new(project, &layouts, fonts, svgs);
        let style_ctx = StyleContext::new(
            project.width as f32,
            project.height as f32,
            DEFAULT_ROOT_FONT_SIZE,
        );
        let width = project.width as f32;
        let height = project.height as f32;
        let fps = project.fps.max(1);
        for si in 0..project.scenes.len() {
            let scene_id = project.scenes[si].id.clone();
            resolve_static_animations_in(
                &mut project.scenes[si].nodes,
                Some(scene_id.as_str()),
                None,
                &layout,
                &style_ctx,
                width,
                height,
                fps,
            );
        }
        resolve_static_animations_in(
            &mut project.overlays,
            None,
            None,
            &layout,
            &style_ctx,
            width,
            height,
            fps,
        );
    }
    let final_layout = RenderBakeLayout::new(project, &layouts, fonts, svgs);
    j2v_template::bake_resolved_project_up_to(
        project,
        audio,
        max_frame_inclusive,
        Some(&final_layout),
    )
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
    fn cycle_detection_reports_cycle_path() {
        let resolved = parse_resolved(json!({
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
        let err = check_layout_el_cycles(&resolved).unwrap_err().to_string();
        assert!(err.contains("card-a -> card-b -> card-a"), "err={err}");
        let mut resolved = resolved;
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let audio = j2v_audio::AudioCache::new();
        let bake_err = bake_resolved_project_with_layout(&mut resolved, &audio, &fonts, &svgs)
            .unwrap_err()
            .to_string();
        assert!(bake_err.contains("card-a -> card-b -> card-a"), "err={bake_err}");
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
        // Shared project keyframes stay unmutated.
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
    }
}
