use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use skia_safe::{Color4f, Matrix, Rect};

use super::dom::{SvgXmlDom, XmlNodeId};
use super::eval::{
    eval_track_value, eval_transform_step_value, resolve_linear_rgb, resolve_underlying_attr,
    AdditiveMode, AnimationKind, AnimatedSvg, AttributeType, SmilTrack, ValueSpec,
};
use super::motion::eval_motion_sample;
use super::timing::{sample_intervals, SmilSample};
use super::values::{
    clamp_attr_domain, clamp_u8, parse_value, LengthUnit, SmilValue, TransformKind,
    ValueExpectedKind,
};

#[derive(Debug, Clone, PartialEq)]
pub enum FastPaintOverride {
    None,
    Color(Color4f),
}

#[derive(Debug, Clone, Default)]
pub struct FastTransformOverride {
    pub motion_matrix: Option<Matrix>,
    pub anim_matrix: Option<Matrix>,
    pub replace_base: bool,
}

impl FastTransformOverride {
    pub fn compose_group_matrix(&self, base_group_matrix: &Matrix) -> Matrix {
        let mut mat = if self.replace_base {
            *Matrix::i()
        } else {
            *base_group_matrix
        };
        if let Some(motion) = self.motion_matrix {
            mat = Matrix::concat(&mat, &motion);
        }
        if let Some(anim) = self.anim_matrix {
            mat = Matrix::concat(&mat, &anim);
        }
        mat
    }

    pub fn compose_leaf_matrix(&self) -> Matrix {
        let mut mat = *Matrix::i();
        if let Some(motion) = self.motion_matrix {
            mat = Matrix::concat(&mat, &motion);
        }
        if let Some(anim) = self.anim_matrix {
            mat = Matrix::concat(&mat, &anim);
        }
        mat
    }
}

#[derive(Debug, Clone, Default)]
pub struct FastNodeOverride {
    pub transform: Option<FastTransformOverride>,
    pub opacity: Option<f32>,
    pub visible: Option<bool>,
    pub displayed: Option<bool>,
    pub fill: Option<FastPaintOverride>,
    pub fill_opacity: Option<f32>,
    pub stroke: Option<FastPaintOverride>,
    pub stroke_opacity: Option<f32>,
    pub stroke_width: Option<f32>,
    pub stroke_dashoffset: Option<f32>,
}

impl FastNodeOverride {
    pub fn is_hidden(&self) -> bool {
        self.displayed == Some(false) || self.visible == Some(false)
    }
}

/// Tier-1 single-parse SMIL engine (`Send + Sync`).
///
/// Parses the SVG document **once** into `usvg::Tree` with synthetic `__j2v_smil_N`
/// IDs injected on untagged animated nodes, then evaluates per-frame `FastNodeOverride`
/// maps in pure Rust with zero XML serialization or `usvg` re-parsing.
#[derive(Debug)]
pub struct FastAnimatedSvg {
    animated: Arc<AnimatedSvg>,
    tree: Arc<usvg::Tree>,
    target_ids: HashMap<XmlNodeId, String>,
    isolated: bool,
}

