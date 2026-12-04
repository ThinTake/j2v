//! Native `<diagram>` / `<flow>` node: deterministic layouts (`layered`,
//! `stack`, `sequence`, `waterfall`, `mindmap`, `radial`) and animated Skia
//! rendering.
//!
//! Pure functional evaluation (`frame = f(t)`): layout is a deterministic
//! function of `(attrs, rect)` with per-thread memoization, and step reveals
//! (`0.35s` node entrance, `0.45s` `StrokePath` edge sweep) are pure functions
//! of `local_time`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use skia_safe::{
    Canvas, Color4f, Paint, PaintStyle, PathBuilder, PathEffect, Point, RRect, Rect,
};

use crate::annotate::StrokePath;
use crate::fonts::FontRegistry;
use crate::svg::SvgCache;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, ParagraphCache, TextRenderParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramLayoutKind {
    Layered,
    Stack,
    Sequence,
    Waterfall,
    Mindmap,
    Radial,
}

impl DiagramLayoutKind {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "stack" | "osi" | "layers" => Self::Stack,
            "sequence" | "seq" | "uml" => Self::Sequence,
            "waterfall" | "timeline" | "gantt" => Self::Waterfall,
            "mindmap" => Self::Mindmap,
            "radial" => Self::Radial,
            _ => Self::Layered,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramDirection {
    LR,
    TB,
    BT,
    Bilateral,
    Radial,
}

impl DiagramDirection {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "TB" | "TD" | "VERTICAL" => Self::TB,
            "BT" => Self::BT,
            "BILATERAL" => Self::Bilateral,
            "RADIAL" => Self::Radial,
            _ => Self::LR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramEdgeStyle {
    Curved,
    Orthogonal,
    Straight,
}

impl DiagramEdgeStyle {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "orthogonal" | "ortho" | "elbow" => Self::Orthogonal,
            "straight" | "line" => Self::Straight,
            _ => Self::Curved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagramTheme {
    Card,
    Minimal,
    Pill,
}

impl DiagramTheme {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "minimal" => Self::Minimal,
            "pill" => Self::Pill,
            _ => Self::Card,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagramNodeSpec {
    pub id: String,
    pub label: String,
    pub sublabel: Option<String>,
    pub badge: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    /// Waterfall start time (in `unit` units).
    pub start: Option<f32>,
    /// Waterfall duration (in `unit` units).
    pub duration: Option<f32>,
    /// Waterfall end time (in `unit` units; derives duration if `duration` is absent).
    pub end: Option<f32>,
    /// Waterfall explicit display value override.
    pub value: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DiagramEdgeSpec {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub dashed: bool,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DiagramGroupSpec {
    pub label: String,
    pub nodes: Vec<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DiagramStepSpec {
    pub at: Option<serde_json::Value>,
    pub reveal: Vec<String>,
    pub highlight: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiagramAttrs {
    pub layout: DiagramLayoutKind,
    pub direction: DiagramDirection,
    pub node_gap: f32,
    pub layer_gap: f32,
    pub layer_gap_explicit: Option<f32>,
    pub edge_style: DiagramEdgeStyle,
    pub theme: DiagramTheme,
    pub root: Option<String>,
    pub unit: String,
    pub total_duration: Option<f32>,
    pub nodes: Vec<DiagramNodeSpec>,
    pub edges: Vec<DiagramEdgeSpec>,
    pub groups: Vec<DiagramGroupSpec>,
    pub steps: Vec<DiagramStepSpec>,
}

#[derive(Debug, Clone)]
pub struct DiagramNodeLayout {
    pub id: String,
    pub spec: DiagramNodeSpec,
    pub rect: Rect,
    pub rank: usize,
    pub order: usize,
    /// Optional inherited branch color (used by mindmap descendants).
    pub effective_color: Option<String>,
    /// Waterfall-specific full track row metadata.
    pub waterfall_row: Option<WaterfallRowMeta>,
}

#[derive(Debug, Clone)]
pub struct WaterfallRowMeta {
    pub label_rect: Rect,
    pub track_rect: Rect,
    pub start_val: f32,
    pub dur_val: f32,
    pub display_val: String,
}

#[derive(Debug, Clone)]
pub struct DiagramEdgeLayout {
    pub from: String,
    pub to: String,
    /// Canonical `"from->to"` identifier.
    pub key: String,
    /// Disambiguated `"from->to#1"`, `"from->to#2"`, ... identifier for repeated pairs.
    pub occurrence_key: String,
    pub label: Option<String>,
    pub dashed: bool,
    pub color: Option<String>,
    pub points: Vec<Point>,
    pub tip: Point,
    pub dir: (f32, f32),
    pub bounds: Rect,
    pub label_pos: Point,
    /// When true (sequence self-calls / straight message arrows), place label above `label_pos`.
    pub label_above: bool,
}

#[derive(Debug, Clone)]
pub struct DiagramGroupLayout {
    pub label: String,
    pub color: Option<String>,
    pub bracket_rect: Rect,
}

#[derive(Debug, Clone)]
pub struct DiagramLifeline {
    pub node_id: String,
    pub x: f32,
    pub y_top: f32,
    pub y_bottom: f32,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WaterfallAxisMeta {
    pub track_x0: f32,
    pub track_x1: f32,
    pub axis_y: f32,
    pub bottom_y: f32,
    pub max_val: f32,
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct DiagramLayout {
    pub node_rects: HashMap<String, Rect>,
    pub nodes: Vec<DiagramNodeLayout>,
    pub edges: Vec<DiagramEdgeLayout>,
    pub scale: f32,
    pub layout_kind: DiagramLayoutKind,
    pub groups: Vec<DiagramGroupLayout>,
    pub lifelines: Vec<DiagramLifeline>,
    pub waterfall_axis: Option<WaterfallAxisMeta>,
}

pub fn parse_diagram_attrs(attrs: &HashMap<String, serde_json::Value>) -> DiagramAttrs {
    let layout = attrs
        .get("layout")
        .and_then(|v| v.as_str())
        .map(DiagramLayoutKind::parse)
        .unwrap_or(DiagramLayoutKind::Layered);

    let direction = attrs
        .get("direction")
        .and_then(|v| v.as_str())
        .map(DiagramDirection::parse)
        .unwrap_or(DiagramDirection::LR);

    let node_gap = attrs
        .get("nodeGap")
        .and_then(val_as_f32)
        .unwrap_or(48.0)
        .max(4.0);

    let layer_gap_explicit = attrs.get("layerGap").and_then(val_as_f32).map(|g| g.max(4.0));
    let layer_gap = layer_gap_explicit.unwrap_or(96.0).max(8.0);

    let edge_style = attrs
        .get("edgeStyle")
        .and_then(|v| v.as_str())
        .map(DiagramEdgeStyle::parse)
        .unwrap_or(DiagramEdgeStyle::Curved);

    let theme = attrs
        .get("theme")
        .and_then(|v| v.as_str())
        .map(DiagramTheme::parse)
        .unwrap_or(DiagramTheme::Card);

    let root = attrs
        .get("root")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let unit = attrs
        .get("unit")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("ms")
        .to_string();

    let total_duration = attrs
        .get("totalDuration")
        .or_else(|| attrs.get("maxTime"))
        .and_then(val_as_f32)
        .filter(|v| *v > 0.0);

    let mut nodes = Vec::new();
    let mut seen_ids = HashSet::new();
    if let Some(arr) = attrs.get("nodes").and_then(|v| v.as_array()) {
        for (idx, item) in arr.iter().enumerate() {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("node_{idx}"));
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            let label = obj
                .get("label")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string();
            let sublabel = obj
                .get("sublabel")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let badge = obj
                .get("badge")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let icon = obj
                .get("icon")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let color = obj
                .get("color")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let start = obj.get("start").and_then(val_as_f32);
            let duration = obj.get("duration").and_then(val_as_f32);
            let end = obj.get("end").and_then(val_as_f32);
            let value = obj
                .get("value")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            nodes.push(DiagramNodeSpec {
                id,
                label,
                sublabel,
                badge,
                icon,
                color,
                start,
                duration,
                end,
                value,
            });
        }
    }

    let mut edges = Vec::new();
    if let Some(arr) = attrs.get("edges").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let Some(from) = obj
                .get("from")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
            else {
                continue;
            };
            let Some(to) = obj
                .get("to")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
            else {
                continue;
            };
            let label = obj
                .get("label")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let dashed = obj
                .get("dashed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let color = obj
                .get("color")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            edges.push(DiagramEdgeSpec {
                from,
                to,
                label,
                dashed,
                color,
            });
        }
    }

    let mut groups = Vec::new();
    if let Some(arr) = attrs.get("groups").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let label = obj
                .get("label")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let node_list = obj
                .get("nodes")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.trim().trim_start_matches('#').to_string())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if label.is_empty() && node_list.is_empty() {
                continue;
            }
            let color = obj
                .get("color")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            groups.push(DiagramGroupSpec {
                label,
                nodes: node_list,
                color,
            });
        }
    }

    let mut steps = Vec::new();
    if let Some(arr) = attrs.get("steps").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let at = obj.get("at").cloned();
            let reveal = obj
                .get("reveal")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .map(normalize_step_token)
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let highlight = obj
                .get("highlight")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .map(normalize_step_token)
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            steps.push(DiagramStepSpec {
                at,
                reveal,
                highlight,
            });
        }
    }

    DiagramAttrs {
        layout,
        direction,
        node_gap,
        layer_gap,
        layer_gap_explicit,
        edge_style,
        theme,
        root,
        unit,
        total_duration,
        nodes,
        edges,
        groups,
        steps,
    }
}

fn normalize_step_token(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('#').trim();
    if let Some((a, b)) = trimmed.split_once("->") {
        format!("{}->{}", a.trim(), b.trim())
    } else {
        trimmed.to_string()
    }
}

fn val_as_f32(v: &serde_json::Value) -> Option<f32> {
    if let Some(n) = v.as_f64() {
        Some(n as f32)
    } else if let Some(s) = v.as_str() {
        let s = s.trim();
        let stripped = s
            .strip_suffix("ms")
            .or_else(|| s.strip_suffix("px"))
            .or_else(|| s.strip_suffix('s'))
            .unwrap_or(s)
            .trim();
        stripped.parse::<f32>().ok()
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Thread-Local Memoization + Layout Dispatcher
// ---------------------------------------------------------------------------

const MAX_DIAGRAM_CACHE_ENTRIES: usize = 32;

thread_local! {
    static DIAGRAM_LAYOUT_CACHE: RefCell<Vec<(u64, DiagramLayout)>> = const { RefCell::new(Vec::new()) };
}

fn hash_diagram_layout_key(parsed: &DiagramAttrs, rect: Rect) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parsed.layout.hash(&mut h);
    parsed.direction.hash(&mut h);
    parsed.node_gap.to_bits().hash(&mut h);
    parsed.layer_gap.to_bits().hash(&mut h);
    parsed.layer_gap_explicit.map(f32::to_bits).hash(&mut h);
    parsed.edge_style.hash(&mut h);
    parsed.theme.hash(&mut h);
    parsed.root.hash(&mut h);
    parsed.unit.hash(&mut h);
    parsed.total_duration.map(f32::to_bits).hash(&mut h);
    rect.left().to_bits().hash(&mut h);
    rect.top().to_bits().hash(&mut h);
    rect.right().to_bits().hash(&mut h);
    rect.bottom().to_bits().hash(&mut h);
    parsed.nodes.len().hash(&mut h);
    for n in &parsed.nodes {
        n.id.hash(&mut h);
        n.label.hash(&mut h);
        n.sublabel.hash(&mut h);
        n.badge.hash(&mut h);
        n.icon.hash(&mut h);
        n.color.hash(&mut h);
        n.start.map(f32::to_bits).hash(&mut h);
        n.duration.map(f32::to_bits).hash(&mut h);
        n.end.map(f32::to_bits).hash(&mut h);
        n.value.hash(&mut h);
    }
    parsed.edges.len().hash(&mut h);
    for e in &parsed.edges {
        e.from.hash(&mut h);
        e.to.hash(&mut h);
        e.label.hash(&mut h);
        e.dashed.hash(&mut h);
        e.color.hash(&mut h);
    }
    parsed.groups.len().hash(&mut h);
    for g in &parsed.groups {
        g.label.hash(&mut h);
        g.nodes.hash(&mut h);
        g.color.hash(&mut h);
    }
    h.finish()
}

/// Pure, deterministic layout for `<diagram>` / `<flow>` nodes across all
/// supported layout modes (`layered`, `stack`, `sequence`, `waterfall`,
/// `mindmap`, `radial`).
pub fn compute_diagram_layout(
    attrs: &HashMap<String, serde_json::Value>,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let parsed = parse_diagram_attrs(attrs);
    if parsed.nodes.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return DiagramLayout {
            node_rects: HashMap::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            scale: 1.0,
            layout_kind: parsed.layout,
            groups: Vec::new(),
            lifelines: Vec::new(),
            waterfall_axis: None,
        };
    }

    let key = hash_diagram_layout_key(&parsed, rect);
    if let Some(cached) = DIAGRAM_LAYOUT_CACHE.with(|c| {
        let mut guard = c.borrow_mut();
        if let Some(pos) = guard.iter().position(|(k, _)| *k == key) {
            let entry = guard.remove(pos);
            let out = entry.1.clone();
            guard.push(entry);
            Some(out)
        } else {
            None
        }
    }) {
        return cached;
    }

    let layout = match parsed.layout {
        DiagramLayoutKind::Layered => compute_layered_layout(&parsed, rect, font_registry),
        DiagramLayoutKind::Stack => compute_stack_layout(&parsed, rect, font_registry),
        DiagramLayoutKind::Sequence => compute_sequence_layout(&parsed, rect, font_registry),
        DiagramLayoutKind::Waterfall => compute_waterfall_layout(&parsed, rect, font_registry),
        DiagramLayoutKind::Mindmap => {
            if parsed.direction == DiagramDirection::Radial {
                compute_radial_mindmap_layout(&parsed, rect, font_registry)
            } else {
                compute_bilateral_mindmap_layout(&parsed, rect, font_registry)
            }
        }
        DiagramLayoutKind::Radial => compute_radial_mindmap_layout(&parsed, rect, font_registry),
    };

    DIAGRAM_LAYOUT_CACHE.with(|c| {
        let mut guard = c.borrow_mut();
        if guard.len() >= MAX_DIAGRAM_CACHE_ENTRIES {
            guard.remove(0);
        }
        guard.push((key, layout.clone()));
    });
    layout
}

fn assign_edge_occurrence_keys(edges: &[DiagramEdgeSpec]) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::with_capacity(edges.len());
    for e in edges {
        let base = format!("{}->{}", e.from, e.to);
        let c = counts.entry(base.clone()).or_insert(0);
        *c += 1;
        out.push(format!("{base}#{}", *c));
    }
    out
}

// ---------------------------------------------------------------------------
// 1. Layered Layout (Simple Sugiyama: LR / TB)
// ---------------------------------------------------------------------------

fn measure_node_box_scaled(
    spec: &DiagramNodeSpec,
    font_registry: &FontRegistry,
    font_scale: f32,
    min_w: f32,
    max_w: f32,
) -> (f32, f32) {
    let label_params = TextRenderParams {
        text: &spec.label,
        font_family: "Google Sans",
        font_size: 18.0 * font_scale,
        font_weight: 600,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        ..Default::default()
    };
    let label_para = create_paragraph(&label_params, font_registry, 10_000.0);
    let label_w = label_para.max_intrinsic_width();

    let mut sub_w = 0.0f32;
    let has_sub = spec
        .sublabel
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if let Some(sub) = spec.sublabel.as_deref().filter(|s| !s.trim().is_empty()) {
        let sub_params = TextRenderParams {
            text: sub,
            font_family: "Google Sans",
            font_size: 13.0 * font_scale,
            font_weight: 400,
            color: Color4f::new(0.8, 0.8, 0.8, 1.0),
            ..Default::default()
        };
        let sub_para = create_paragraph(&sub_params, font_registry, 10_000.0);
        sub_w = sub_para.max_intrinsic_width();
    }

    let icon_space = if spec.icon.is_some() { 38.0 * font_scale } else { 0.0 };
    let h_pad = 36.0 * font_scale;
    let raw_w = label_w.max(sub_w) + h_pad + icon_space + 10.0;
    let width = raw_w.clamp(min_w, max_w);

    let avail_text_w = (width - h_pad - icon_space).max(40.0);
    let wrapped_para = create_paragraph(&label_params, font_registry, avail_text_w);
    let wraps = wrapped_para.line_number() > 1;
    let height = match (has_sub, wraps) {
        (true, true) => 88.0 * font_scale,
        (true, false) => 78.0 * font_scale,
        (false, true) => 74.0 * font_scale,
        (false, false) => 64.0 * font_scale,
    };

    (width, height)
}

fn measure_node_box(spec: &DiagramNodeSpec, font_registry: &FontRegistry) -> (f32, f32) {
    measure_node_box_scaled(spec, font_registry, 1.0, 140.0, 280.0)
}

fn break_cycles_and_rank(n: usize, raw_edges: &[(usize, usize)]) -> Vec<usize> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, &(u, v)) in raw_edges.iter().enumerate() {
        if u != v {
            adj[u].push((v, ei));
        }
    }

