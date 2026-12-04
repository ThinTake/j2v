//! Native `<diagram>` / `<flow>` node: deterministic layered topology layout
//! and animated Skia rendering.
//!
//! Pure functional evaluation (`frame = f(t)`): layout is a deterministic
//! function of `(attrs, rect)` with optional thread-local memoization, and
//! step reveals (`0.35s` node entrance, `0.45s` `StrokePath` edge sweep) are
//! pure functions of `local_time`.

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
pub enum DiagramDirection {
    LR,
    TB,
}

impl DiagramDirection {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "TB" | "TD" | "VERTICAL" => Self::TB,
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
    pub icon: Option<String>,
    pub color: Option<String>,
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
pub struct DiagramStepSpec {
    pub at: Option<serde_json::Value>,
    pub reveal: Vec<String>,
    pub highlight: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiagramAttrs {
    pub direction: DiagramDirection,
    pub node_gap: f32,
    pub layer_gap: f32,
    pub edge_style: DiagramEdgeStyle,
    pub theme: DiagramTheme,
    pub nodes: Vec<DiagramNodeSpec>,
    pub edges: Vec<DiagramEdgeSpec>,
    pub steps: Vec<DiagramStepSpec>,
}

#[derive(Debug, Clone)]
pub struct DiagramNodeLayout {
    pub id: String,
    pub spec: DiagramNodeSpec,
    pub rect: Rect,
    pub rank: usize,
    pub order: usize,
}

#[derive(Debug, Clone)]
pub struct DiagramEdgeLayout {
    pub from: String,
    pub to: String,
    /// Canonical `"from->to"` identifier.
    pub key: String,
    pub label: Option<String>,
    pub dashed: bool,
    pub color: Option<String>,
    pub points: Vec<Point>,
    pub tip: Point,
    pub dir: (f32, f32),
    pub bounds: Rect,
    pub label_pos: Point,
}

#[derive(Debug, Clone)]
pub struct DiagramLayout {
    pub node_rects: HashMap<String, Rect>,
    pub nodes: Vec<DiagramNodeLayout>,
    pub edges: Vec<DiagramEdgeLayout>,
    pub scale: f32,
}

pub fn parse_diagram_attrs(attrs: &HashMap<String, serde_json::Value>) -> DiagramAttrs {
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

    let layer_gap = attrs
        .get("layerGap")
        .and_then(val_as_f32)
        .unwrap_or(96.0)
        .max(8.0);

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
            nodes.push(DiagramNodeSpec {
                id,
                label,
                sublabel,
                icon,
                color,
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
                        .map(|s| normalize_step_token(s))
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
                        .map(|s| normalize_step_token(s))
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
        direction,
        node_gap,
        layer_gap,
        edge_style,
        theme,
        nodes,
        edges,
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
        s.trim().trim_end_matches("px").trim().parse::<f32>().ok()
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Deterministic Layered Layout (Simple Sugiyama) + Thread-Local Memoization
// ---------------------------------------------------------------------------

const MAX_DIAGRAM_CACHE_ENTRIES: usize = 32;

thread_local! {
    static DIAGRAM_LAYOUT_CACHE: RefCell<Vec<(u64, DiagramLayout)>> = const { RefCell::new(Vec::new()) };
}

fn hash_diagram_layout_key(parsed: &DiagramAttrs, rect: Rect) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parsed.direction.hash(&mut h);
    parsed.node_gap.to_bits().hash(&mut h);
    parsed.layer_gap.to_bits().hash(&mut h);
    parsed.edge_style.hash(&mut h);
    parsed.theme.hash(&mut h);
    rect.left().to_bits().hash(&mut h);
    rect.top().to_bits().hash(&mut h);
    rect.right().to_bits().hash(&mut h);
    rect.bottom().to_bits().hash(&mut h);
    parsed.nodes.len().hash(&mut h);
    for n in &parsed.nodes {
        n.id.hash(&mut h);
        n.label.hash(&mut h);
        n.sublabel.hash(&mut h);
        n.icon.hash(&mut h);
    }
    parsed.edges.len().hash(&mut h);
    for e in &parsed.edges {
        e.from.hash(&mut h);
        e.to.hash(&mut h);
        e.label.hash(&mut h);
        e.dashed.hash(&mut h);
    }
    h.finish()
}

/// Pure, deterministic layered layout for `<diagram>` / `<flow>` nodes.
///
/// Both `render_diagram_node` and `target.rs` call this function so rendered
/// coordinates and `#arch:api` / `#arch:api->db` target rects match identically.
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

    let layout = compute_diagram_layout_uncached(&parsed, rect, font_registry);
    DIAGRAM_LAYOUT_CACHE.with(|c| {
        let mut guard = c.borrow_mut();
        if guard.len() >= MAX_DIAGRAM_CACHE_ENTRIES {
            guard.remove(0);
        }
        guard.push((key, layout.clone()));
    });
    layout
}

fn measure_node_box(spec: &DiagramNodeSpec, font_registry: &FontRegistry) -> (f32, f32) {
    let label_params = TextRenderParams {
        text: &spec.label,
        font_family: "Google Sans",
        font_size: 18.0,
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
            font_size: 13.0,
            font_weight: 400,
            color: Color4f::new(0.8, 0.8, 0.8, 1.0),
            ..Default::default()
        };
        let sub_para = create_paragraph(&sub_params, font_registry, 10_000.0);
        sub_w = sub_para.max_intrinsic_width();
    }

    let icon_space = if spec.icon.is_some() { 38.0 } else { 0.0 };
    let h_pad = 36.0;
    let raw_w = label_w.max(sub_w) + h_pad + icon_space;
    let width = raw_w.clamp(140.0, 280.0);

    // Check if label wraps inside the clamped text width.
    let avail_text_w = (width - h_pad - icon_space).max(40.0);
    let wrapped_para = create_paragraph(&label_params, font_registry, avail_text_w);
    let wraps = wrapped_para.line_number() > 1;
    let height = match (has_sub, wraps) {
        (true, true) => 88.0,
        (true, false) => 78.0,
        (false, true) => 74.0,
        (false, false) => 64.0,
    };

    (width, height)
}

fn break_cycles_and_rank(n: usize, raw_edges: &[(usize, usize)]) -> Vec<usize> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, &(u, v)) in raw_edges.iter().enumerate() {
        if u != v {
            adj[u].push((v, ei));
        }
    }