impl FastAnimatedSvg {
    /// Attempts to promote `animated` to Tier-1 single-parse execution.
    /// Returns `None` if any conservative eligibility rule fails, in which case
    /// callers cleanly fall back to Tier 2 (`CompiledSvg::DomAnimated`).
    pub fn try_compile(animated: &Arc<AnimatedSvg>, isolated: bool) -> Option<Self> {
        if !animated.has_any_tracks() {
            return None;
        }
        let dom = &animated.dom;

        let mut use_ref_ids: HashSet<String> = HashSet::new();
        let mut id_counts: HashMap<String, usize> = HashMap::new();
        for node in &dom.nodes {
            if let Some(id) = node.get_xml_attr("id").filter(|s| !s.is_empty()) {
                *id_counts.entry(id.to_string()).or_insert(0) += 1;
            }
            if node.tag == "use" {
                if let Some(href) = node
                    .get_xml_attr("xlink:href")
                    .or_else(|| node.get_xml_attr("href"))
                {
                    if let Some(target_id) = href.trim().strip_prefix('#') {
                        if !target_id.is_empty() {
                            use_ref_ids.insert(target_id.to_string());
                        }
                    }
                }
            }
        }

        let mut target_xml_ids: BTreeSet<XmlNodeId> = BTreeSet::new();
        let mut stroke_targets: HashSet<XmlNodeId> = HashSet::new();
        let mut fill_opacity_targets: HashSet<XmlNodeId> = HashSet::new();
        let mut fill_animated_targets: HashSet<XmlNodeId> = HashSet::new();

        for track in &animated.tracks {
            if !is_track_eligible(dom, track, &use_ref_ids, &id_counts) {
                return None;
            }
            target_xml_ids.insert(track.target_id);
            match track.attr_name.as_str() {
                "stroke" | "stroke-width" | "stroke-opacity" | "stroke-dashoffset" => {
                    stroke_targets.insert(track.target_id);
                }
                "fill-opacity" => {
                    fill_opacity_targets.insert(track.target_id);
                }
                "fill" => {
                    fill_animated_targets.insert(track.target_id);
                }
                _ => {}
            }
        }

        for mt in &animated.motion_tracks {
            if !check_target_node(dom, mt.target_id, &use_ref_ids, &id_counts) {
                return None;
            }
            let node = dom.nodes.get(mt.target_id)?;
            if is_leaf_shape(&node.tag)
                && (leaf_has_wrapper_trigger(dom, mt.target_id)
                    || node
                        .get_xml_attr("transform")
                        .is_some_and(|s| !s.trim().is_empty()))
            {
                return None;
            }
            target_xml_ids.insert(mt.target_id);
        }

        // Also disallow animating `<g>` visibility if any child is also visibility-animated.
        for track in &animated.tracks {
            if track.attr_name == "visibility" {
                let node = dom.nodes.get(track.target_id)?;
                if node.tag == "g"
                    && (subtree_has_visibility_attr(dom, track.target_id, track.target_id)
                        || animated.tracks.iter().any(|other| {
                            other.attr_name == "visibility"
                                && other.target_id != track.target_id
                                && is_descendant(dom, other.target_id, track.target_id)
                        }))
                {
                    return None;
                }
            }
        }

        // Allocate deterministic synthetic IDs (`__j2v_smil_0`, ...) for untagged targets.
        let mut used_ids: HashSet<String> = dom.id_map.keys().cloned().collect();
        let mut target_ids: HashMap<XmlNodeId, String> = HashMap::with_capacity(target_xml_ids.len());
        let mut id_overrides = super::dom::NodeOverrides::new();
        let mut next_synth = 0usize;

        for nid in target_xml_ids {
            let assigned = if let Some(existing) = dom
                .nodes
                .get(nid)
                .and_then(|n| n.get_xml_attr("id"))
                .filter(|s| !s.is_empty())
            {
                existing.to_string()
            } else {
                let cand = loop {
                    let c = format!("__j2v_smil_{}", next_synth);
                    next_synth += 1;
                    if !used_ids.contains(&c) {
                        break c;
                    }
                };
                used_ids.insert(cand.clone());
                id_overrides
                    .entry(nid)
                    .or_default()
                    .attrs
                    .push(("id".to_string(), cand.clone()));
                cand
            };
            target_ids.insert(nid, assigned);
        }

        let mut xml_buf = Vec::with_capacity(4096);
        dom.serialize_with_overrides(&id_overrides, &mut xml_buf);
        let tree = if isolated {
            crate::svg::parse_svg_isolated(&xml_buf)
        } else {
            crate::svg::parse_svg(&xml_buf)
        }
        .ok()?;

        // Verify `usvg` preserved every targeted element ID uniquely with the expected kind.
        if !verify_usvg_targets(
            &tree,
            dom,
            &target_ids,
            &stroke_targets,
            &fill_opacity_targets,
            &fill_animated_targets,
        ) {
            return None;
        }

        Some(Self {
            animated: Arc::clone(animated),
            tree: Arc::new(tree),
            target_ids,
            isolated,
        })
    }

    pub fn tree(&self) -> &Arc<usvg::Tree> {
        &self.tree
    }

    pub fn isolated(&self) -> bool {
        self.isolated
    }

    pub fn fallback_animated(&self) -> &Arc<AnimatedSvg> {
        &self.animated
    }