    let mut state = vec![0u8; n];
    let mut is_back_edge = vec![false; raw_edges.len()];

    fn dfs(
        u: usize,
        adj: &[Vec<(usize, usize)>],
        state: &mut [u8],
        is_back_edge: &mut [bool],
    ) {
        state[u] = 1;
        for &(v, ei) in &adj[u] {
            match state[v] {
                0 => dfs(v, adj, state, is_back_edge),
                1 => is_back_edge[ei] = true,
                _ => {}
            }
        }
        state[u] = 2;
    }

    for start in 0..n {
        if state[start] == 0 {
            dfs(start, &adj, &mut state, &mut is_back_edge);
        }
    }

    let mut dag_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for (ei, &(u, v)) in raw_edges.iter().enumerate() {
        if u == v {
            continue;
        }
        let (a, b) = if is_back_edge[ei] { (v, u) } else { (u, v) };
        dag_adj[a].push(b);
        in_deg[b] += 1;
    }

    let mut queue = VecDeque::new();
    for (i, &deg) in in_deg.iter().enumerate() {
        if deg == 0 {
            queue.push_back(i);
        }
    }

    let mut topo = Vec::with_capacity(n);
    while let Some(u) = queue.pop_front() {
        topo.push(u);
        for &v in &dag_adj[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                queue.push_back(v);
            }
        }
    }
    if topo.len() < n {
        for i in 0..n {
            if !topo.contains(&i) {
                topo.push(i);
            }
        }
    }

    let mut rank = vec![0usize; n];
    for &u in &topo {
        for &v in &dag_adj[u] {
            if rank[v] < rank[u] + 1 {
                rank[v] = rank[u] + 1;
            }
        }
    }
    rank
}

fn order_layers_barycenter(
    n: usize,
    ranks: &[usize],
    raw_edges: &[(usize, usize)],
) -> Vec<Vec<usize>> {
    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    for (i, &r) in ranks.iter().enumerate() {
        layers[r].push(i);
    }

    if layers.len() <= 1 {
        return layers;
    }

    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in raw_edges {
        if u != v && ranks[u] != ranks[v] {
            neighbors[u].push(v);
            neighbors[v].push(u);
        }
    }

    let mut pos_in_layer = vec![0usize; n];
    let refresh_positions = |layers: &[Vec<usize>], pos: &mut [usize]| {
        for layer in layers {
            for (idx, &node_idx) in layer.iter().enumerate() {
                pos[node_idx] = idx;
            }
        }
    };
    refresh_positions(&layers, &mut pos_in_layer);

    for _pass in 0..2 {
        for r in 1..layers.len() {
            let mut scored: Vec<(f32, usize, usize)> = layers[r]
                .iter()
                .enumerate()
                .map(|(cur_idx, &u)| {
                    let prev_neighbors: Vec<usize> = neighbors[u]
                        .iter()
                        .copied()
                        .filter(|&nb| ranks[nb] < r)
                        .collect();
                    let bary = if prev_neighbors.is_empty() {
                        cur_idx as f32
                    } else {
                        let sum: usize = prev_neighbors.iter().map(|&nb| pos_in_layer[nb]).sum();
                        sum as f32 / prev_neighbors.len() as f32
                    };
                    (bary, cur_idx, u)
                })
                .collect();
            scored.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.1.cmp(&b.1))
            });
            layers[r] = scored.into_iter().map(|(_, _, u)| u).collect();
            refresh_positions(&layers, &mut pos_in_layer);
        }

        for r in (0..layers.len() - 1).rev() {
            let mut scored: Vec<(f32, usize, usize)> = layers[r]
                .iter()
                .enumerate()
                .map(|(cur_idx, &u)| {
                    let next_neighbors: Vec<usize> = neighbors[u]
                        .iter()
                        .copied()
                        .filter(|&nb| ranks[nb] > r)
                        .collect();
                    let bary = if next_neighbors.is_empty() {
                        cur_idx as f32
                    } else {
                        let sum: usize = next_neighbors.iter().map(|&nb| pos_in_layer[nb]).sum();
                        sum as f32 / next_neighbors.len() as f32
                    };
                    (bary, cur_idx, u)
                })
                .collect();
            scored.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.1.cmp(&b.1))
            });
            layers[r] = scored.into_iter().map(|(_, _, u)| u).collect();
            refresh_positions(&layers, &mut pos_in_layer);
        }
    }

    layers
}

fn compute_layered_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let mut id_to_idx = HashMap::with_capacity(n);
    for (i, node) in parsed.nodes.iter().enumerate() {
        id_to_idx.insert(node.id.as_str(), i);
    }

    let mut valid_edges: Vec<&DiagramEdgeSpec> = Vec::new();
    let mut raw_edges: Vec<(usize, usize)> = Vec::new();
    for e in &parsed.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        {
            raw_edges.push((u, v));
            valid_edges.push(e);
        }
    }

    let ranks = break_cycles_and_rank(n, &raw_edges);
    let layers = order_layers_barycenter(n, &ranks, &raw_edges);

    let box_sizes: Vec<(f32, f32)> = parsed
        .nodes
        .iter()
        .map(|spec| measure_node_box(spec, font_registry))
        .collect();

    let is_vertical = matches!(parsed.direction, DiagramDirection::TB | DiagramDirection::BT);
    let num_layers = layers.len();
    let mut rank_w = vec![0.0f32; num_layers];
    let mut rank_h = vec![0.0f32; num_layers];

    for (r, layer) in layers.iter().enumerate() {
        if is_vertical {
            let max_h = layer.iter().map(|&u| box_sizes[u].1).fold(0.0f32, f32::max);
            let sum_w: f32 = layer.iter().map(|&u| box_sizes[u].0).sum();
            let gaps = parsed.node_gap * layer.len().saturating_sub(1) as f32;
            rank_w[r] = sum_w + gaps;
            rank_h[r] = max_h;
        } else {
            let max_w = layer.iter().map(|&u| box_sizes[u].0).fold(0.0f32, f32::max);
            let sum_h: f32 = layer.iter().map(|&u| box_sizes[u].1).sum();
            let gaps = parsed.node_gap * layer.len().saturating_sub(1) as f32;
            rank_w[r] = max_w;
            rank_h[r] = sum_h + gaps;
        }
    }

    let (total_w, total_h) = if is_vertical {
        let w = rank_w.iter().copied().fold(0.0f32, f32::max);
        let h: f32 = rank_h.iter().sum::<f32>()
            + parsed.layer_gap * num_layers.saturating_sub(1) as f32;
        (w.max(1.0), h.max(1.0))
    } else {
        let w: f32 = rank_w.iter().sum::<f32>()
            + parsed.layer_gap * num_layers.saturating_sub(1) as f32;
        let h = rank_h.iter().copied().fold(0.0f32, f32::max);
        (w.max(1.0), h.max(1.0))
    };

    let mut raw_rects = vec![Rect::new_empty(); n];
    let mut order_of = vec![0usize; n];

    if is_vertical {
        let mut cur_y = 0.0f32;
        for (r, layer) in layers.iter().enumerate() {
            let rw = rank_w[r];
            let rh = rank_h[r];
            let mut cur_x = (total_w - rw) * 0.5;
            for (ord, &u) in layer.iter().enumerate() {
                let (nw, nh) = box_sizes[u];
                let ny = cur_y + (rh - nh) * 0.5;
                raw_rects[u] = Rect::from_xywh(cur_x, ny, nw, nh);
                order_of[u] = ord;
                cur_x += nw + parsed.node_gap;
            }
            cur_y += rh + parsed.layer_gap;
        }
    } else {
        let mut cur_x = 0.0f32;
        for (r, layer) in layers.iter().enumerate() {
            let rw = rank_w[r];
            let rh = rank_h[r];
            let mut cur_y = (total_h - rh) * 0.5;
            for (ord, &u) in layer.iter().enumerate() {
                let (nw, nh) = box_sizes[u];
                let nx = cur_x + (rw - nw) * 0.5;
                raw_rects[u] = Rect::from_xywh(nx, cur_y, nw, nh);
                order_of[u] = ord;
                cur_y += nh + parsed.node_gap;
            }
            cur_x += rw + parsed.layer_gap;
        }
    }

    let margin_x = if rect.width() > 64.0 { 16.0 } else { 0.0 };
    let margin_y = if rect.height() > 64.0 { 16.0 } else { 0.0 };
    let avail_w = (rect.width() - margin_x).max(1.0);
    let avail_h = (rect.height() - margin_y).max(1.0);
    let scale = (avail_w / total_w).min(avail_h / total_h).min(1.0);

    let scaled_w = total_w * scale;
    let scaled_h = total_h * scale;
    let offset_x = rect.left() + (rect.width() - scaled_w) * 0.5;
    let offset_y = rect.top() + (rect.height() - scaled_h) * 0.5;

    let mut node_rects = HashMap::with_capacity(n);
    let mut nodes_out = Vec::with_capacity(n);
    for (i, spec) in parsed.nodes.iter().enumerate() {
        let rr = raw_rects[i];
        let final_rect = Rect::from_xywh(
            offset_x + rr.left() * scale,
            offset_y + rr.top() * scale,
            rr.width() * scale,
            rr.height() * scale,
        );
        node_rects.insert(spec.id.clone(), final_rect);
        nodes_out.push(DiagramNodeLayout {
            id: spec.id.clone(),
            spec: spec.clone(),
            rect: final_rect,
            rank: ranks[i],
            order: order_of[i],
            effective_color: spec.color.clone(),
            waterfall_row: None,
        });
    }

    let occ_keys = assign_edge_occurrence_keys(
        &valid_edges.iter().map(|e| (*e).clone()).collect::<Vec<_>>(),
    );
    let route_dir = if is_vertical {
        DiagramDirection::TB
    } else {
        DiagramDirection::LR
    };
    let mut edges_out = Vec::with_capacity(valid_edges.len());
    for (idx, e) in valid_edges.iter().enumerate() {
        let (u, v) = raw_edges[idx];
        let src_rect = nodes_out[u].rect;
        let dst_rect = nodes_out[v].rect;
        let mut edge_layout = route_edge(
            e,
            src_rect,
            dst_rect,
            route_dir,
            parsed.edge_style,
            scale,
        );
        edge_layout.occurrence_key = occ_keys[idx].clone();
        edges_out.push(edge_layout);
    }

    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: edges_out,
        scale,
        layout_kind: DiagramLayoutKind::Layered,
        groups: Vec::new(),
        lifelines: Vec::new(),
        waterfall_axis: None,
    }
}

// ---------------------------------------------------------------------------
// 2. Stack Layout (OSI 7-Layer Model / Architecture Tiers)
// ---------------------------------------------------------------------------