    // 0 = unvisited, 1 = visiting (on stack), 2 = visited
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

    // Build acyclic edge list for ranking (reverse back-edges).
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
    // Defensive fallback if any node remained (cannot happen after DFS back-edge reversal).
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

    // Build undirected-between-ranks neighbor adjacency for barycenter passes.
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
        // Forward sweep: rank 1..=max_rank using predecessors in rank < r.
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

        // Backward sweep: rank (max_rank-1)..=0 using successors in rank > r.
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

fn compute_diagram_layout_uncached(
    parsed: &DiagramAttrs,
    rect: Rect,
    font_registry: &FontRegistry,
) -> DiagramLayout {
    let n = parsed.nodes.len();
    let mut id_to_idx = HashMap::with_capacity(n);
    for (i, node) in parsed.nodes.iter().enumerate() {
        id_to_idx.insert(node.id.as_str(), i);
    }

    let mut valid_edges: Vec<(usize, &DiagramEdgeSpec)> = Vec::new();
    let mut raw_edges: Vec<(usize, usize)> = Vec::new();
    for (ei, e) in parsed.edges.iter().enumerate() {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        {
            raw_edges.push((u, v));
            valid_edges.push((ei, e));
        }
    }

    let ranks = break_cycles_and_rank(n, &raw_edges);
    let layers = order_layers_barycenter(n, &ranks, &raw_edges);

    let box_sizes: Vec<(f32, f32)> = parsed
        .nodes
        .iter()
        .map(|spec| measure_node_box(spec, font_registry))
        .collect();

    let num_layers = layers.len();
    let mut rank_w = vec![0.0f32; num_layers];
    let mut rank_h = vec![0.0f32; num_layers];

    for (r, layer) in layers.iter().enumerate() {
        match parsed.direction {
            DiagramDirection::LR => {
                let max_w = layer
                    .iter()
                    .map(|&u| box_sizes[u].0)
                    .fold(0.0f32, f32::max);
                let sum_h: f32 = layer.iter().map(|&u| box_sizes[u].1).sum();
                let gaps = parsed.node_gap * layer.len().saturating_sub(1) as f32;
                rank_w[r] = max_w;
                rank_h[r] = sum_h + gaps;
            }
            DiagramDirection::TB => {
                let max_h = layer
                    .iter()
                    .map(|&u| box_sizes[u].1)
                    .fold(0.0f32, f32::max);
                let sum_w: f32 = layer.iter().map(|&u| box_sizes[u].0).sum();
                let gaps = parsed.node_gap * layer.len().saturating_sub(1) as f32;
                rank_w[r] = sum_w + gaps;
                rank_h[r] = max_h;
            }
        }
    }

    let (total_w, total_h) = match parsed.direction {
        DiagramDirection::LR => {
            let w: f32 = rank_w.iter().sum::<f32>()
                + parsed.layer_gap * num_layers.saturating_sub(1) as f32;
            let h = rank_h.iter().copied().fold(0.0f32, f32::max);
            (w.max(1.0), h.max(1.0))
        }
        DiagramDirection::TB => {
            let w = rank_w.iter().copied().fold(0.0f32, f32::max);
            let h: f32 = rank_h.iter().sum::<f32>()
                + parsed.layer_gap * num_layers.saturating_sub(1) as f32;
            (w.max(1.0), h.max(1.0))
        }
    };

    let mut raw_rects = vec![Rect::new_empty(); n];
    let mut order_of = vec![0usize; n];

    match parsed.direction {
        DiagramDirection::LR => {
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
        DiagramDirection::TB => {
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
        }
    }

    // Reserve small inner margin when container is large enough so arrowheads/back-edges don't touch clip edges.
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
        });
    }

    let mut edges_out = Vec::with_capacity(valid_edges.len());
    for (idx, (_, e)) in valid_edges.iter().enumerate() {
        let (u, v) = raw_edges[idx];
        let src_rect = nodes_out[u].rect;
        let dst_rect = nodes_out[v].rect;
        let edge_layout = route_edge(
            e,
            src_rect,
            dst_rect,
            parsed.direction,
            parsed.edge_style,
            scale,
        );
        edges_out.push(edge_layout);
    }

    DiagramLayout {
        node_rects,
        nodes: nodes_out,
        edges: edges_out,
        scale,
    }
}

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
        DiagramDirection::LR => {
            let cx0 = src.center_x();
            let cx1 = dst.center_x();
            if (cx0 - cx1).abs() < 1.0 {
                // Same rank: vertical connection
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
                // Back-edge: route beneath boxes
                (
                    Point::new(src.center_x(), src.bottom()),
                    Point::new(dst.center_x(), dst.bottom()),
                    true,
                    false,
                )
            }
        }
        DiagramDirection::TB => {
            let cy0 = src.center_y();
            let cy1 = dst.center_y();
            if (cy0 - cy1).abs() < 1.0 {
                // Same rank: horizontal connection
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
                // Back-edge: route to the right of boxes
                (
                    Point::new(src.right(), src.center_y()),
                    Point::new(dst.right(), dst.center_y()),
                    true,
                    false,
                )
            }
        }
    };

    let points = match edge_style {
        DiagramEdgeStyle::Straight if !is_back => {
            let steps = 16usize;
            (0..=steps)
                .map(|i| {
                    let t = i as f32 / steps as f32;
                    Point::new(p0.x + (p1.x - p0.x) * t, p0.y + (p1.y - p0.y) * t)
                })
                .collect()
        }
        DiagramEdgeStyle::Orthogonal => {
            let waypoints = if is_back {
                let bow = (36.0 * scale).max(16.0);
                match direction {
                    DiagramDirection::LR => {
                        let y_bot = p0.y.max(p1.y) + bow;
                        vec![p0, Point::new(p0.x, y_bot), Point::new(p1.x, y_bot), p1]
                    }
                    DiagramDirection::TB => {
                        let x_right = p0.x.max(p1.x) + bow;
                        vec![p0, Point::new(x_right, p0.y), Point::new(x_right, p1.y), p1]
                    }
                }
            } else if same_rank {
                vec![p0, p1]
            } else {
                match direction {
                    DiagramDirection::LR => {
                        let mx = (p0.x + p1.x) * 0.5;
                        vec![p0, Point::new(mx, p0.y), Point::new(mx, p1.y), p1]
                    }
                    DiagramDirection::TB => {
                        let my = (p0.y + p1.y) * 0.5;
                        vec![p0, Point::new(p0.x, my), Point::new(p1.x, my), p1]
                    }
                }
            };
            subdivide_polyline(&waypoints, 8)
        }
        DiagramEdgeStyle::Curved | DiagramEdgeStyle::Straight => {
            let (c1, c2) = if is_back {
                let bow = (52.0 * scale).max(20.0);
                match direction {
                    DiagramDirection::LR => (
                        Point::new(p0.x, p0.y + bow),
                        Point::new(p1.x, p1.y + bow),
                    ),
                    DiagramDirection::TB => (
                        Point::new(p0.x + bow, p0.y),
                        Point::new(p1.x + bow, p1.y),
                    ),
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
                    DiagramDirection::LR => {
                        let handle = ((p1.x - p0.x).abs() * 0.5).max(24.0 * scale);
                        (Point::new(p0.x + handle, p0.y), Point::new(p1.x - handle, p1.y))
                    }
                    DiagramDirection::TB => {
                        let handle = ((p1.y - p0.y).abs() * 0.5).max(24.0 * scale);
                        (Point::new(p0.x, p0.y + handle), Point::new(p1.x, p1.y - handle))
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
        key,
        label: spec.label.clone(),
        dashed: spec.dashed,
        color: spec.color.clone(),
        points,
        tip,
        dir,
        bounds,
        label_pos,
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

fn edge_tip_and_dir(points: &[Point], fallback_from: Point, fallback_to: Point) -> (Point, (f32, f32)) {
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
    /// True if at least one step specifies `reveal`.
    gated_by_reveal: bool,
    /// Earliest node-local reveal time for each node/edge token.
    reveal_at: HashMap<String, f64>,
    /// Currently highlighted node/edge tokens at `local_time`.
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

/// Returns `(visible, progress_0_to_1)` for a node or edge at `local_time`.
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

    // 1. Paint edges underneath nodes.
    for edge in &layout.edges {
        let (visible, eased) = item_reveal_progress(&edge.key, &timing, active_state.local_time, 0.45);
        if !visible || eased <= 0.001 {
            continue;
        }
        let is_hl = timing.highlighted.contains(&edge.key);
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

    // 2. Paint nodes on top.
    for node_layout in &layout.nodes {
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
        canvas.restore();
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
    let default_col = Color4f::new(0.58, 0.64, 0.72, 0.92); // #94A3B8
    let hl_col = Color4f::new(0.23, 0.51, 0.96, 1.0); // #3B82F6
    let mut stroke_col = parse_color_hex_or_css(edge.color.as_deref(), default_col);
    if highlighted {
        stroke_col = if edge.color.is_some() { stroke_col } else { hl_col };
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

    // Arrowhead fades in during the final third of the edge draw.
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

    // Optional edge label pill.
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
            let para = create_paragraph(&params, font_registry, 200.0);
            let tw = para.max_intrinsic_width().ceil().max(12.0);
            let th = para.height().ceil().max(14.0);
            let pad_x = (8.0 * scale).max(4.0);
            let pad_y = (3.0 * scale).max(2.0);
            let pill_rect = Rect::from_xywh(
                edge.label_pos.x - (tw + pad_x * 2.0) * 0.5,
                edge.label_pos.y - (th + pad_y * 2.0) * 0.5,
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
                &format!("diagram:edge:{}", edge.key),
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
        node.spec.color.as_deref(),
        Color4f::new(0.23, 0.51, 0.96, 1.0), // #3B82F6
    );
    let corner = match theme {
        DiagramTheme::Card => (12.0 * scale).min(r.height() * 0.45),
        DiagramTheme::Minimal => (8.0 * scale).min(r.height() * 0.45),
        DiagramTheme::Pill => r.height() * 0.5,
    };
    let rrect = RRect::new_rect_xy(r, corner, corner);

    // Highlight outer ring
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

    // Background fill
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
        DiagramTheme::Minimal => Color4f::new(0.09, 0.12, 0.18, if highlighted { 0.72 } else { 0.35 } * opacity),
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

    // Border stroke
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

    // Content layout inside box
    let pad_x = 14.0 * scale;
    let mut text_left = r.left() + pad_x;
    let text_right = r.right() - pad_x;

    // Optional icon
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
    let label_size = (16.5 * scale).clamp(10.0, 20.0);
    let sub_size = (12.0 * scale).clamp(8.5, 14.0);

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

        // Before step.at (t = 0.5 < 1.0): node is hidden (0 pixels drawn).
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

        // After step.at + 0.5 (t = 1.5 >= 1.5): node is visible.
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
}