    /// Evaluates per-node runtime overrides at `time_secs` with zero XML or `usvg` work.
    pub fn evaluate_overrides(&self, time_secs: f64) -> HashMap<String, FastNodeOverride> {
        let t = if time_secs.is_finite() {
            time_secs
        } else {
            0.0
        };

        let mut grouped: HashMap<(XmlNodeId, &str), Vec<(&SmilTrack, SmilSample)>> = HashMap::new();
        for track in &self.animated.tracks {
            let sample = sample_intervals(&track.intervals, t);
            if sample.active || sample.frozen {
                grouped
                    .entry((track.target_id, track.attr_name.as_str()))
                    .or_default()
                    .push((track, sample));
            }
        }

        let mut motion_grouped: HashMap<XmlNodeId, Vec<(&super::motion::MotionTrack, SmilSample)>> =
            HashMap::new();
        for mt in &self.animated.motion_tracks {
            let sample = sample_intervals(&mt.intervals, t);
            if sample.active || sample.frozen {
                motion_grouped.entry(mt.target_id).or_default().push((mt, sample));
            }
        }

        let empty_dom_overrides = super::dom::NodeOverrides::new();
        let mut out: HashMap<String, FastNodeOverride> = HashMap::new();
        let mut transform_nodes: BTreeSet<XmlNodeId> = BTreeSet::new();

        let keys: Vec<(XmlNodeId, &str)> = grouped.keys().copied().collect();
        for (node_id, attr_name) in keys {
            if attr_name == "transform" {
                transform_nodes.insert(node_id);
                continue;
            }
            let Some(mut active_list) = grouped.remove(&(node_id, attr_name)) else {
                continue;
            };
            let Some(usvg_id) = self.target_ids.get(&node_id) else {
                continue;
            };

            active_list.sort_by(|(ta, sa), (tb, sb)| {
                sa.interval_begin
                    .total_cmp(&sb.interval_begin)
                    .then_with(|| ta.doc_order.cmp(&tb.doc_order))
            });

            let first_attr_type = active_list
                .first()
                .map(|(tr, _)| tr.attr_type)
                .unwrap_or(AttributeType::Auto);
            let first_expected_kind = active_list
                .first()
                .map(|(tr, _)| tr.expected_kind)
                .unwrap_or(ValueExpectedKind::Discrete);

            let base_str = resolve_underlying_attr(
                &self.animated.dom,
                &empty_dom_overrides,
                node_id,
                attr_name,
                first_attr_type,
            );
            let mut current_val: Option<SmilValue> =
                base_str.map(|s| parse_value(&s, first_expected_kind));
            let mut produced_any = false;
            let inherited_linear_rgb =
                resolve_linear_rgb(&self.animated.dom, &empty_dom_overrides, node_id);

            for (track, sample) in active_list {
                let linear_rgb = track.linear_rgb_attr.unwrap_or(inherited_linear_rgb);
                let underlying_for_track = if current_val.is_some() {
                    current_val.clone()
                } else {
                    resolve_underlying_attr(
                        &self.animated.dom,
                        &empty_dom_overrides,
                        node_id,
                        attr_name,
                        track.attr_type,
                    )
                    .map(|s| parse_value(&s, track.expected_kind))
                };

                if let Some(next_val) = eval_track_value(
                    track,
                    sample,
                    underlying_for_track.as_ref(),
                    linear_rgb,
                ) {
                    current_val = Some(next_val);
                    produced_any = true;
                }
            }

            if !produced_any {
                continue;
            }
            if let Some(final_smil) = current_val {
                let resolved = match &final_smil {
                    SmilValue::Keyword(raw) => {
                        let attr_kind = tier1_attr_value_kind(attr_name);
                        if matches!(attr_kind, ValueExpectedKind::Discrete) {
                            final_smil
                        } else {
                            parse_value(raw, attr_kind)
                        }
                    }
                    _ => final_smil,
                };
                let entry = out.entry(usvg_id.clone()).or_default();
                apply_attr_override(attr_name, &resolved, entry);
            }
        }

        for &nid in motion_grouped.keys() {
            transform_nodes.insert(nid);
        }

        for node_id in transform_nodes {
            let Some(usvg_id) = self.target_ids.get(&node_id) else {
                continue;
            };
            let mut tf_list = grouped.remove(&(node_id, "transform")).unwrap_or_default();
            tf_list.sort_by(|(ta, sa), (tb, sb)| {
                sa.interval_begin
                    .total_cmp(&sb.interval_begin)
                    .then_with(|| ta.doc_order.cmp(&tb.doc_order))
            });

            let mut anim_matrix: Option<Matrix> = None;
            let mut replace_base = false;
            for (track, sample) in tf_list {
                if let Some(SmilValue::Transform(kind, args)) =
                    eval_transform_step_value(track, sample)
                {
                    let step_mat = smil_transform_to_matrix(kind, &args);
                    if track.additive == AdditiveMode::Sum {
                        anim_matrix = Some(match anim_matrix {
                            Some(prev) => Matrix::concat(&prev, &step_mat),
                            None => step_mat,
                        });
                    } else {
                        anim_matrix = Some(step_mat);
                        replace_base = true;
                    }
                }
            }

            let mut motion_acc: Option<super::motion::MotionTransformSample> = None;
            if let Some(mut mt_list) = motion_grouped.remove(&node_id) {
                mt_list.sort_by(|(ma, sa), (mb, sb)| {
                    sa.interval_begin
                        .total_cmp(&sb.interval_begin)
                        .then_with(|| ma.doc_order.cmp(&mb.doc_order))
                });
                for (mt, sample) in mt_list {
                    if let Some(m) = eval_motion_sample(mt, sample) {
                        motion_acc = Some(match (motion_acc, mt.additive) {
                            (Some(prev), AdditiveMode::Sum) => {
                                super::motion::MotionTransformSample {
                                    tx: prev.tx + m.tx,
                                    ty: prev.ty + m.ty,
                                    angle_deg: match (prev.angle_deg, m.angle_deg) {
                                        (Some(a), Some(b)) => Some(a + b),
                                        (Some(a), None) => Some(a),
                                        (None, Some(b)) => Some(b),
                                        (None, None) => None,
                                    },
                                }
                            }
                            _ => m,
                        });
                    }
                }
            }

            let motion_matrix = motion_acc.map(|m| {
                let tr = Matrix::translate((m.tx as f32, m.ty as f32));
                match m.angle_deg {
                    Some(deg) => Matrix::concat(&tr, &Matrix::rotate_deg(deg as f32)),
                    None => tr,
                }
            });

            if anim_matrix.is_some() || motion_matrix.is_some() || replace_base {
                let entry = out.entry(usvg_id.clone()).or_default();
                entry.transform = Some(FastTransformOverride {
                    motion_matrix,
                    anim_matrix,
                    replace_base,
                });
            }
        }

        out
    }