fn compute_stack_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    _font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let has_groups = !parsed.groups.is_empty();
    let gap = parsed.layer_gap_explicit.unwrap_or(12.0).clamp(4.0, 40.0);

    let pad_x = if rect.width() > 64.0 { 18.0 } else { 4.0 };
    let pad_y = if rect.height() > 64.0 { 16.0 } else { 4.0 };
    let group_rail_w = if has_groups {
        (rect.width() * 0.24).clamp(115.0, 210.0)
    } else {
        0.0
    };

    let avail_w = (rect.width() - pad_x * 2.0 - group_rail_w).max(120.0);
    let bar_w = avail_w.min(920.0);
    let total_content_w = group_rail_w + bar_w;
    let content_left = rect.left() + (rect.width() - total_content_w) * 0.5;
    let bar_x0 = content_left + group_rail_w;

    let avail_h = (rect.height() - pad_y * 2.0).max(40.0);
    let ideal_bar_h = ((avail_h - gap * (n.saturating_sub(1) as f32)) / n as f32).clamp(28.0, 88.0);
    let total_h = ideal_bar_h * n as f32 + gap * (n.saturating_sub(1) as f32);
    let scale = (avail_h / total_h.max(1.0)).min(1.0);
    let bar_h = ideal_bar_h * scale;
    let eff_gap = gap * scale;
    let final_total_h = bar_h * n as f32 + eff_gap * (n.saturating_sub(1) as f32);
    let start_y = rect.top() + (rect.height() - final_total_h) * 0.5;

    let mut id_to_idx = HashMap::with_capacity(n);
    let mut node_rects = HashMap::with_capacity(n);
    let mut nodes_out = Vec::with_capacity(n);

    let order_indices: Vec<usize> = if parsed.direction == DiagramDirection::BT {
        (0..n).rev().collect()
    } else {
        (0..n).collect()
    };

    for (visual_row, &orig_idx) in order_indices.iter().enumerate() {
        let spec = &parsed.nodes[orig_idx];
        let y = start_y + visual_row as f32 * (bar_h + eff_gap);
        let r = Rect::from_xywh(bar_x0, y, bar_w, bar_h);
        id_to_idx.insert(spec.id.as_str(), nodes_out.len());
        node_rects.insert(spec.id.clone(), r);
        nodes_out.push(DiagramNodeLayout {
            id: spec.id.clone(),
            spec: spec.clone(),
            rect: r,
            rank: visual_row,
            order: 0,
            effective_color: spec.color.clone(),
            waterfall_row: None,
        });
    }

    // Group brackets on the left rail.
    let mut groups_out = Vec::new();
    for g in &parsed.groups {
        let mut y_min = f32::INFINITY;
        let mut y_max = f32::NEG_INFINITY;
        for nid in &g.nodes {
            if let Some(r) = node_rects.get(nid) {
                y_min = y_min.min(r.top());
                y_max = y_max.max(r.bottom());
            }
        }
        if y_min.is_finite() && y_max > y_min {
            groups_out.push(DiagramGroupLayout {
                label: g.label.clone(),
                color: g.color.clone(),
                bracket_rect: Rect::from_ltrb(content_left, y_min, bar_x0 - 12.0, y_max),
            });
        }
    }

    // Vertical connector edges along the right inner edge of the stack.
    let mut pair_seen: HashMap<(usize, usize), usize> = HashMap::new();
    let valid_edges: Vec<&DiagramEdgeSpec> = parsed
        .edges
        .iter()
        .filter(|e| id_to_idx.contains_key(e.from.as_str()) && id_to_idx.contains_key(e.to.as_str()))
        .collect();
    let occ_keys = assign_edge_occurrence_keys(
        &valid_edges.iter().map(|e| (*e).clone()).collect::<Vec<_>>(),
    );
    let mut edges_out = Vec::with_capacity(valid_edges.len());

    for (ei, e) in valid_edges.iter().enumerate() {
        let u = id_to_idx[e.from.as_str()];
        let v = id_to_idx[e.to.as_str()];
        let src = nodes_out[u].rect;
        let dst = nodes_out[v].rect;
        let min_uv = u.min(v);
        let max_uv = u.max(v);
        let count = pair_seen.entry((min_uv, max_uv)).or_insert(0);
        let slot = *count;
        *count += 1;

        let going_down = src.center_y() <= dst.center_y();
        let x_lane = src.right() - 28.0 - (slot as f32) * 32.0;
        let (p0, p1) = if going_down {
            (Point::new(x_lane, src.bottom()), Point::new(x_lane, dst.top()))
        } else {
            (Point::new(x_lane, src.top()), Point::new(x_lane, dst.bottom()))
        };
        let points = if (u as isize - v as isize).abs() > 1 {
            let bow = if going_down { 22.0 } else { -22.0 };
            let c1 = Point::new(p0.x + bow, (p0.y + p1.y) * 0.5);
            sample_cubic_bezier(p0, c1, c1, p1, 16)
        } else {
            subdivide_polyline(&[p0, p1], 6)
        };
        let (tip, dir) = edge_tip_and_dir(&points, p0, p1);
        let label_pos = points[points.len() / 2];
        let bounds = points_bounding_rect(&points);
        edges_out.push(DiagramEdgeLayout {
            from: e.from.clone(),
            to: e.to.clone(),
            key: format!("{}->{}", e.from, e.to),
            occurrence_key: occ_keys[ei].clone(),
            label: e.label.clone(),
            dashed: e.dashed,
            color: e.color.clone(),
            points,
            tip,
            dir,
            bounds,
            label_pos,
            label_above: false,
        });
    }

    let box_scale = (bar_h / 68.0).clamp(0.65, 1.0);
    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: edges_out,
        scale: box_scale,
        layout_kind: DiagramLayoutKind::Stack,
        groups: groups_out,
        lifelines: Vec::new(),
        waterfall_axis: None,
    }
}

// ---------------------------------------------------------------------------
// 3. Sequence Diagram Layout (Actors + Lifelines + Chronological Messages)
// ---------------------------------------------------------------------------

fn compute_sequence_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let pad_x = if rect.width() > 64.0 { 20.0 } else { 4.0 };
    let pad_y = if rect.height() > 64.0 { 16.0 } else { 4.0 };
    let avail_w = (rect.width() - pad_x * 2.0).max(100.0);
    let avail_h = (rect.height() - pad_y * 2.0).max(80.0);

    let box_sizes: Vec<(f32, f32)> = parsed
        .nodes
        .iter()
        .map(|s| measure_node_box_scaled(s, font_registry, 0.9, 110.0, 210.0))
        .collect();

    let h_gap = parsed.node_gap.clamp(16.0, 80.0);
    let sum_actor_w: f32 = box_sizes.iter().map(|(w, _)| *w).sum();
    let raw_total_w = sum_actor_w + h_gap * (n.saturating_sub(1) as f32);
    let max_actor_h = box_sizes.iter().map(|(_, h)| *h).fold(54.0f32, f32::max);

    let mut id_to_idx = HashMap::with_capacity(n);
    for (i, node) in parsed.nodes.iter().enumerate() {
        id_to_idx.insert(node.id.as_str(), i);
    }
    let valid_edges: Vec<&DiagramEdgeSpec> = parsed
        .edges
        .iter()
        .filter(|e| id_to_idx.contains_key(e.from.as_str()) && id_to_idx.contains_key(e.to.as_str()))
        .collect();
    let m = valid_edges.len();

    let msg_row_h = parsed.layer_gap_explicit.unwrap_or(58.0).clamp(32.0, 84.0);
    let raw_total_h = max_actor_h + 34.0 + (m.max(1) as f32) * msg_row_h + 24.0;

    let scale = (avail_w / raw_total_w.max(1.0))
        .min(avail_h / raw_total_h.max(1.0))
        .min(1.0);

    // Spread actors cleanly if extra horizontal room exists (capped for readability).
    let eff_total_w = (raw_total_w * scale).max((avail_w * 0.85).min(avail_w));
    let spread_scale = if raw_total_w > 0.0 && raw_total_w * scale < eff_total_w {
        eff_total_w / raw_total_w
    } else {
        scale
    };

    let actor_h = max_actor_h * scale;
    let header_y = rect.top() + pad_y;
    let lifeline_top = header_y + actor_h;
    let lifeline_bottom = (lifeline_top + (34.0 + m.max(1) as f32 * msg_row_h + 16.0) * scale)
        .min(rect.bottom() - pad_y);

    let used_w: f32 = box_sizes.iter().map(|(w, _)| w * scale).sum::<f32>()
        + h_gap * spread_scale * (n.saturating_sub(1) as f32);
    let mut cur_x = rect.left() + (rect.width() - used_w) * 0.5;

    let mut node_rects = HashMap::with_capacity(n);
    let mut nodes_out = Vec::with_capacity(n);
    let mut lifelines = Vec::with_capacity(n);

    for (i, spec) in parsed.nodes.iter().enumerate() {
        let aw = box_sizes[i].0 * scale;
        let ah = box_sizes[i].1 * scale;
        let ay = header_y + (actor_h - ah) * 0.5;
        let r = Rect::from_xywh(cur_x, ay, aw, ah);
        let cx = r.center_x();
        node_rects.insert(spec.id.clone(), r);
        nodes_out.push(DiagramNodeLayout {
            id: spec.id.clone(),
            spec: spec.clone(),
            rect: r,
            rank: 0,
            order: i,
            effective_color: spec.color.clone(),
            waterfall_row: None,
        });
        lifelines.push(DiagramLifeline {
            node_id: spec.id.clone(),
            x: cx,
            y_top: r.bottom(),
            y_bottom: lifeline_bottom,
            color: spec.color.clone(),
        });
        cur_x += aw + h_gap * spread_scale;
    }

    let occ_keys = assign_edge_occurrence_keys(
        &valid_edges.iter().map(|e| (*e).clone()).collect::<Vec<_>>(),
    );
    let msg_span = (lifeline_bottom - lifeline_top - 24.0 * scale).max(20.0);
    let step_y = if m > 0 {
        msg_span / m as f32
    } else {
        msg_span
    };

    let mut edges_out = Vec::with_capacity(m);
    for (ei, e) in valid_edges.iter().enumerate() {
        let u = id_to_idx[e.from.as_str()];
        let v = id_to_idx[e.to.as_str()];
        let x0 = lifelines[u].x;
        let x1 = lifelines[v].x;
        let y = lifeline_top + 24.0 * scale + (ei as f32 + 0.35) * step_y;

        let points = if u == v {
            let loop_w = (46.0 * scale).max(24.0);
            let loop_h = (step_y * 0.45).clamp(16.0, 32.0);
            subdivide_polyline(
                &[
                    Point::new(x0, y),
                    Point::new(x0 + loop_w, y),
                    Point::new(x0 + loop_w, y + loop_h),
                    Point::new(x0, y + loop_h),
                ],
                6,
            )
        } else {
            subdivide_polyline(&[Point::new(x0, y), Point::new(x1, y)], 12)
        };

        let (tip, dir) = edge_tip_and_dir(&points, Point::new(x0, y), Point::new(x1, y));
        let label_pos = if u == v {
            Point::new(x0 + (46.0 * scale).max(24.0) + 10.0, y + (step_y * 0.22))
        } else {
            Point::new((x0 + x1) * 0.5, y)
        };
        let bounds = points_bounding_rect(&points);
        edges_out.push(DiagramEdgeLayout {
            from: e.from.clone(),
            to: e.to.clone(),
            key: format!("{}->{}", e.from, e.to),
            occurrence_key: occ_keys[ei].clone(),
            label: e.label.clone(),
            dashed: e.dashed,
            color: e.color.clone(),
            points,
            tip,
            dir,
            bounds,
            label_pos,
            label_above: u != v,
        });
    }

    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: edges_out,
        scale,
        layout_kind: DiagramLayoutKind::Sequence,
        groups: Vec::new(),
        lifelines,
        waterfall_axis: None,
    }
}

// ---------------------------------------------------------------------------
// 4. Waterfall Layout (HTTP Request Timing / Latency Breakdown)
// ---------------------------------------------------------------------------

fn nice_axis_max(v: f32) -> f32 {
    if v <= 0.0 {
        return 100.0;
    }
    let exp = v.log10().floor();
    let base = 10.0f32.powf(exp);
    let frac = v / base;
    let nice = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * base
}

fn format_waterfall_val(val: f32, unit: &str) -> String {
    if (val - val.round()).abs() < 0.05 {
        format!("{}{}", val.round() as i64, unit)
    } else {
        format!("{:.1}{}", val, unit)
    }
}

fn compute_waterfall_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    _font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let pad_x = if rect.width() > 64.0 { 22.0 } else { 4.0 };
    let pad_y = if rect.height() > 64.0 { 16.0 } else { 4.0 };
    let header_h = 38.0;

    let label_col_w = (rect.width() * 0.28).clamp(140.0, 290.0);
    let badge_reserve = 74.0;
    let track_x0 = rect.left() + pad_x + label_col_w + 14.0;
    let track_x1 = (rect.right() - pad_x - badge_reserve).max(track_x0 + 60.0);
    let track_w = (track_x1 - track_x0).max(1.0);

    // Resolve start/duration per phase.
    let mut cursor_t = 0.0f32;
    let mut spans: Vec<(f32, f32)> = Vec::with_capacity(n);
    let mut max_end = 0.0f32;
    for spec in &parsed.nodes {
        let s = spec.start.unwrap_or(cursor_t).max(0.0);
        let d = spec
            .duration
            .or_else(|| spec.end.map(|e| (e - s).max(0.0)))
            .unwrap_or(10.0)
            .max(0.1);
        cursor_t = s + d;
        max_end = max_end.max(s + d);
        spans.push((s, d));
    }
    let max_val = parsed
        .total_duration
        .unwrap_or_else(|| nice_axis_max(max_end))
        .max(1.0);

    let axis_y = rect.top() + pad_y + header_h;
    let avail_rows_h = (rect.bottom() - pad_y - axis_y - 8.0).max(40.0);
    let row_step = (avail_rows_h / n as f32).clamp(30.0, 86.0);
    let bar_h = (row_step * 0.56).clamp(18.0, 42.0);
    let rows_total_h = row_step * n as f32;
    let rows_top = axis_y + 8.0 + ((avail_rows_h - rows_total_h).max(0.0)) * 0.2;
    let bottom_y = rows_top + rows_total_h;

    let mut node_rects = HashMap::with_capacity(n);
    let mut nodes_out = Vec::with_capacity(n);

    for (i, spec) in parsed.nodes.iter().enumerate() {
        let (s, d) = spans[i];
        let row_y = rows_top + i as f32 * row_step;
        let x0 = track_x0 + (s / max_val).clamp(0.0, 1.0) * track_w;
        let x1 = track_x0 + ((s + d) / max_val).clamp(0.0, 1.0) * track_w;
        let w = (x1 - x0).max(8.0);
        let bar_rect = Rect::from_xywh(x0, row_y + (row_step - bar_h) * 0.5, w, bar_h);
        let label_rect = Rect::from_xywh(rect.left() + pad_x, row_y, label_col_w, row_step);
        let track_rect = Rect::from_xywh(track_x0, row_y, track_w, row_step);
        let display_val = spec
            .value
            .clone()
            .unwrap_or_else(|| format_waterfall_val(d, &parsed.unit));

        node_rects.insert(spec.id.clone(), bar_rect);
        nodes_out.push(DiagramNodeLayout {
            id: spec.id.clone(),
            spec: spec.clone(),
            rect: bar_rect,
            rank: i,
            order: 0,
            effective_color: spec.color.clone(),
            waterfall_row: Some(WaterfallRowMeta {
                label_rect,
                track_rect,
                start_val: s,
                dur_val: d,
                display_val,
            }),
        });
    }

    let scale = (row_step / 58.0).clamp(0.65, 1.0);
    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: Vec::new(),
        scale,
        layout_kind: DiagramLayoutKind::Waterfall,
        groups: Vec::new(),
        lifelines: Vec::new(),
        waterfall_axis: Some(WaterfallAxisMeta {
            track_x0,
            track_x1,
            axis_y,
            bottom_y,
            max_val,
            unit: parsed.unit.clone(),
        }),
    }
}