    /// Computes `(svg_w, svg_h, x, y, width, height)` in SVG root coordinates for
    /// `svg_id`, incorporating any active Tier-1 transforms without re-parsing `usvg`.
    pub fn node_abs_bounds(
        &self,
        smil_time: Option<f64>,
        svg_id: &str,
    ) -> Option<(f32, f32, f32, f32, f32, f32)> {
        let svg_w = self.tree.size().width();
        let svg_h = self.tree.size().height();
        let Some(t) = smil_time else {
            let target = self.tree.node_by_id(svg_id)?;
            let bbox = target.abs_bounding_box();
            if bbox.width() <= 0.0 || bbox.height() <= 0.0 {
                return None;
            }
            return Some((svg_w, svg_h, bbox.x(), bbox.y(), bbox.width(), bbox.height()));
        };

        let overrides = self.evaluate_overrides(t);
        let rect = find_node_bounds_in_group(
            self.tree.root(),
            &Matrix::i(),
            svg_id,
            &overrides,
            false,
        )?;
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return None;
        }
        Some((svg_w, svg_h, rect.left(), rect.top(), rect.width(), rect.height()))
    }
}

fn find_node_bounds_in_group(
    group: &usvg::Group,
    parent_ctm: &Matrix,
    target_id: &str,
    overrides: &HashMap<String, FastNodeOverride>,
    collecting_subtree: bool,
) -> Option<Rect> {
    let ov = (!group.id().is_empty())
        .then(|| overrides.get(group.id()))
        .flatten();
    if ov.is_some_and(|o| o.displayed == Some(false)) {
        return None;
    }

    let base_mat = crate::svg::to_skia_matrix(group.transform());
    let eff_mat = match ov.and_then(|o| o.transform.as_ref()) {
        Some(tf) => tf.compose_group_matrix(&base_mat),
        None => base_mat,
    };
    let group_ctm = Matrix::concat(parent_ctm, &eff_mat);
    let collect = collecting_subtree || group.id() == target_id;

    let mut acc: Option<Rect> = None;
    for child in group.children() {
        let child_rect = match child {
            usvg::Node::Group(g) => {
                find_node_bounds_in_group(g, &group_ctm, target_id, overrides, collect)
            }
            usvg::Node::Path(p) => {
                if !collect && p.id() != target_id {
                    None
                } else {
                    let pov = (!p.id().is_empty())
                        .then(|| overrides.get(p.id()))
                        .flatten();
                    if pov.is_some_and(|o| o.displayed == Some(false)) {
                        None
                    } else {
                        let leaf_mat = pov
                            .and_then(|o| o.transform.as_ref())
                            .map_or(*Matrix::i(), FastTransformOverride::compose_leaf_matrix);
                        let leaf_ctm = Matrix::concat(&group_ctm, &leaf_mat);
                        let mut skia_path = crate::svg::usvg_path_to_skia(p);
                        if leaf_ctm != *Matrix::i() {
                            skia_path = skia_path.with_transform(&leaf_ctm);
                        }
                        let b = skia_path.compute_tight_bounds();
                        (b.width() > 0.0 || b.height() > 0.0).then_some(b)
                    }
                }
            }
            usvg::Node::Image(img) => {
                if !collect && img.id() != target_id {
                    None
                } else {
                    let local = Rect::from_wh(img.size().width(), img.size().height());
                    let (mapped, _) = group_ctm.map_rect(local);
                    Some(mapped)
                }
            }
            usvg::Node::Text(text) => {
                if !collect && text.id() != target_id {
                    None
                } else {
                    let b = text.bounding_box();
                    let local = Rect::from_xywh(b.x(), b.y(), b.width(), b.height());
                    let (mapped, _) = group_ctm.map_rect(local);
                    Some(mapped)
                }
            }
        };

        if let Some(r) = child_rect {
            if collect {
                acc = Some(match acc {
                    Some(prev) => Rect::join2(prev, r),
                    None => r,
                });
            } else {
                return Some(r);
            }
        }
    }
    acc
}

fn is_leaf_shape(tag: &str) -> bool {
    matches!(
        tag,
        "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon"
    )
}

fn is_disallowed_ancestor_tag(tag: &str) -> bool {
    matches!(
        tag,
        "defs"
            | "clipPath"
            | "mask"
            | "pattern"
            | "filter"
            | "linearGradient"
            | "radialGradient"
            | "symbol"
            | "marker"
            | "switch"
            | "use"
            | "svg"
    )
}

fn check_target_node(
    dom: &SvgXmlDom,
    target_id: XmlNodeId,
    use_ref_ids: &HashSet<String>,
    id_counts: &HashMap<String, usize>,
) -> bool {
    let Some(node) = dom.nodes.get(target_id) else {
        return false;
    };
    if node.tag != "g" && !is_leaf_shape(&node.tag) {
        return false;
    }
    if let Some(existing_id) = node.get_xml_attr("id").filter(|s| !s.is_empty()) {
        if id_counts.get(existing_id).copied().unwrap_or(0) > 1 {
            return false;
        }
    }

    let mut cur = Some(target_id);
    while let Some(nid) = cur {
        let Some(n) = dom.nodes.get(nid) else {
            return false;
        };
        if nid != dom.root && is_disallowed_ancestor_tag(&n.tag) {
            return false;
        }
        if let Some(id) = n.get_xml_attr("id").filter(|s| !s.is_empty()) {
            if use_ref_ids.contains(id) {
                return false;
            }
        }
        if dom
            .get_effective_attr_on_node(nid, "display")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("none"))
        {
            return false;
        }
        cur = n.parent;
    }
    true
}

fn leaf_has_wrapper_trigger(dom: &SvgXmlDom, nid: XmlNodeId) -> bool {
    for attr in ["clip-path", "mask", "filter"] {
        if let Some(v) = dom.get_effective_attr_on_node(nid, attr) {
            let trimmed = v.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("none") {
                return true;
            }
        }
    }
    if let Some(v) = dom.get_effective_attr_on_node(nid, "opacity") {
        if let Ok(op) = v.trim().parse::<f64>() {
            if (op - 1.0).abs() > 1e-6 {
                return true;
            }
        }
    }
    false
}