// ---------------------------------------------------------------------------
// 5. Mindmap Layout (Bilateral Left/Right + Polar Radial)
// ---------------------------------------------------------------------------

fn build_mindmap_spanning_tree(
    parsed: &DiagramAttrs,
) -> (usize, Vec<Vec<usize>>, Vec<Option<usize>>, Vec<usize>) {
    let n = parsed.nodes.len();
    let mut id_to_idx = HashMap::with_capacity(n);
    for (i, node) in parsed.nodes.iter().enumerate() {
        id_to_idx.insert(node.id.as_str(), i);
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for e in &parsed.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        {
            if u != v {
                adj[u].push(v);
                in_deg[v] += 1;
            }
        }
    }

    let root = parsed
        .root
        .as_deref()
        .and_then(|id| id_to_idx.get(id).copied())
        .or_else(|| in_deg.iter().position(|&d| d == 0))
        .unwrap_or(0);

    let mut children = vec![Vec::new(); n];
    let mut parent: Vec<Option<usize>> = vec![None; n];
    let mut depth = vec![0usize; n];
    let mut visited = vec![false; n];
    let mut q = VecDeque::new();
    visited[root] = true;
    q.push_back(root);

    while let Some(u) = q.pop_front() {
        for &v in &adj[u] {
            if !visited[v] {
                visited[v] = true;
                parent[v] = Some(u);
                depth[v] = depth[u] + 1;
                children[u].push(v);
                q.push_back(v);
            }
        }
    }

    // Attach any disconnected nodes directly to root so nothing is dropped or overlaps.
    for i in 0..n {
        if !visited[i] {
            visited[i] = true;
            parent[i] = Some(root);
            depth[i] = 1;
            children[root].push(i);
        }
    }

    (root, children, parent, depth)
}

fn assign_branch_colors(
    root: usize,
    children: &[Vec<usize>],
    parsed: &DiagramAttrs,
) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = parsed.nodes.iter().map(|n| n.color.clone()).collect();
    fn prop(
        u: usize,
        inherited: Option<&String>,
        children: &[Vec<usize>],
        out: &mut [Option<String>],
    ) {
        if out[u].is_none() {
            out[u] = inherited.cloned();
        }
        let next = out[u].clone();
        for &c in &children[u] {
            prop(c, next.as_ref(), children, out);
        }
    }
    for &branch in &children[root] {
        prop(branch, None, children, &mut out);
    }
    out
}

fn compute_bilateral_mindmap_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let (root, children, parent, depth) = build_mindmap_spanning_tree(parsed);
    let colors = assign_branch_colors(root, &children, parsed);

    let box_sizes: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let fs = if i == root { 1.15 } else if depth[i] == 1 { 1.0 } else { 0.92 };
            measure_node_box_scaled(&parsed.nodes[i], font_registry, fs, 124.0, 260.0)
        })
        .collect();

    let v_gap = parsed.node_gap.clamp(16.0, 56.0);
    let h_gap = parsed.layer_gap.clamp(48.0, 120.0);

    fn subtree_h(
        u: usize,
        children: &[Vec<usize>],
        box_sizes: &[(f32, f32)],
        v_gap: f32,
        memo: &mut [f32],
    ) -> f32 {
        if children[u].is_empty() {
            memo[u] = box_sizes[u].1;
            return memo[u];
        }
        let sum: f32 = children[u]
            .iter()
            .map(|&c| subtree_h(c, children, box_sizes, v_gap, memo))
            .sum::<f32>()
            + v_gap * (children[u].len().saturating_sub(1) as f32);
        memo[u] = box_sizes[u].1.max(sum);
        memo[u]
    }

    let mut sub_h = vec![0.0f32; n];
    for &c in &children[root] {
        subtree_h(c, &children, &box_sizes, v_gap, &mut sub_h);
    }

    // Split root's direct children evenly between Right and Left sides.
    let mut right_branches = Vec::new();
    let mut left_branches = Vec::new();
    for (idx, &c) in children[root].iter().enumerate() {
        if idx % 2 == 0 {
            right_branches.push(c);
        } else {
            left_branches.push(c);
        }
    }

    let mut raw_rects = vec![Rect::new_empty(); n];
    let (rw, rh) = box_sizes[root];
    raw_rects[root] = Rect::from_xywh(-rw * 0.5, -rh * 0.5, rw, rh);

    fn place_side(
        u: usize,
        dir_sign: f32, // +1.0 for right, -1.0 for left
        edge_x: f32,
        cy: f32,
        children: &[Vec<usize>],
        box_sizes: &[(f32, f32)],
        sub_h: &[f32],
        v_gap: f32,
        h_gap: f32,
        raw_rects: &mut [Rect],
    ) {
        let (nw, nh) = box_sizes[u];
        let x = if dir_sign > 0.0 { edge_x } else { edge_x - nw };
        raw_rects[u] = Rect::from_xywh(x, cy - nh * 0.5, nw, nh);
        if children[u].is_empty() {
            return;
        }
        let total_ch: f32 = children[u].iter().map(|&c| sub_h[c]).sum::<f32>()
            + v_gap * (children[u].len().saturating_sub(1) as f32);
        let mut cur_y = cy - total_ch * 0.5;
        let next_edge_x = if dir_sign > 0.0 {
            x + nw + h_gap
        } else {
            x - h_gap
        };
        for &c in &children[u] {
            let c_cy = cur_y + sub_h[c] * 0.5;
            place_side(
                c,
                dir_sign,
                next_edge_x,
                c_cy,
                children,
                box_sizes,
                sub_h,
                v_gap,
                h_gap,
                raw_rects,
            );
            cur_y += sub_h[c] + v_gap;
        }
    }

    let right_total_h: f32 = right_branches.iter().map(|&c| sub_h[c]).sum::<f32>()
        + v_gap * (right_branches.len().saturating_sub(1) as f32);
    let mut ry = -right_total_h * 0.5;
    for &c in &right_branches {
        place_side(
            c,
            1.0,
            rw * 0.5 + h_gap,
            ry + sub_h[c] * 0.5,
            &children,
            &box_sizes,
            &sub_h,
            v_gap,
            h_gap,
            &mut raw_rects,
        );
        ry += sub_h[c] + v_gap;
    }

    let left_total_h: f32 = left_branches.iter().map(|&c| sub_h[c]).sum::<f32>()
        + v_gap * (left_branches.len().saturating_sub(1) as f32);
    let mut ly = -left_total_h * 0.5;
    for &c in &left_branches {
        place_side(
            c,
            -1.0,
            -rw * 0.5 - h_gap,
            ly + sub_h[c] * 0.5,
            &children,
            &box_sizes,
            &sub_h,
            v_gap,
            h_gap,
            &mut raw_rects,
        );
        ly += sub_h[c] + v_gap;
    }

    finalize_freeform_mindmap_layout(
        parsed,
        rect,
        &raw_rects,
        &depth,
        &parent,
        &colors,
        DiagramLayoutKind::Mindmap,
    )
}

fn compute_radial_mindmap_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let (root, children, parent, depth) = build_mindmap_spanning_tree(parsed);
    let colors = assign_branch_colors(root, &children, parsed);

    let box_sizes: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let fs = if i == root { 1.15 } else if depth[i] == 1 { 1.0 } else { 0.90 };
            measure_node_box_scaled(&parsed.nodes[i], font_registry, fs, 120.0, 240.0)
        })
        .collect();

    fn leaf_count(u: usize, children: &[Vec<usize>], memo: &mut [usize]) -> usize {
        if children[u].is_empty() {
            memo[u] = 1;
            return 1;
        }
        let s: usize = children[u].iter().map(|&c| leaf_count(c, children, memo)).sum();
        memo[u] = s.max(1);
        memo[u]
    }
    let mut leaves = vec![1usize; n];
    leaf_count(root, &children, &mut leaves);

    let mut raw_rects = vec![Rect::new_empty(); n];
    let (rw, rh) = box_sizes[root];
    raw_rects[root] = Rect::from_xywh(-rw * 0.5, -rh * 0.5, rw, rh);

    let ring_1 = (rw * 0.5 + 110.0 + parsed.layer_gap.clamp(48.0, 120.0) * 0.4).max(175.0);
    let ring_step = (135.0 + parsed.layer_gap.clamp(48.0, 120.0) * 0.25).max(150.0);
    fn place_radial(
        u: usize,
        a0: f32,
        a1: f32,
        ring_1: f32,
        ring_step: f32,
        children: &[Vec<usize>],
        leaves: &[usize],
        box_sizes: &[(f32, f32)],
        depth: &[usize],
        raw_rects: &mut [Rect],
    ) {
        let total_l = leaves[u].max(1) as f32;
        let mut cur_a = a0;
        for &c in &children[u] {
            let span = (a1 - a0) * (leaves[c] as f32 / total_l);
            let mid_a = cur_a + span * 0.5;
            let d = depth[c].max(1) as f32;
            let r = ring_1 + (d - 1.0) * ring_step;
            let cx = mid_a.cos() * r;
            let cy = mid_a.sin() * r;
            let (nw, nh) = box_sizes[c];
            raw_rects[c] = Rect::from_xywh(cx - nw * 0.5, cy - nh * 0.5, nw, nh);
            if !children[c].is_empty() {
                place_radial(
                    c,
                    cur_a,
                    cur_a + span,
                    ring_1,
                    ring_step,
                    children,
                    leaves,
                    box_sizes,
                    depth,
                    raw_rects,
                );
            }
            cur_a += span;
        }
    }

    place_radial(
        root,
        -std::f32::consts::FRAC_PI_2,
        -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU,
        ring_1,
        ring_step,
        &children,
        &leaves,
        &box_sizes,
        &depth,
        &mut raw_rects,
    );

    finalize_freeform_mindmap_layout(
        parsed,
        rect,
        &raw_rects,
        &depth,
        &parent,
        &colors,
        DiagramLayoutKind::Radial,
    )
}

fn finalize_freeform_mindmap_layout(
    parsed: &DiagramAttrs,
    rect: Rect,
    raw_rects: &[Rect],
    depth: &[usize],
    _parent: &[Option<usize>],
    colors: &[Option<String>],
    kind: DiagramLayoutKind,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for r in raw_rects {
        min_x = min_x.min(r.left());
        min_y = min_y.min(r.top());
        max_x = max_x.max(r.right());
        max_y = max_y.max(r.bottom());
    }
    let total_w = (max_x - min_x).max(1.0);
    let total_h = (max_y - min_y).max(1.0);

    let margin_x = if rect.width() > 64.0 { 24.0 } else { 0.0 };
    let margin_y = if rect.height() > 64.0 { 20.0 } else { 0.0 };
    let avail_w = (rect.width() - margin_x).max(1.0);
    let avail_h = (rect.height() - margin_y).max(1.0);
    let scale = (avail_w / total_w).min(avail_h / total_h).min(1.0);

    let offset_x = rect.left() + (rect.width() - total_w * scale) * 0.5 - min_x * scale;
    let offset_y = rect.top() + (rect.height() - total_h * scale) * 0.5 - min_y * scale;

    let mut id_to_idx = HashMap::with_capacity(n);
    let mut node_rects = HashMap::with_capacity(n);
    let mut nodes_out = Vec::with_capacity(n);

    for (i, spec) in parsed.nodes.iter().enumerate() {
        let rr = raw_rects[i];
        let final_rect = Rect::from_xywh(
            offset_x + rr.left() * scale,
            offset_y + rr.top() * scale,
            rr.width() * scale,
            rr.height() * scale,
        );
        id_to_idx.insert(spec.id.as_str(), i);
        node_rects.insert(spec.id.clone(), final_rect);
        nodes_out.push(DiagramNodeLayout {
            id: spec.id.clone(),
            spec: spec.clone(),
            rect: final_rect,
            rank: depth[i],
            order: i,
            effective_color: colors[i].clone(),
            waterfall_row: None,
        });
    }

    let valid_edges: Vec<&DiagramEdgeSpec> = parsed
        .edges
        .iter()
        .filter(|e| id_to_idx.contains_key(e.from.as_str()) && id_to_idx.contains_key(e.to.as_str()))
        .collect();
    let occ_keys = assign_edge_occurrence_keys(
        &valid_edges.iter().map(|e| (*e).clone()).collect::<Vec<_>>(),
    );
    let mut edges_out = Vec::with_capacity(valid_edges.len());

    for (ei, e) in valid_edges.iter().enumerate() {
        let u = id_to_idx[e.from.as_str()];
        let v = id_to_idx[e.to.as_str()];
        let src = nodes_out[u].rect;
        let dst = nodes_out[v].rect;
        let dx = dst.center_x() - src.center_x();
        let dy = dst.center_y() - src.center_y();

        let (p0, p1, horizontal) = if kind == DiagramLayoutKind::Radial && dx.abs() < dy.abs() * 0.7 {
            if dy >= 0.0 {
                (
                    Point::new(src.center_x(), src.bottom()),
                    Point::new(dst.center_x(), dst.top()),
                    false,
                )
            } else {
                (
                    Point::new(src.center_x(), src.top()),
                    Point::new(dst.center_x(), dst.bottom()),
                    false,
                )
            }
        } else if dx >= 0.0 {
            (
                Point::new(src.right(), src.center_y()),
                Point::new(dst.left(), dst.center_y()),
                true,
            )
        } else {
            (
                Point::new(src.left(), src.center_y()),
                Point::new(dst.right(), dst.center_y()),
                true,
            )
        };

        let points = match parsed.edge_style {
            DiagramEdgeStyle::Straight => subdivide_polyline(&[p0, p1], 12),
            DiagramEdgeStyle::Orthogonal => {
                if horizontal {
                    let mx = (p0.x + p1.x) * 0.5;
                    subdivide_polyline(&[p0, Point::new(mx, p0.y), Point::new(mx, p1.y), p1], 8)
                } else {
                    let my = (p0.y + p1.y) * 0.5;
                    subdivide_polyline(&[p0, Point::new(p0.x, my), Point::new(p1.x, my), p1], 8)
                }
            }
            DiagramEdgeStyle::Curved => {
                let (c1, c2) = if horizontal {
                    let hx = ((p1.x - p0.x).abs() * 0.5).max(20.0 * scale);
                    let sx = if p1.x >= p0.x { 1.0 } else { -1.0 };
                    (Point::new(p0.x + sx * hx, p0.y), Point::new(p1.x - sx * hx, p1.y))
                } else {
                    let hy = ((p1.y - p0.y).abs() * 0.5).max(20.0 * scale);
                    let sy = if p1.y >= p0.y { 1.0 } else { -1.0 };
                    (Point::new(p0.x, p0.y + sy * hy), Point::new(p1.x, p1.y - sy * hy))
                };
                sample_cubic_bezier(p0, c1, c2, p1, 24)
            }
        };

        let (tip, dir) = edge_tip_and_dir(&points, p0, p1);
        let label_pos = points[points.len() / 2];
        let bounds = points_bounding_rect(&points);
        let inherited_col = e.color.clone().or_else(|| colors[v].clone());

        edges_out.push(DiagramEdgeLayout {
            from: e.from.clone(),
            to: e.to.clone(),
            key: format!("{}->{}", e.from, e.to),
            occurrence_key: occ_keys[ei].clone(),
            label: e.label.clone(),
            dashed: e.dashed,
            color: inherited_col,
            points,
            tip,
            dir,
            bounds,
            label_pos,
            label_above: false,
        });
    }

    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: edges_out,
        scale,
        layout_kind: kind,
        groups: Vec::new(),
        lifelines: Vec::new(),
        waterfall_axis: None,
    }
}