fn is_track_eligible(
    dom: &SvgXmlDom,
    track: &SmilTrack,
    use_ref_ids: &HashSet<String>,
    id_counts: &HashMap<String, usize>,
) -> bool {
    if !matches!(
        track.attr_name.as_str(),
        "transform"
            | "opacity"
            | "fill"
            | "stroke"
            | "stroke-opacity"
            | "fill-opacity"
            | "stroke-width"
            | "stroke-dashoffset"
            | "visibility"
            | "display"
    ) {
        return false;
    }

    if !check_target_node(dom, track.target_id, use_ref_ids, id_counts) {
        return false;
    }

    let Some(node) = dom.nodes.get(track.target_id) else {
        return false;
    };

    if node.tag == "g" {
        if !matches!(
            track.attr_name.as_str(),
            "transform" | "opacity" | "visibility" | "display"
        ) {
            return false;
        }
        if track.attr_name == "transform" && track.kind != AnimationKind::AnimateTransform {
            return false;
        }
        if track.attr_name == "visibility"
            && dom
                .get_effective_attr_on_node(track.target_id, "visibility")
                .is_some_and(|v| {
                    let t = v.trim();
                    t.eq_ignore_ascii_case("hidden") || t.eq_ignore_ascii_case("collapse")
                })
        {
            return false;
        }
        if track.attr_name == "transform" && !validate_value_spec(track, false) {
            return false;
        }
        return true;
    }

    // Leaf shape rules
    match track.attr_name.as_str() {
        "transform" => {
            if track.kind != AnimationKind::AnimateTransform {
                return false;
            }
            if node
                .get_xml_attr("transform")
                .is_some_and(|s| !s.trim().is_empty())
            {
                return false;
            }
            if leaf_has_wrapper_trigger(dom, track.target_id) {
                return false;
            }
            if !validate_value_spec(track, false) {
                return false;
            }
        }
        "opacity" => {
            if leaf_has_wrapper_trigger(dom, track.target_id) {
                return false;
            }
            if !validate_value_spec(track, false) {
                return false;
            }
        }
        "fill" => {
            if !validate_value_spec(track, true) {
                return false;
            }
            let empty_ov = super::dom::NodeOverrides::new();
            let base_fill = resolve_underlying_attr(
                dom,
                &empty_ov,
                track.target_id,
                "fill",
                track.attr_type,
            );
            if let Some(bf) = base_fill {
                let t = bf.trim();
                if t.starts_with("url(") || t.eq_ignore_ascii_case("currentColor") {
                    return false;
                }
                if t.eq_ignore_ascii_case("none")
                    && (dom
                        .get_effective_attr_on_node(track.target_id, "fill-rule")
                        .is_some_and(|fr| fr.trim().eq_ignore_ascii_case("evenodd"))
                        || resolve_underlying_attr(
                            dom,
                            &empty_ov,
                            track.target_id,
                            "fill-opacity",
                            AttributeType::Auto,
                        )
                        .is_some_and(|fo| {
                            fo.trim()
                                .parse::<f64>()
                                .map_or(true, |v| (v - 1.0).abs() > 1e-6)
                        }))
                {
                    return false;
                }
            }
        }
        "stroke" => {
            if !validate_value_spec(track, true) {
                return false;
            }
            if let Some(bs) = resolve_underlying_attr(
                dom,
                &super::dom::NodeOverrides::new(),
                track.target_id,
                "stroke",
                track.attr_type,
            ) {
                let t = bs.trim();
                if t.starts_with("url(") || t.eq_ignore_ascii_case("currentColor") {
                    return false;
                }
            }
        }
        "stroke-width" | "stroke-dashoffset" => {
            if !validate_value_spec(track, false) {
                return false;
            }
            // Reject relative base lengths when to-only or additive="sum".
            if matches!(track.value_spec, ValueSpec::ToOnly(_) | ValueSpec::ByOnly(_))
                || track.additive == AdditiveMode::Sum
            {
                let empty_ov = super::dom::NodeOverrides::new();
                if let Some(base) = resolve_underlying_attr(
                    dom,
                    &empty_ov,
                    track.target_id,
                    &track.attr_name,
                    track.attr_type,
                ) {
                    if !is_fast_smil_value(&parse_value(&base, ValueExpectedKind::Length), false) {
                        return false;
                    }
                }
            }
        }
        "fill-opacity" | "stroke-opacity" | "visibility" | "display" => {
            if !validate_value_spec(track, false) {
                return false;
            }
        }
        _ => return false,
    }

    true
}

fn tier1_attr_value_kind(attr_name: &str) -> ValueExpectedKind {
    match attr_name {
        "fill" | "stroke" => ValueExpectedKind::Color,
        "opacity" | "fill-opacity" | "stroke-opacity" => ValueExpectedKind::Number,
        "stroke-width" | "stroke-dashoffset" => ValueExpectedKind::Length,
        _ => ValueExpectedKind::Discrete,
    }
}

fn validate_value_spec(track: &SmilTrack, is_paint: bool) -> bool {
    match &track.value_spec {
        ValueSpec::Values(vs) => vs.iter().all(|v| is_fast_smil_value(v, is_paint)),
        ValueSpec::FromTo(a, b) | ValueSpec::FromBy(a, b) => {
            is_fast_smil_value(a, is_paint) && is_fast_smil_value(b, is_paint)
        }
        ValueSpec::ToOnly(v) | ValueSpec::ByOnly(v) => is_fast_smil_value(v, is_paint),
        ValueSpec::SetTo(raw) => {
            let attr_kind = tier1_attr_value_kind(&track.attr_name);
            if matches!(attr_kind, ValueExpectedKind::Discrete) {
                is_fast_smil_value(&SmilValue::Keyword(raw.clone()), is_paint)
            } else {
                let parsed = parse_value(raw, attr_kind);
                is_fast_smil_value(&parsed, is_paint)
            }
        }
    }
}

fn is_fast_smil_value(v: &SmilValue, is_paint: bool) -> bool {
    match v {
        SmilValue::Number(_) => true,
        SmilValue::Length(val, unit) => unit.to_px(*val).is_some(),
        SmilValue::Color(..) => true,
        SmilValue::Transform(_, _) => true,
        SmilValue::Keyword(s) => {
            if is_paint {
                s.trim().eq_ignore_ascii_case("none")
            } else {
                // Only valid discrete keywords (not unparsed paint/length/number strings).
                let t = s.trim();
                matches!(
                    t,
                    "visible" | "hidden" | "collapse" | "inline" | "block" | "none"
                )
            }
        }
        _ => false,
    }
}

fn is_descendant(dom: &SvgXmlDom, candidate: XmlNodeId, ancestor: XmlNodeId) -> bool {
    let mut cur = dom.nodes.get(candidate).and_then(|n| n.parent);
    while let Some(pid) = cur {
        if pid == ancestor {
            return true;
        }
        cur = dom.nodes.get(pid).and_then(|n| n.parent);
    }
    false
}

fn subtree_has_visibility_attr(dom: &SvgXmlDom, root_group: XmlNodeId, nid: XmlNodeId) -> bool {
    let Some(node) = dom.nodes.get(nid) else {
        return false;
    };
    if nid != root_group && dom.get_effective_attr_on_node(nid, "visibility").is_some() {
        return true;
    }
    node.children
        .iter()
        .any(|&cid| subtree_has_visibility_attr(dom, root_group, cid))
}