// ---------------------------------------------------------------------------
// Edge Geometry Helpers
// ---------------------------------------------------------------------------

fn route_edge(
    spec: &DiagramEdgeSpec,
    src: Rect,
    dst: Rect,
    direction: DiagramDirection,
    edge_style: DiagramEdgeStyle,
    scale: f32,
) -> DiagramEdgeLayout {
    let key = format!("{}->{}", spec.from, spec.to);

    let (p0, p1, is_back, same_rank) = match direction {
        DiagramDirection::TB | DiagramDirection::BT => {
            let cy0 = src.center_y();
            let cy1 = dst.center_y();
            if (cy0 - cy1).abs() < 1.0 {
                if src.center_x() <= dst.center_x() {
                    (
                        Point::new(src.right(), src.center_y()),
                        Point::new(dst.left(), dst.center_y()),
                        false,
                        true,
                    )
                } else {
                    (
                        Point::new(src.left(), src.center_y()),
                        Point::new(dst.right(), dst.center_y()),
                        false,
                        true,
                    )
                }
            } else if cy0 < cy1 {
                (
                    Point::new(src.center_x(), src.bottom()),
                    Point::new(dst.center_x(), dst.top()),
                    false,
                    false,
                )
            } else {
                (
                    Point::new(src.right(), src.center_y()),
                    Point::new(dst.right(), dst.center_y()),
                    true,
                    false,
                )
            }
        }
        _ => {
            let cx0 = src.center_x();
            let cx1 = dst.center_x();
            if (cx0 - cx1).abs() < 1.0 {
                if src.center_y() <= dst.center_y() {
                    (
                        Point::new(src.center_x(), src.bottom()),
                        Point::new(dst.center_x(), dst.top()),
                        false,
                        true,
                    )
                } else {
                    (
                        Point::new(src.center_x(), src.top()),
                        Point::new(dst.center_x(), dst.bottom()),
                        false,
                        true,
                    )
                }
            } else if cx0 < cx1 {
                (
                    Point::new(src.right(), src.center_y()),
                    Point::new(dst.left(), dst.center_y()),
                    false,
                    false,
                )
            } else {
                (
                    Point::new(src.center_x(), src.bottom()),
                    Point::new(dst.center_x(), dst.bottom()),
                    true,
                    false,
                )
            }
        }
    };

    let points = match edge_style {
        DiagramEdgeStyle::Straight if !is_back => subdivide_polyline(&[p0, p1], 16),
        DiagramEdgeStyle::Orthogonal => {
            let waypoints = if is_back {
                let bow = (36.0 * scale).max(16.0);
                match direction {
                    DiagramDirection::TB | DiagramDirection::BT => {
                        let x_right = p0.x.max(p1.x) + bow;
                        vec![p0, Point::new(x_right, p0.y), Point::new(x_right, p1.y), p1]
                    }
                    _ => {
                        let y_bot = p0.y.max(p1.y) + bow;
                        vec![p0, Point::new(p0.x, y_bot), Point::new(p1.x, y_bot), p1]
                    }
                }
            } else if same_rank {
                vec![p0, p1]
            } else {
                match direction {
                    DiagramDirection::TB | DiagramDirection::BT => {
                        let my = (p0.y + p1.y) * 0.5;
                        vec![p0, Point::new(p0.x, my), Point::new(p1.x, my), p1]
                    }
                    _ => {
                        let mx = (p0.x + p1.x) * 0.5;
                        vec![p0, Point::new(mx, p0.y), Point::new(mx, p1.y), p1]
                    }
                }
            };
            subdivide_polyline(&waypoints, 8)
        }
        DiagramEdgeStyle::Curved | DiagramEdgeStyle::Straight => {
            let (c1, c2) = if is_back {
                let bow = (52.0 * scale).max(20.0);
                match direction {
                    DiagramDirection::TB | DiagramDirection::BT => {
                        (Point::new(p0.x + bow, p0.y), Point::new(p1.x + bow, p1.y))
                    }
                    _ => (Point::new(p0.x, p0.y + bow), Point::new(p1.x, p1.y + bow)),
                }
            } else if same_rank {
                let dx = p1.x - p0.x;
                let dy = p1.y - p0.y;
                (
                    Point::new(p0.x + dx * 0.35, p0.y + dy * 0.35),
                    Point::new(p0.x + dx * 0.65, p0.y + dy * 0.65),
                )
            } else {
                match direction {
                    DiagramDirection::TB | DiagramDirection::BT => {
                        let handle = ((p1.y - p0.y).abs() * 0.5).max(24.0 * scale);
                        (Point::new(p0.x, p0.y + handle), Point::new(p1.x, p1.y - handle))
                    }
                    _ => {
                        let handle = ((p1.x - p0.x).abs() * 0.5).max(24.0 * scale);
                        (Point::new(p0.x + handle, p0.y), Point::new(p1.x - handle, p1.y))
                    }
                }
            };
            sample_cubic_bezier(p0, c1, c2, p1, 24)
        }
    };

    let (tip, dir) = edge_tip_and_dir(&points, p0, p1);
    let label_pos = points[points.len() / 2];
    let bounds = points_bounding_rect(&points);

    DiagramEdgeLayout {
        from: spec.from.clone(),
        to: spec.to.clone(),
        key: key.clone(),
        occurrence_key: key,
        label: spec.label.clone(),
        dashed: spec.dashed,
        color: spec.color.clone(),
        points,
        tip,
        dir,
        bounds,
        label_pos,
        label_above: false,
    }
}

fn sample_cubic_bezier(
    p0: Point,
    c1: Point,
    c2: Point,
    p1: Point,
    steps: usize,
) -> Vec<Point> {
    let n = steps.max(4);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let t2 = t * t;
        let x = mt2 * mt * p0.x + 3.0 * mt2 * t * c1.x + 3.0 * mt * t2 * c2.x + t2 * t * p1.x;
        let y = mt2 * mt * p0.y + 3.0 * mt2 * t * c1.y + 3.0 * mt * t2 * c2.y + t2 * t * p1.y;
        pts.push(Point::new(x, y));
    }
    pts
}