fn verify_usvg_targets(
    tree: &usvg::Tree,
    dom: &SvgXmlDom,
    target_ids: &HashMap<XmlNodeId, String>,
    stroke_targets: &HashSet<XmlNodeId>,
    fill_opacity_targets: &HashSet<XmlNodeId>,
    fill_animated_targets: &HashSet<XmlNodeId>,
) -> bool {
    enum Found<'a> {
        Group,
        Path(&'a usvg::Path),
        Other,
    }

    fn collect<'a>(group: &'a usvg::Group, counts: &mut HashMap<&'a str, Vec<Found<'a>>>) {
        if !group.id().is_empty() {
            counts.entry(group.id()).or_default().push(Found::Group);
        }
        for child in group.children() {
            match child {
                usvg::Node::Group(g) => collect(g, counts),
                usvg::Node::Path(p) => {
                    if !p.id().is_empty() {
                        counts.entry(p.id()).or_default().push(Found::Path(p));
                    }
                }
                usvg::Node::Image(img) => {
                    if !img.id().is_empty() {
                        counts.entry(img.id()).or_default().push(Found::Other);
                    }
                }
                usvg::Node::Text(txt) => {
                    if !txt.id().is_empty() {
                        counts.entry(txt.id()).or_default().push(Found::Other);
                    }
                }
            }
        }
    }

    let mut by_id: HashMap<&str, Vec<Found<'_>>> = HashMap::new();
    collect(tree.root(), &mut by_id);

    for (&nid, usvg_id) in target_ids {
        let Some(matches) = by_id.get(usvg_id.as_str()) else {
            return false;
        };
        if matches.len() != 1 {
            return false;
        }
        let is_group_dom = dom.nodes.get(nid).is_some_and(|n| n.tag == "g");
        match (&matches[0], is_group_dom) {
            (Found::Group, true) => {}
            (Found::Path(p), false) => {
                if stroke_targets.contains(&nid) && p.stroke().is_none() {
                    return false;
                }
                if fill_opacity_targets.contains(&nid)
                    && !fill_animated_targets.contains(&nid)
                    && p.fill().is_none()
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn apply_attr_override(attr_name: &str, val: &SmilValue, out: &mut FastNodeOverride) {
    match attr_name {
        "opacity" => {
            if let Some(n) = smil_to_unit_opacity(attr_name, val) {
                out.opacity = Some(n);
            }
        }
        "fill-opacity" => {
            if let Some(n) = smil_to_unit_opacity(attr_name, val) {
                out.fill_opacity = Some(n);
            }
        }
        "stroke-opacity" => {
            if let Some(n) = smil_to_unit_opacity(attr_name, val) {
                out.stroke_opacity = Some(n);
            }
        }
        "stroke-width" => {
            if let Some(px) = smil_to_px(attr_name, val) {
                out.stroke_width = Some(px);
            }
        }
        "stroke-dashoffset" => {
            if let Some(px) = smil_to_px(attr_name, val) {
                out.stroke_dashoffset = Some(px);
            }
        }
        "fill" => {
            out.fill = smil_to_paint_override(val);
        }
        "stroke" => {
            out.stroke = smil_to_paint_override(val);
        }
        "visibility" => {
            if let SmilValue::Keyword(s) = val {
                let t = s.trim();
                let visible =
                    !t.eq_ignore_ascii_case("hidden") && !t.eq_ignore_ascii_case("collapse");
                out.visible = Some(visible);
            }
        }
        "display" => {
            if let SmilValue::Keyword(s) = val {
                let displayed = !s.trim().eq_ignore_ascii_case("none");
                out.displayed = Some(displayed);
            }
        }
        _ => {}
    }
}

fn smil_to_unit_opacity(attr_name: &str, val: &SmilValue) -> Option<f32> {
    let raw = match val {
        SmilValue::Number(n) => *n,
        SmilValue::Length(n, LengthUnit::None) => *n,
        _ => return None,
    };
    Some(clamp_attr_domain(attr_name, raw) as f32)
}

fn smil_to_px(attr_name: &str, val: &SmilValue) -> Option<f32> {
    let raw_px = match val {
        SmilValue::Length(v, u) => u.to_px(*v)?,
        SmilValue::Number(v) => *v,
        _ => return None,
    };
    Some(clamp_attr_domain(attr_name, raw_px) as f32)
}

fn smil_to_paint_override(val: &SmilValue) -> Option<FastPaintOverride> {
    match val {
        SmilValue::Color(r, g, b) => Some(FastPaintOverride::Color(Color4f::new(
            clamp_u8(*r) as f32 / 255.0,
            clamp_u8(*g) as f32 / 255.0,
            clamp_u8(*b) as f32 / 255.0,
            1.0,
        ))),
        SmilValue::Keyword(s) if s.trim().eq_ignore_ascii_case("none") => {
            Some(FastPaintOverride::None)
        }
        _ => None,
    }
}

fn smil_transform_to_matrix(kind: TransformKind, args: &[f64]) -> Matrix {
    match kind {
        TransformKind::Translate => {
            let tx = args.first().copied().unwrap_or(0.0) as f32;
            let ty = args.get(1).copied().unwrap_or(0.0) as f32;
            Matrix::translate((tx, ty))
        }
        TransformKind::Scale => {
            let sx = args.first().copied().unwrap_or(1.0) as f32;
            let sy = args.get(1).copied().unwrap_or(sx as f64) as f32;
            Matrix::scale((sx, sy))
        }
        TransformKind::Rotate => {
            let a = args.first().copied().unwrap_or(0.0) as f32;
            if args.len() >= 3 {
                let cx = args[1] as f32;
                let cy = args[2] as f32;
                Matrix::rotate_deg_pivot(a, (cx, cy))
            } else {
                Matrix::rotate_deg(a)
            }
        }
        TransformKind::SkewX => {
            let a = args.first().copied().unwrap_or(0.0) as f32;
            Matrix::skew((a.to_radians().tan(), 0.0))
        }
        TransformKind::SkewY => {
            let a = args.first().copied().unwrap_or(0.0) as f32;
            Matrix::skew((0.0, a.to_radians().tan()))
        }
    }
}