fn subdivide_polyline(waypoints: &[Point], seg_steps: usize) -> Vec<Point> {
    if waypoints.len() < 2 {
        return waypoints.to_vec();
    }
    let mut pts = Vec::new();
    for w in waypoints.windows(2) {
        let a = w[0];
        let b = w[1];
        for i in 0..seg_steps {
            let t = i as f32 / seg_steps as f32;
            pts.push(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    pts.push(*waypoints.last().unwrap());
    pts
}

fn edge_tip_and_dir(
    points: &[Point],
    fallback_from: Point,
    fallback_to: Point,
) -> (Point, (f32, f32)) {
    let tip = *points.last().unwrap_or(&fallback_to);
    for w in points.windows(2).rev() {
        let dx = w[1].x - w[0].x;
        let dy = w[1].y - w[0].y;
        let len = dx.hypot(dy);
        if len > 1e-4 {
            return (tip, (dx / len, dy / len));
        }
    }
    let dx = fallback_to.x - fallback_from.x;
    let dy = fallback_to.y - fallback_from.y;
    let len = dx.hypot(dy);
    if len > 1e-4 {
        (tip, (dx / len, dy / len))
    } else {
        (tip, (1.0, 0.0))
    }
}

fn points_bounding_rect(points: &[Point]) -> Rect {
    if points.is_empty() {
        return Rect::from_xywh(0.0, 0.0, 8.0, 8.0);
    }
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if x1 - x0 < 8.0 {
        let cx = (x0 + x1) * 0.5;
        x0 = cx - 4.0;
        x1 = cx + 4.0;
    }
    if y1 - y0 < 8.0 {
        let cy = (y0 + y1) * 0.5;
        y0 = cy - 4.0;
        y1 = cy + 4.0;
    }
    Rect::from_ltrb(x0, y0, x1, y1)
}

// ---------------------------------------------------------------------------
// Step Timing & Animation Evaluation
// ---------------------------------------------------------------------------

struct StepTimingState {
    gated_by_reveal: bool,
    reveal_at: HashMap<String, f64>,
    highlighted: HashSet<String>,
}

fn resolve_step_local_time(
    step_idx: usize,
    raw_at: Option<&serde_json::Value>,
    resolved_attr_times: &HashMap<String, f64>,
    node_start: f64,
) -> f64 {
    if let Some(&scene_secs) = resolved_attr_times.get(&format!("steps.{step_idx}.at")) {
        return (scene_secs - node_start).max(0.0);
    }
    match raw_at {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0).max(0.0),
        Some(serde_json::Value::String(s)) => {
            (j2v_animation::parse_time_secs(s, 30.0) as f64).max(0.0)
        }
        _ => 0.0,
    }
}

fn evaluate_step_timing(
    steps: &[DiagramStepSpec],
    resolved_attr_times: &HashMap<String, f64>,
    node_start: f64,
    local_time: f64,
) -> StepTimingState {
    if steps.is_empty() {
        return StepTimingState {
            gated_by_reveal: false,
            reveal_at: HashMap::new(),
            highlighted: HashSet::new(),
        };
    }

    let mut gated_by_reveal = false;
    let mut reveal_at: HashMap<String, f64> = HashMap::new();
    let mut latest_active_highlight: Option<(f64, usize, &[String])> = None;

    for (i, step) in steps.iter().enumerate() {
        let t = resolve_step_local_time(i, step.at.as_ref(), resolved_attr_times, node_start);
        if !step.reveal.is_empty() {
            gated_by_reveal = true;
            for tok in &step.reveal {
                reveal_at
                    .entry(tok.clone())
                    .and_modify(|prev| {
                        if t < *prev {
                            *prev = t;
                        }
                    })
                    .or_insert(t);
            }
        }
        if local_time + 1e-9 >= t {
            let replace = match latest_active_highlight {
                None => true,
                Some((prev_t, prev_i, _)) => t > prev_t || ((t - prev_t).abs() < 1e-9 && i > prev_i),
            };
            if replace {
                latest_active_highlight = Some((t, i, step.highlight.as_slice()));
            }
        }
    }

    let highlighted = latest_active_highlight
        .map(|(_, _, list)| list.iter().cloned().collect())
        .unwrap_or_default();

    StepTimingState {
        gated_by_reveal,
        reveal_at,
        highlighted,
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn item_reveal_progress(
    key: &str,
    timing: &StepTimingState,
    local_time: f64,
    anim_duration: f64,
) -> (bool, f32) {
    if !timing.gated_by_reveal {
        return (true, 1.0);
    }
    let Some(&start_t) = timing.reveal_at.get(key) else {
        return (false, 0.0);
    };
    if local_time < start_t {
        return (false, 0.0);
    }
    if anim_duration <= 0.0 {
        return (true, 1.0);
    }
    let raw = ((local_time - start_t) / anim_duration).clamp(0.0, 1.0) as f32;
    (true, ease_out_cubic(raw))
}

fn edge_reveal_progress(
    edge: &DiagramEdgeLayout,
    timing: &StepTimingState,
    local_time: f64,
    anim_duration: f64,
) -> (bool, f32) {
    if !timing.gated_by_reveal {
        return (true, 1.0);
    }
    let start_t = match (
        timing.reveal_at.get(&edge.occurrence_key).copied(),
        timing.reveal_at.get(&edge.key).copied(),
    ) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => return (false, 0.0),
    };
    if local_time < start_t {
        return (false, 0.0);
    }
    if anim_duration <= 0.0 {
        return (true, 1.0);
    }
    let raw = ((local_time - start_t) / anim_duration).clamp(0.0, 1.0) as f32;
    (true, ease_out_cubic(raw))
}

fn edge_is_highlighted(edge: &DiagramEdgeLayout, timing: &StepTimingState) -> bool {
    timing.highlighted.contains(&edge.occurrence_key) || timing.highlighted.contains(&edge.key)
}

// ---------------------------------------------------------------------------
// Skia Rendering
// ---------------------------------------------------------------------------

fn parse_color_hex_or_css(raw: Option<&str>, fallback: Color4f) -> Color4f {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback;
    };
    J2vColor::parse(s)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(fallback)
}

fn color4f_to_hex(c: Color4f) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[allow(clippy::too_many_arguments)]
pub fn render_diagram_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&ParagraphCache>,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let parsed = parse_diagram_attrs(attrs);
    if parsed.nodes.is_empty() {
        return;
    }

    let layout = compute_diagram_layout(attrs, rect, font_registry);
    let timing = evaluate_step_timing(
        &parsed.steps,
        &active_state.node.resolved_attr_times,
        active_state.node.resolved_start,
        active_state.local_time,
    );

    // Waterfall has its own axis + phase bar renderer.
    if layout.layout_kind == DiagramLayoutKind::Waterfall {
        render_waterfall(
            canvas,
            &layout,
            &timing,
            active_state.local_time,
            font_registry,
            svg_cache,
            paragraph_cache,
        );
        return;
    }

    // Sequence lifelines sit underneath actor headers & message arrows.
    if !layout.lifelines.is_empty() {
        for ll in &layout.lifelines {
            let (visible, eased) =
                item_reveal_progress(&ll.node_id, &timing, active_state.local_time, 0.35);
            if !visible || eased <= 0.001 {
                continue;
            }
            let mut col = parse_color_hex_or_css(
                ll.color.as_deref(),
                Color4f::new(0.45, 0.53, 0.65, 0.45),
            );
            col.a = 0.42 * eased;
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width((1.8 * layout.scale).max(1.0));
            paint.set_color4f(col, None);
            if let Some(pe) = PathEffect::dash(&[6.0, 6.0], 0.0) {
                paint.set_path_effect(pe);
            }
            canvas.draw_line((ll.x, ll.y_top), (ll.x, ll.y_bottom), &paint);
        }
    }

    // Stack group brackets on the left rail.
    for (gi, g) in layout.groups.iter().enumerate() {
        paint_stack_group_bracket(canvas, g, gi, layout.scale, font_registry, paragraph_cache);
    }

    // Edges underneath nodes (except in sequence/stack where arrows sit on top of tracks/bars).
    let edges_on_top = matches!(
        layout.layout_kind,
        DiagramLayoutKind::Sequence | DiagramLayoutKind::Stack
    );
    if !edges_on_top {
        for edge in &layout.edges {
            let (visible, eased) =
                edge_reveal_progress(edge, &timing, active_state.local_time, 0.45);
            if !visible || eased <= 0.001 {
                continue;
            }
            let is_hl = edge_is_highlighted(edge, &timing);
            paint_diagram_edge(
                canvas,
                edge,
                eased,
                is_hl,
                layout.scale,
                font_registry,
                paragraph_cache,
            );
        }
    }

    // Nodes
    for (ni, node_layout) in layout.nodes.iter().enumerate() {
        let (visible, eased) =
            item_reveal_progress(&node_layout.id, &timing, active_state.local_time, 0.35);
        if !visible || eased <= 0.001 {
            continue;
        }
        let is_hl = timing.highlighted.contains(&node_layout.id);
        let scale_anim = 0.88 + 0.12 * eased;
        let opacity = eased;

        canvas.save();
        let cx = node_layout.rect.center_x();
        let cy = node_layout.rect.center_y();
        if (scale_anim - 1.0).abs() > 1e-4 {
            canvas.translate((cx, cy));
            canvas.scale((scale_anim, scale_anim));
            canvas.translate((-cx, -cy));
        }

        if layout.layout_kind == DiagramLayoutKind::Stack {
            paint_stack_bar(
                canvas,
                node_layout,
                parsed.theme,
                opacity,
                is_hl,
                layout.scale,
                ni,
                font_registry,
                svg_cache,
                paragraph_cache,
            );
        } else {
            paint_diagram_box(
                canvas,
                node_layout,
                parsed.theme,
                opacity,
                is_hl,
                layout.scale,
                font_registry,
                svg_cache,
                paragraph_cache,
            );
        }
        canvas.restore();
    }

    if edges_on_top {
        for edge in &layout.edges {
            let (visible, eased) =
                edge_reveal_progress(edge, &timing, active_state.local_time, 0.45);
            if !visible || eased <= 0.001 {
                continue;
            }
            let is_hl = edge_is_highlighted(edge, &timing);
            paint_diagram_edge(
                canvas,
                edge,
                eased,
                is_hl,
                layout.scale,
                font_registry,
                paragraph_cache,
            );
        }
    }
}

fn paint_stack_group_bracket(
    canvas: &Canvas,
    group: &DiagramGroupLayout,
    index: usize,
    scale: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let br = group.bracket_rect;
    let col = parse_color_hex_or_css(
        group.color.as_deref(),
        Color4f::new(0.38, 0.65, 0.98, 0.9),
    );

    let bx = br.right();
    let tick = (10.0 * scale).max(6.0);
    let mut pb = PathBuilder::new();
    pb.move_to(Point::new(bx + tick, br.top() + 4.0));
    pb.line_to(Point::new(bx, br.top() + 4.0));
    pb.line_to(Point::new(bx, br.bottom() - 4.0));
    pb.line_to(Point::new(bx + tick, br.bottom() - 4.0));

    let mut stroke = Paint::default();
    stroke.set_anti_alias(true);
    stroke.set_style(PaintStyle::Stroke);
    stroke.set_stroke_width((2.0 * scale).max(1.2));
    stroke.set_stroke_cap(skia_safe::paint::Cap::Round);
    stroke.set_stroke_join(skia_safe::paint::Join::Round);
    stroke.set_color4f(col, None);
    canvas.draw_path(&pb.detach(), &stroke);

    if !group.label.is_empty() {
        let max_w = (br.width() - 12.0).max(60.0);
        let params = TextRenderParams {
            text: &group.label,
            font_family: "Google Sans",
            font_size: (14.0 * scale).clamp(10.0, 16.0),
            font_weight: 700,
            color: col,
            text_align: skia_safe::textlayout::TextAlign::Right,
            ..Default::default()
        };
        let para = create_paragraph(&params, font_registry, max_w);
        let th = para.height();
        let tx = br.right() - max_w - 10.0;
        let ty = br.center_y() - th * 0.5;
        render_cached_paragraph_or_create(
            canvas,
            Point::new(tx, ty),
            &format!("diagram:group:{index}"),
            &params,
            font_registry,
            max_w,
            paragraph_cache,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_stack_bar(
    canvas: &Canvas,
    node: &DiagramNodeLayout,
    theme: DiagramTheme,
    opacity: f32,
    highlighted: bool,
    scale: f32,
    _idx: usize,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let r = node.rect;
    let accent = parse_color_hex_or_css(
        node.effective_color.as_deref().or(node.spec.color.as_deref()),
        Color4f::new(0.23, 0.51, 0.96, 1.0),
    );
    let corner = match theme {
        DiagramTheme::Pill => r.height() * 0.5,
        DiagramTheme::Minimal => (8.0 * scale).min(r.height() * 0.45),
        DiagramTheme::Card => (12.0 * scale).min(r.height() * 0.45),
    };
    let rrect = RRect::new_rect_xy(r, corner, corner);

    if highlighted {
        let outset = (3.5 * scale).max(2.0);
        let glow_rect = Rect::from_ltrb(
            r.left() - outset,
            r.top() - outset,
            r.right() + outset,
            r.bottom() + outset,
        );
        let glow_rr = RRect::new_rect_xy(glow_rect, corner + outset, corner + outset);
        let mut gp = Paint::default();
        gp.set_anti_alias(true);
        gp.set_style(PaintStyle::Stroke);
        gp.set_stroke_width((2.8 * scale).max(1.5));
        let mut gc = accent;
        gc.a *= 0.88 * opacity;
        gp.set_color4f(gc, None);
        canvas.draw_rrect(glow_rr, &gp);
    }

    let fill_col = match theme {
        DiagramTheme::Card => Color4f::new(
            0.10 + accent.r * (if highlighted { 0.16 } else { 0.08 }),
            0.13 + accent.g * (if highlighted { 0.16 } else { 0.08 }),
            0.20 + accent.b * (if highlighted { 0.16 } else { 0.08 }),
            0.94 * opacity,
        ),
        DiagramTheme::Minimal => Color4f::new(
            0.09,
            0.12,
            0.18,
            (if highlighted { 0.78 } else { 0.40 }) * opacity,
        ),
        DiagramTheme::Pill => Color4f::new(
            accent.r,
            accent.g,
            accent.b,
            (if highlighted { 0.34 } else { 0.22 }) * opacity,
        ),
    };
    let mut fp = Paint::default();
    fp.set_anti_alias(true);
    fp.set_style(PaintStyle::Fill);
    fp.set_color4f(fill_col, None);
    canvas.draw_rrect(rrect, &fp);

    let mut bp = Paint::default();
    bp.set_anti_alias(true);
    bp.set_style(PaintStyle::Stroke);
    bp.set_stroke_width(((if highlighted { 2.4 } else { 1.4 }) * scale).max(1.0));
    let mut bc = accent;
    bc.a *= (if highlighted { 1.0 } else { 0.75 }) * opacity;
    bp.set_color4f(bc, None);
    canvas.draw_rrect(rrect, &bp);

    let mut cursor_x = r.left() + 16.0 * scale;
    let right_x = r.right() - 16.0 * scale;

    // Optional badge pill (e.g. "L7")
    if let Some(ref badge) = node.spec.badge {
        let b_params = TextRenderParams {
            text: badge,
            font_family: "Google Sans",
            font_size: (13.0 * scale).clamp(9.5, 15.0),
            font_weight: 700,
            color: Color4f::new(accent.r, accent.g, accent.b, opacity),
            ..Default::default()
        };
        let b_para = create_paragraph(&b_params, font_registry, 120.0);
        let bw = b_para.max_intrinsic_width().ceil() + 16.0 * scale;
        let bh = (b_para.height().ceil() + 8.0 * scale).min(r.height() - 8.0);
        let br = Rect::from_xywh(cursor_x, r.center_y() - bh * 0.5, bw, bh);
        let brr = RRect::new_rect_xy(br, 6.0 * scale, 6.0 * scale);
        let mut bg = Paint::default();
        bg.set_anti_alias(true);
        bg.set_style(PaintStyle::Fill);
        bg.set_color4f(Color4f::new(accent.r, accent.g, accent.b, 0.18 * opacity), None);
        canvas.draw_rrect(brr, &bg);
        render_cached_paragraph_or_create(
            canvas,
            Point::new(br.left() + 8.0 * scale, br.center_y() - b_para.height() * 0.5),
            &format!("diagram:stack:{}:badge", node.id),
            &b_params,
            font_registry,
            bw,
            paragraph_cache,
        );
        cursor_x += bw + 12.0 * scale;
    }

    if let Some(ref icon_spec) = node.spec.icon {
        let icon_sz = (22.0 * scale).clamp(12.0, r.height() * 0.55);
        let icon_rect = Rect::from_xywh(cursor_x, r.center_y() - icon_sz * 0.5, icon_sz, icon_sz);
        paint_diagram_icon(canvas, icon_spec, accent, opacity, icon_rect, svg_cache);
        cursor_x += icon_sz + 10.0 * scale;
    }

    // Reserve space on the right for sublabel (and optional stack edge lane).
    let has_sub = node.spec.sublabel.as_deref().is_some_and(|s| !s.trim().is_empty());
    let sub_reserve = if has_sub { (right_x - cursor_x) * 0.45 } else { 0.0 };
    let label_w = (right_x - cursor_x - sub_reserve).max(40.0);

    let label_params = TextRenderParams {
        text: &node.spec.label,
        font_family: "Google Sans",
        font_size: (17.0 * scale).clamp(11.0, 20.0),
        font_weight: 600,
        color: Color4f::new(0.97, 0.98, 1.0, opacity),
        ..Default::default()
    };
    let label_para = create_paragraph(&label_params, font_registry, label_w);
    render_cached_paragraph_or_create(
        canvas,
        Point::new(cursor_x, r.center_y() - label_para.height() * 0.5),
        &format!("diagram:stack:{}:label", node.id),
        &label_params,
        font_registry,
        label_w,
        paragraph_cache,
    );

    if let Some(sub) = node.spec.sublabel.as_deref().filter(|s| !s.trim().is_empty()) {
        let sub_w = sub_reserve.max(40.0);
        let sub_params = TextRenderParams {
            text: sub,
            font_family: "Google Sans",
            font_size: (13.5 * scale).clamp(9.5, 15.0),
            font_weight: 400,
            color: Color4f::new(0.72, 0.78, 0.88, opacity),
            text_align: skia_safe::textlayout::TextAlign::Right,
            ..Default::default()
        };
        let sub_para = create_paragraph(&sub_params, font_registry, sub_w);
        render_cached_paragraph_or_create(
            canvas,
            Point::new(right_x - sub_w - 38.0 * scale, r.center_y() - sub_para.height() * 0.5),
            &format!("diagram:stack:{}:sub", node.id),
            &sub_params,
            font_registry,
            sub_w,
            paragraph_cache,
        );
    }
}

fn render_waterfall(
    canvas: &Canvas,
    layout: &DiagramLayout,
    timing: &StepTimingState,
    local_time: f64,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let Some(ref axis) = layout.waterfall_axis else {
        return;
    };

    // Draw 5 calibrated vertical gridlines + tick labels across the time axis.
    let mut grid_paint = Paint::default();
    grid_paint.set_anti_alias(true);
    grid_paint.set_style(PaintStyle::Stroke);
    grid_paint.set_stroke_width(1.0);
    grid_paint.set_color4f(Color4f::new(0.45, 0.53, 0.65, 0.22), None);

    let ticks = 4usize;
    let track_w = (axis.track_x1 - axis.track_x0).max(1.0);
    for t_i in 0..=ticks {
        let frac = t_i as f32 / ticks as f32;
        let x = axis.track_x0 + frac * track_w;
        canvas.draw_line((x, axis.axis_y), (x, axis.bottom_y), &grid_paint);

        let val = frac * axis.max_val;
        let txt = format_waterfall_val(val, &axis.unit);
        let tp = TextRenderParams {
            text: &txt,
            font_family: "Google Sans",
            font_size: 12.5,
            font_weight: 500,
            color: Color4f::new(0.65, 0.72, 0.82, 0.9),
            ..Default::default()
        };
        let para = create_paragraph(&tp, font_registry, 100.0);
        let tw = para.max_intrinsic_width();
        render_cached_paragraph_or_create(
            canvas,
            Point::new(x - tw * 0.5, axis.axis_y - para.height() - 6.0),
            &format!("diagram:wf:tick:{t_i}"),
            &tp,
            font_registry,
            tw + 4.0,
            paragraph_cache,
        );
    }

    // Horizontal axis baseline
    let mut axis_paint = Paint::default();
    axis_paint.set_anti_alias(true);
    axis_paint.set_stroke_width(1.2);
    axis_paint.set_color4f(Color4f::new(0.55, 0.63, 0.75, 0.35), None);
    canvas.draw_line((axis.track_x0, axis.axis_y), (axis.track_x1, axis.axis_y), &axis_paint);

    for node in &layout.nodes {
        let Some(ref wf) = node.waterfall_row else {
            continue;
        };
        let (visible, eased) = item_reveal_progress(&node.id, timing, local_time, 0.40);
        if !visible || eased <= 0.001 {
            continue;
        }
        let is_hl = timing.highlighted.contains(&node.id);
        let accent = parse_color_hex_or_css(
            node.spec.color.as_deref(),
            Color4f::new(0.23, 0.51, 0.96, 1.0),
        );

        // Subtle alternating lane band
        let mut lane_paint = Paint::default();
        lane_paint.set_anti_alias(true);
        lane_paint.set_style(PaintStyle::Fill);
        lane_paint.set_color4f(
            Color4f::new(
                0.15,
                0.20,
                0.30,
                if is_hl { 0.36 } else { 0.14 } * eased,
            ),
            None,
        );
        let lane_rr = RRect::new_rect_xy(wf.track_rect, 6.0, 6.0);
        canvas.draw_rrect(lane_rr, &lane_paint);

        // Left row label + optional icon + sublabel
        let mut lx = wf.label_rect.left();
        if let Some(ref icon_spec) = node.spec.icon {
            let icon_sz = (18.0 * layout.scale).clamp(12.0, 22.0);
            let icon_rect = Rect::from_xywh(
                lx,
                wf.label_rect.center_y() - icon_sz * 0.5,
                icon_sz,
                icon_sz,
            );
            paint_diagram_icon(canvas, icon_spec, accent, eased, icon_rect, svg_cache);
            lx += icon_sz + 8.0;
        }
        let lw = (wf.label_rect.right() - lx).max(30.0);
        let lp = TextRenderParams {
            text: &node.spec.label,
            font_family: "Google Sans",
            font_size: (15.5 * layout.scale).clamp(11.0, 18.0),
            font_weight: if is_hl { 700 } else { 600 },
            color: Color4f::new(0.95, 0.97, 1.0, eased),
            ..Default::default()
        };
        let l_para = create_paragraph(&lp, font_registry, lw);
        if let Some(sub) = node.spec.sublabel.as_deref().filter(|s| !s.trim().is_empty()) {
            let sp = TextRenderParams {
                text: sub,
                font_family: "Google Sans",
                font_size: (11.5 * layout.scale).clamp(9.0, 13.0),
                font_weight: 400,
                color: Color4f::new(0.65, 0.72, 0.82, eased),
                ..Default::default()
            };
            let s_para = create_paragraph(&sp, font_registry, lw);
            let top_y = wf.label_rect.center_y() - (l_para.height() + s_para.height() + 1.5) * 0.5;
            render_cached_paragraph_or_create(
                canvas,
                Point::new(lx, top_y),
                &format!("diagram:wf:{}:label", node.id),
                &lp,
                font_registry,
                lw,
                paragraph_cache,
            );
            render_cached_paragraph_or_create(
                canvas,
                Point::new(lx, top_y + l_para.height() + 1.5),
                &format!("diagram:wf:{}:sub", node.id),
                &sp,
                font_registry,
                lw,
                paragraph_cache,
            );
        } else {
            render_cached_paragraph_or_create(
                canvas,
                Point::new(lx, wf.label_rect.center_y() - l_para.height() * 0.5),
                &format!("diagram:wf:{}:label", node.id),
                &lp,
                font_registry,
                lw,
                paragraph_cache,
            );
        }

        // Animated waterfall phase bar (wipes 0% -> 100% width)
        let cur_w = (node.rect.width() * eased).max(4.0);
        let cur_bar = Rect::from_xywh(node.rect.left(), node.rect.top(), cur_w, node.rect.height());
        let bar_rr = RRect::new_rect_xy(cur_bar, 6.0, 6.0);

        if is_hl {
            let glow_rect = Rect::from_ltrb(
                cur_bar.left() - 3.0,
                cur_bar.top() - 3.0,
                cur_bar.right() + 3.0,
                cur_bar.bottom() + 3.0,
            );
            let mut gp = Paint::default();
            gp.set_anti_alias(true);
            gp.set_style(PaintStyle::Stroke);
            gp.set_stroke_width(2.5);
            gp.set_color4f(Color4f::new(accent.r, accent.g, accent.b, 0.9 * eased), None);
            canvas.draw_rrect(RRect::new_rect_xy(glow_rect, 8.0, 8.0), &gp);
        }

        let mut bp = Paint::default();
        bp.set_anti_alias(true);
        bp.set_style(PaintStyle::Fill);
        bp.set_color4f(Color4f::new(accent.r, accent.g, accent.b, 0.88 * eased), None);
        canvas.draw_rrect(bar_rr, &bp);

        // Duration text badge to the right of the bar
        let vp = TextRenderParams {
            text: &wf.display_val,
            font_family: "Google Sans",
            font_size: (13.0 * layout.scale).clamp(10.0, 15.0),
            font_weight: 600,
            color: Color4f::new(0.88, 0.92, 0.98, eased),
            ..Default::default()
        };
        let v_para = create_paragraph(&vp, font_registry, 80.0);
        render_cached_paragraph_or_create(
            canvas,
            Point::new(
                cur_bar.right() + 10.0,
                cur_bar.center_y() - v_para.height() * 0.5,
            ),
            &format!("diagram:wf:{}:val", node.id),
            &vp,
            font_registry,
            80.0,
            paragraph_cache,
        );
    }
}

fn paint_diagram_edge(
    canvas: &Canvas,
    edge: &DiagramEdgeLayout,
    eased: f32,
    highlighted: bool,
    scale: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let default_col = Color4f::new(0.58, 0.64, 0.72, 0.92);
    let hl_col = Color4f::new(0.23, 0.51, 0.96, 1.0);
    let mut stroke_col = parse_color_hex_or_css(edge.color.as_deref(), default_col);
    if highlighted && edge.color.is_none() {
        stroke_col = hl_col;
    }

    let stroke_w = ((if highlighted { 3.2 } else { 2.0 }) * scale).max(1.2);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(stroke_w);
    paint.set_stroke_cap(skia_safe::paint::Cap::Round);
    paint.set_stroke_join(skia_safe::paint::Join::Round);
    paint.set_color4f(stroke_col, None);

    if edge.dashed {
        let dash = (8.0 * scale).max(4.0);
        let gap = (6.0 * scale).max(3.0);
        if let Some(pe) = PathEffect::dash(&[dash, gap], 0.0) {
            paint.set_path_effect(pe);
        }
    }

    let stroke_path = StrokePath::from_groups(vec![edge.points.clone()]);
    stroke_path.paint_prefix(canvas, eased, &paint);

    let arrow_alpha = if eased >= 0.999 {
        1.0
    } else {
        ((eased - 0.65) / 0.35).clamp(0.0, 1.0)
    };
    if arrow_alpha > 0.01 {
        let mut arrow_col = stroke_col;
        arrow_col.a *= arrow_alpha;
        let mut arrow_paint = Paint::default();
        arrow_paint.set_anti_alias(true);
        arrow_paint.set_style(PaintStyle::Fill);
        arrow_paint.set_color4f(arrow_col, None);

        let (dx, dy) = edge.dir;
        let px = -dy;
        let py = dx;
        let head_len = (10.0 * scale).max(6.0);
        let head_half_w = (4.5 * scale).max(2.8);
        let base_x = edge.tip.x - dx * head_len;
        let base_y = edge.tip.y - dy * head_len;

        let mut pb = PathBuilder::new();
        pb.move_to(edge.tip);
        pb.line_to(Point::new(base_x + px * head_half_w, base_y + py * head_half_w));
        pb.line_to(Point::new(base_x - px * head_half_w, base_y - py * head_half_w));
        pb.close();
        canvas.draw_path(&pb.detach(), &arrow_paint);
    }

    if let Some(ref label) = edge.label {
        let label_alpha = if eased >= 0.999 {
            1.0
        } else {
            ((eased - 0.35) / 0.65).clamp(0.0, 1.0)
        };
        if label_alpha > 0.01 {
            let font_size = (12.0 * scale).clamp(9.0, 14.0);
            let mut text_col = Color4f::new(0.95, 0.96, 0.98, 1.0);
            text_col.a *= label_alpha;

            let params = TextRenderParams {
                text: label,
                font_family: "Google Sans",
                font_size,
                font_weight: 500,
                color: text_col,
                ..Default::default()
            };
            let para = create_paragraph(&params, font_registry, 220.0);
            let tw = para.max_intrinsic_width().ceil().max(12.0);
            let th = para.height().ceil().max(14.0);
            let pad_x = (8.0 * scale).max(4.0);
            let pad_y = (3.0 * scale).max(2.0);
            let cy = if edge.label_above {
                edge.label_pos.y - (th + pad_y * 2.0) * 0.5 - 6.0 * scale
            } else {
                edge.label_pos.y
            };
            let pill_rect = Rect::from_xywh(
                edge.label_pos.x - (tw + pad_x * 2.0) * 0.5,
                cy - (th + pad_y * 2.0) * 0.5,
                tw + pad_x * 2.0,
                th + pad_y * 2.0,
            );

            let mut bg_paint = Paint::default();
            bg_paint.set_anti_alias(true);
            bg_paint.set_style(PaintStyle::Fill);
            bg_paint.set_color4f(
                Color4f::new(0.06, 0.09, 0.16, 0.92 * label_alpha),
                None,
            );
            let rr = RRect::new_rect_xy(pill_rect, 6.0 * scale, 6.0 * scale);
            canvas.draw_rrect(rr, &bg_paint);

            let mut border_paint = Paint::default();
            border_paint.set_anti_alias(true);
            border_paint.set_style(PaintStyle::Stroke);
            border_paint.set_stroke_width(1.0);
            let mut bc = stroke_col;
            bc.a *= 0.45 * label_alpha;
            border_paint.set_color4f(bc, None);
            canvas.draw_rrect(rr, &border_paint);

            render_cached_paragraph_or_create(
                canvas,
                Point::new(pill_rect.left() + pad_x, pill_rect.top() + pad_y),
                &format!("diagram:edge:{}", edge.occurrence_key),
                &params,
                font_registry,
                tw + 2.0,
                paragraph_cache,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_diagram_box(
    canvas: &Canvas,
    node: &DiagramNodeLayout,
    theme: DiagramTheme,
    opacity: f32,
    highlighted: bool,
    scale: f32,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let r = node.rect;
    let accent = parse_color_hex_or_css(
        node.effective_color.as_deref().or(node.spec.color.as_deref()),
        Color4f::new(0.23, 0.51, 0.96, 1.0),
    );
    let corner = match theme {
        DiagramTheme::Card => (12.0 * scale).min(r.height() * 0.45),
        DiagramTheme::Minimal => (8.0 * scale).min(r.height() * 0.45),
        DiagramTheme::Pill => r.height() * 0.5,
    };
    let rrect = RRect::new_rect_xy(r, corner, corner);

    if highlighted {
        let outset = (4.0 * scale).max(2.0);
        let glow_rect = Rect::from_ltrb(
            r.left() - outset,
            r.top() - outset,
            r.right() + outset,
            r.bottom() + outset,
        );
        let glow_rr = RRect::new_rect_xy(glow_rect, corner + outset, corner + outset);
        let mut glow_paint = Paint::default();
        glow_paint.set_anti_alias(true);
        glow_paint.set_style(PaintStyle::Stroke);
        glow_paint.set_stroke_width((3.0 * scale).max(1.5));
        let mut gc = accent;
        gc.a *= 0.85 * opacity;
        glow_paint.set_color4f(gc, None);
        canvas.draw_rrect(glow_rr, &glow_paint);
    }

    let fill_col = match theme {
        DiagramTheme::Card => {
            if highlighted {
                Color4f::new(
                    0.12 + accent.r * 0.14,
                    0.15 + accent.g * 0.14,
                    0.22 + accent.b * 0.14,
                    0.96 * opacity,
                )
            } else {
                Color4f::new(0.11, 0.14, 0.21, 0.94 * opacity)
            }
        }
        DiagramTheme::Minimal => Color4f::new(
            0.09,
            0.12,
            0.18,
            if highlighted { 0.72 } else { 0.35 } * opacity,
        ),
        DiagramTheme::Pill => Color4f::new(
            accent.r,
            accent.g,
            accent.b,
            (if highlighted { 0.32 } else { 0.20 }) * opacity,
        ),
    };
    let mut fill_paint = Paint::default();
    fill_paint.set_anti_alias(true);
    fill_paint.set_style(PaintStyle::Fill);
    fill_paint.set_color4f(fill_col, None);
    canvas.draw_rrect(rrect, &fill_paint);

    let border_w = ((if highlighted { 2.4 } else { 1.4 }) * scale).max(1.0);
    let mut border_col = accent;
    border_col.a *= match theme {
        DiagramTheme::Minimal => if highlighted { 0.95 } else { 0.45 },
        _ => if highlighted { 1.0 } else { 0.72 },
    } * opacity;
    let mut border_paint = Paint::default();
    border_paint.set_anti_alias(true);
    border_paint.set_style(PaintStyle::Stroke);
    border_paint.set_stroke_width(border_w);
    border_paint.set_color4f(border_col, None);
    canvas.draw_rrect(rrect, &border_paint);

    let pad_x = 14.0 * scale;
    let mut text_left = r.left() + pad_x;
    let text_right = r.right() - pad_x;

    if let Some(ref icon_spec) = node.spec.icon {
        let icon_sz = (22.0 * scale).clamp(12.0, r.height() * 0.55);
        let icon_rect = Rect::from_xywh(
            text_left,
            r.center_y() - icon_sz * 0.5,
            icon_sz,
            icon_sz,
        );
        paint_diagram_icon(canvas, icon_spec, accent, opacity, icon_rect, svg_cache);
        text_left += icon_sz + 10.0 * scale;
    }

    let text_w = (text_right - text_left).max(20.0);
    let label_size = (15.5 * scale).clamp(6.0, 20.0);
    let sub_size = (11.5 * scale).clamp(5.0, 14.0);

    let has_sub = node
        .spec
        .sublabel
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    let label_params = TextRenderParams {
        text: &node.spec.label,
        font_family: "Google Sans",
        font_size: label_size,
        font_weight: 600,
        color: Color4f::new(0.97, 0.98, 1.0, opacity),
        ..Default::default()
    };
    let label_para = create_paragraph(&label_params, font_registry, text_w);
    let label_h = label_para.height();

    if let Some(sub) = node.spec.sublabel.as_deref().filter(|s| !s.trim().is_empty()) {
        if has_sub {
            let sub_params = TextRenderParams {
                text: sub,
                font_family: "Google Sans",
                font_size: sub_size,
                font_weight: 400,
                color: Color4f::new(0.68, 0.74, 0.84, opacity),
                ..Default::default()
            };
            let sub_para = create_paragraph(&sub_params, font_registry, text_w);
            let sub_h = sub_para.height();
            let gap = 2.0 * scale;
            let block_h = label_h + gap + sub_h;
            let top_y = r.center_y() - block_h * 0.5;
            render_cached_paragraph_or_create(
                canvas,
                Point::new(text_left, top_y),
                &format!("diagram:{}:label", node.id),
                &label_params,
                font_registry,
                text_w,
                paragraph_cache,
            );
            render_cached_paragraph_or_create(
                canvas,
                Point::new(text_left, top_y + label_h + gap),
                &format!("diagram:{}:sublabel", node.id),
                &sub_params,
                font_registry,
                text_w,
                paragraph_cache,
            );
            return;
        }
    }

    let top_y = r.center_y() - label_h * 0.5;
    render_cached_paragraph_or_create(
        canvas,
        Point::new(text_left, top_y),
        &format!("diagram:{}:label", node.id),
        &label_params,
        font_registry,
        text_w,
        paragraph_cache,
    );
}

fn paint_diagram_icon(
    canvas: &Canvas,
    raw_icon: &str,
    accent: Color4f,
    opacity: f32,
    icon_rect: Rect,
    svg_cache: &SvgCache,
) {
    let (prefix_set, short_name) = j2v_icons::split_set_prefix(raw_icon);
    let set = prefix_set.unwrap_or("lucide");
    let Ok(icon) = j2v_icons::get(set, short_name, None) else {
        return;
    };
    let mut icon_col = accent;
    icon_col.a *= opacity;
    let hex = color4f_to_hex(icon_col);
    let markup = j2v_icons::svg(&icon, &hex, Some(2.0));
    let Ok(tree) = svg_cache.get_or_parse_content(&markup) else {
        return;
    };
    if opacity < 0.999 {
        let mut layer_paint = Paint::default();
        layer_paint.set_alpha_f(opacity.clamp(0.0, 1.0));
        canvas.save_layer(&skia_safe::canvas::SaveLayerRec::default().paint(&layer_paint));
        crate::svg::render_usvg_tree_in_box(
            canvas,
            &tree,
            icon_rect,
            j2v_types::style::ObjectFit::Contain,
            None,
        );
        canvas.restore();
    } else {
        crate::svg::render_usvg_tree_in_box(
            canvas,
            &tree,
            icon_rect,
            j2v_types::style::ObjectFit::Contain,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::RenderContext;

    fn sample_attrs(json_str: &str) -> HashMap<String, serde_json::Value> {
        serde_json::from_str(json_str).unwrap()
    }

    fn rects_overlap(a: Rect, b: Rect) -> bool {
        let eps = 0.5;
        a.left() + eps < b.right()
            && a.right() - eps > b.left()
            && a.top() + eps < b.bottom()
            && a.bottom() - eps > b.top()
    }

    fn count_non_bg_pixels(ctx: &mut RenderContext) -> usize {
        let w = ctx.surface.width();
        let h = ctx.surface.height();
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let mut buf = vec![0u8; (w * h * 4) as usize];
        ctx.surface.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0));
        buf.chunks_exact(4)
            .filter(|px| px[0] > 5 || px[1] > 5 || px[2] > 5 || px[3] > 5)
            .count()
    }

    #[test]
    fn test_cyclic_graph_does_not_infinite_loop() {
        let attrs = sample_attrs(
            r#"{
                "direction": "LR",
                "nodes": [
                    { "id": "a", "label": "Service A" },
                    { "id": "b", "label": "Service B" },
                    { "id": "c", "label": "Service C" }
                ],
                "edges": [
                    { "from": "a", "to": "b" },
                    { "from": "b", "to": "c" },
                    { "from": "c", "to": "a" },
                    { "from": "b", "to": "b" }
                ]
            }"#,
        );
        let fonts = FontRegistry::new();
        let container = Rect::from_xywh(0.0, 0.0, 960.0, 540.0);
        let layout = compute_diagram_layout(&attrs, container, &fonts);
        assert_eq!(layout.nodes.len(), 3);
        assert_eq!(layout.edges.len(), 4);
        for r in layout.node_rects.values() {
            assert!(r.left() >= container.left() - 0.1);
            assert!(r.right() <= container.right() + 0.1);
            assert!(r.top() >= container.top() - 0.1);
            assert!(r.bottom() <= container.bottom() + 0.1);
        }
    }

    #[test]
    fn test_five_node_lr_graph_inside_rect_with_zero_overlap() {
        let attrs = sample_attrs(
            r#"{
                "direction": "LR",
                "nodeGap": 48,
                "layerGap": 96,
                "nodes": [
                    { "id": "client", "label": "Client App", "sublabel": "HTTPS" },
                    { "id": "cdn", "label": "Edge CDN" },
                    { "id": "api", "label": "API Gateway" },
                    { "id": "cache", "label": "Redis Cache" },
                    { "id": "db", "label": "Postgres Primary" }
                ],
                "edges": [
                    { "from": "client", "to": "cdn" },
                    { "from": "cdn", "to": "api" },
                    { "from": "api", "to": "cache" },
                    { "from": "api", "to": "db" },
                    { "from": "cache", "to": "db" }
                ]
            }"#,
        );
        let fonts = FontRegistry::new();
        let container = Rect::from_xywh(0.0, 0.0, 900.0, 540.0);
        let layout = compute_diagram_layout(&attrs, container, &fonts);
        assert_eq!(layout.nodes.len(), 5);

        for (i, a) in layout.nodes.iter().enumerate() {
            assert!(
                a.rect.left() >= container.left() - 0.1
                    && a.rect.right() <= container.right() + 0.1
                    && a.rect.top() >= container.top() - 0.1
                    && a.rect.bottom() <= container.bottom() + 0.1,
                "node '{}' overflowed container: {:?}",
                a.id,
                a.rect
            );
            for b in layout.nodes.iter().skip(i + 1) {
                assert!(
                    !rects_overlap(a.rect, b.rect),
                    "nodes '{}' ({:?}) and '{}' ({:?}) overlap",
                    a.id,
                    a.rect,
                    b.id,
                    b.rect
                );
            }
        }
    }

    #[test]
    fn test_step_reveal_hides_before_at_and_shows_after() {
        let attrs = sample_attrs(
            r##"{
                "direction": "LR",
                "nodes": [
                    { "id": "api", "label": "API Gateway", "color": "#2563EB" }
                ],
                "steps": [
                    { "at": "1.0s", "reveal": ["api"] }
                ]
            }"##,
        );
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "diagram"}"#).unwrap();
        let resolved = j2v_timeline::types::ResolvedNode {
            id: Some("arch".to_string()),
            tag: "diagram".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: HashMap::from([("steps.0.at".to_string(), 1.0)]),
        };
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let rect = Rect::from_xywh(0.0, 0.0, 600.0, 400.0);

        let mut ctx_before = RenderContext::new(600, 400).unwrap();
        ctx_before.surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        let state_before = ActiveNodeState {
            node: &resolved,
            local_time: 0.5,
            progress: 0.1,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_diagram_node(
            ctx_before.surface.canvas(),
            rect,
            &attrs,
            None,
            &state_before,
            &fonts,
            &svgs,
            Some(&ctx_before.paragraph_cache),
        );
        assert_eq!(count_non_bg_pixels(&mut ctx_before), 0);

        let mut ctx_after = RenderContext::new(600, 400).unwrap();
        ctx_after.surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        let state_after = ActiveNodeState {
            node: &resolved,
            local_time: 1.5,
            progress: 0.3,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_diagram_node(
            ctx_after.surface.canvas(),
            rect,
            &attrs,
            None,
            &state_after,
            &fonts,
            &svgs,
            Some(&ctx_after.paragraph_cache),
        );
        assert!(count_non_bg_pixels(&mut ctx_after) > 500);
    }

    #[test]
    fn test_stack_osi_layout_bars_and_groups() {
        let attrs = sample_attrs(
            r##"{
                "layout": "stack",
                "nodes": [
                    { "id": "l7", "badge": "L7", "label": "Application", "sublabel": "HTTP, DNS", "color": "#38BDF8" },
                    { "id": "l6", "badge": "L6", "label": "Presentation", "sublabel": "TLS", "color": "#818CF8" },
                    { "id": "l5", "badge": "L5", "label": "Session", "sublabel": "Sockets", "color": "#A78BFA" },
                    { "id": "l4", "badge": "L4", "label": "Transport", "sublabel": "TCP / UDP", "color": "#10B981" },
                    { "id": "l3", "badge": "L3", "label": "Network", "sublabel": "IPv4 / IPv6", "color": "#F59E0B" },
                    { "id": "l2", "badge": "L2", "label": "Data Link", "sublabel": "Ethernet", "color": "#F97316" },
                    { "id": "l1", "badge": "L1", "label": "Physical", "sublabel": "Fiber / RF", "color": "#F43F5E" }
                ],
                "groups": [
                    { "label": "Host Layers", "nodes": ["l7", "l6", "l5", "l4"], "color": "#38BDF8" },
                    { "label": "Media Layers", "nodes": ["l3", "l2", "l1"], "color": "#F59E0B" }
                ],
                "edges": [
                    { "from": "l7", "to": "l6", "label": "Encap" }
                ]
            }"##,
        );
        let fonts = FontRegistry::new();
        let container = Rect::from_xywh(0.0, 0.0, 900.0, 720.0);
        let layout = compute_diagram_layout(&attrs, container, &fonts);
        assert_eq!(layout.layout_kind, DiagramLayoutKind::Stack);
        assert_eq!(layout.nodes.len(), 7);
        assert_eq!(layout.groups.len(), 2);
        // Wide bars stacked top-to-bottom with zero overlap.
        assert!(layout.nodes[0].rect.width() > 400.0);
        for w in layout.nodes.windows(2) {
            assert!(w[0].rect.bottom() < w[1].rect.top());
        }
    }

    #[test]
    fn test_sequence_layout_preserves_repeated_actor_edges_chronologically() {
        let attrs = sample_attrs(
            r#"{
                "layout": "sequence",
                "nodes": [
                    { "id": "client", "label": "Client" },
                    { "id": "api", "label": "API" },
                    { "id": "db", "label": "DB" }
                ],
                "edges": [
                    { "from": "client", "to": "api", "label": "GET /items" },
                    { "from": "api", "to": "db", "label": "SELECT" },
                    { "from": "db", "to": "api", "label": "Rows", "dashed": true },
                    { "from": "api", "to": "client", "label": "200 OK", "dashed": true }
                ]
            }"#,
        );
        let fonts = FontRegistry::new();
        let container = Rect::from_xywh(0.0, 0.0, 900.0, 600.0);
        let layout = compute_diagram_layout(&attrs, container, &fonts);
        assert_eq!(layout.layout_kind, DiagramLayoutKind::Sequence);
        assert_eq!(layout.lifelines.len(), 3);
        assert_eq!(layout.edges.len(), 4);
        for w in layout.edges.windows(2) {
            assert!(w[0].points[0].y < w[1].points[0].y);
        }
    }

    #[test]
    fn test_waterfall_layout_positions_bars_along_time_axis() {
        let attrs = sample_attrs(
            r##"{
                "layout": "waterfall",
                "unit": "ms",
                "nodes": [
                    { "id": "dns", "label": "DNS Lookup", "start": 0, "duration": 20, "color": "#38BDF8" },
                    { "id": "tcp", "label": "TCP Connect", "start": 20, "duration": 30, "color": "#818CF8" },
                    { "id": "ttfb", "label": "Server TTFB", "start": 50, "duration": 50, "color": "#10B981" }
                ]
            }"##,
        );
        let fonts = FontRegistry::new();
        let container = Rect::from_xywh(0.0, 0.0, 900.0, 500.0);
        let layout = compute_diagram_layout(&attrs, container, &fonts);
        assert_eq!(layout.layout_kind, DiagramLayoutKind::Waterfall);
        assert!(layout.waterfall_axis.is_some());
        let dns = layout.node_rects["dns"];
        let tcp = layout.node_rects["tcp"];
        let ttfb = layout.node_rects["ttfb"];
        assert!(dns.left() < tcp.left() && tcp.left() < ttfb.left());
        assert!(ttfb.width() > dns.width());
    }

    #[test]
    fn test_mindmap_bilateral_and_radial_layouts_fit_without_overlap() {
        for mode in ["mindmap", "radial"] {
            let attrs = sample_attrs(&format!(
                r##"{{
                    "layout": "{mode}",
                    "nodes": [
                        {{ "id": "root", "label": "J2V Engine", "color": "#F97316" }},
                        {{ "id": "b1", "label": "Timeline DAG", "color": "#38BDF8" }},
                        {{ "id": "b2", "label": "Skia Render", "color": "#10B981" }},
                        {{ "id": "b3", "label": "Audio Bus", "color": "#A78BFA" }},
                        {{ "id": "b4", "label": "Templates", "color": "#F59E0B" }},
                        {{ "id": "c1", "label": "@word Anchors" }},
                        {{ "id": "c2", "label": "YUV420p Pipe" }}
                    ],
                    "edges": [
                        {{ "from": "root", "to": "b1" }},
                        {{ "from": "root", "to": "b2" }},
                        {{ "from": "root", "to": "b3" }},
                        {{ "from": "root", "to": "b4" }},
                        {{ "from": "b1", "to": "c1" }},
                        {{ "from": "b2", "to": "c2" }}
                    ]
                }}"##
            ));
            let fonts = FontRegistry::new();
            let container = Rect::from_xywh(0.0, 0.0, 960.0, 640.0);
            let layout = compute_diagram_layout(&attrs, container, &fonts);
            assert_eq!(layout.nodes.len(), 7);
            for (i, a) in layout.nodes.iter().enumerate() {
                assert!(
                    a.rect.left() >= container.left() - 0.5
                        && a.rect.right() <= container.right() + 0.5
                        && a.rect.top() >= container.top() - 0.5
                        && a.rect.bottom() <= container.bottom() + 0.5,
                    "mode={mode} node '{}' overflowed: {:?}",
                    a.id,
                    a.rect
                );
                if mode == "mindmap" {
                    for b in layout.nodes.iter().skip(i + 1) {
                        assert!(
                            !rects_overlap(a.rect, b.rect),
                            "mode={mode} overlap '{}' & '{}'",
                            a.id,
                            b.id
                        );
                    }
                }
            }
            if mode == "mindmap" {
                let root_cx = layout.node_rects["root"].center_x();
                let has_left = layout.nodes.iter().any(|n| n.rect.center_x() < root_cx - 10.0);
                let has_right = layout.nodes.iter().any(|n| n.rect.center_x() > root_cx + 10.0);
                assert!(has_left && has_right, "bilateral mindmap should span left and right of root");
            }
        }
    }
}
