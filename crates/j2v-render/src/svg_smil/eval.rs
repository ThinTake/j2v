use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use j2v_animation::easing::Easing;

use super::dom::{
    is_css_presentation_attr, is_inherited_svg_attr, ElementOverride, NodeOverrides, RawSmilElement,
    SvgXmlDom, XmlNodeId,
};
use super::motion::{compile_motion_track, eval_motion_sample, MotionTrack, MotionTransformSample};
use super::timing::{
    sample_intervals, solve_syncbase_timings, ActiveInterval, SmilSample, TimingSpec,
};
use super::values::{
    add_values, can_interpolate, classify_attribute, format_value, interpolate_value_with_color_space,
    parse_value, scale_value, value_distance, zero_like, SmilValue, TransformKind,
    ValueExpectedKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationKind {
    Animate,
    Set,
    AnimateColor,
    AnimateTransform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeType {
    Auto,
    Css,
    Xml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcMode {
    Linear,
    Discrete,
    Paced,
    Spline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdditiveMode {
    Replace,
    Sum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccumulateMode {
    #[default]
    None,
    Sum,
}

#[derive(Debug, Clone)]
pub enum ValueSpec {
    Values(Vec<SmilValue>),
    FromTo(SmilValue, SmilValue),
    FromBy(SmilValue, SmilValue),
    ToOnly(SmilValue),
    ByOnly(SmilValue),
    SetTo(String),
}

#[derive(Debug, Clone)]
pub struct SmilTrack {
    pub target_id: XmlNodeId,
    pub kind: AnimationKind,
    pub attr_name: String,
    pub attr_type: AttributeType,
    pub calc_mode: CalcMode,
    pub additive: AdditiveMode,
    pub accumulate: AccumulateMode,
    pub expected_kind: ValueExpectedKind,
    pub value_spec: ValueSpec,
    pub key_times: Option<Vec<f64>>,
    pub key_splines: Option<Vec<(f64, f64, f64, f64)>>,
    pub linear_rgb_attr: Option<bool>,
    pub timing_spec: TimingSpec,
    pub intervals: Vec<ActiveInterval>,
    pub doc_order: usize,
}

enum CompiledRawTrack {
    Attr(SmilTrack),
    Motion(MotionTrack),
}

const SNAPSHOT_CACHE_CAPACITY: usize = 8;

#[derive(Debug)]
struct SnapshotEntry {
    isolated: bool,
    hash: u64,
    overrides: NodeOverrides,
    tree: Arc<usvg::Tree>,
}

#[derive(Debug, Default)]
struct SnapshotCache {
    entries: Vec<SnapshotEntry>,
}

impl SnapshotCache {
    fn get(&mut self, isolated: bool, hash: u64, overrides: &NodeOverrides) -> Option<Arc<usvg::Tree>> {
        let idx = self
            .entries
            .iter()
            .position(|e| e.isolated == isolated && e.hash == hash && e.overrides == *overrides)?;
        let entry = self.entries.remove(idx);
        let tree = entry.tree.clone();
        self.entries.push(entry);
        Some(tree)
    }

    fn insert(
        &mut self,
        isolated: bool,
        hash: u64,
        overrides: NodeOverrides,
        tree: Arc<usvg::Tree>,
    ) -> Arc<usvg::Tree> {
        if let Some(existing) = self.get(isolated, hash, &overrides) {
            return existing;
        }
        if self.entries.len() >= SNAPSHOT_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push(SnapshotEntry {
            isolated,
            hash,
            overrides,
            tree: tree.clone(),
        });
        tree
    }
}

fn hash_overrides(overrides: &NodeOverrides) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut node_ids: Vec<XmlNodeId> = overrides.keys().copied().collect();
    node_ids.sort_unstable();
    node_ids.len().hash(&mut hasher);
    for node_id in node_ids {
        node_id.hash(&mut hasher);
        if let Some(ov) = overrides.get(&node_id) {
            ov.attrs.len().hash(&mut hasher);
            for (k, v) in &ov.attrs {
                k.hash(&mut hasher);
                v.hash(&mut hasher);
            }
            ov.style_props.len().hash(&mut hasher);
            for (k, v) in &ov.style_props {
                k.hash(&mut hasher);
                v.hash(&mut hasher);
            }
            ov.remove_style_props.len().hash(&mut hasher);
            for k in &ov.remove_style_props {
                k.hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// Compiled DOM + SMIL tracks for an animated SVG document (`Send + Sync`).
#[derive(Debug)]
pub struct AnimatedSvg {
    pub dom: SvgXmlDom,
    pub tracks: Vec<SmilTrack>,
    pub motion_tracks: Vec<MotionTrack>,
    snapshot_cache: Mutex<SnapshotCache>,
}

impl AnimatedSvg {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (dom, raw_elements) = SvgXmlDom::parse(bytes)?;
        let mut compiled_items = Vec::with_capacity(raw_elements.len());
        let mut timing_specs = Vec::with_capacity(raw_elements.len());

        for raw in raw_elements {
            if raw.tag == "animateMotion" {
                let Some(target_id) = resolve_target_id(&dom, &raw) else {
                    continue;
                };
                if let Some(mt) = compile_motion_track(&dom, &raw, target_id) {
                    timing_specs.push(mt.timing_spec.clone());
                    compiled_items.push(CompiledRawTrack::Motion(mt));
                }
            } else if let Some(track) = compile_track(&dom, &raw) {
                timing_specs.push(track.timing_spec.clone());
                compiled_items.push(CompiledRawTrack::Attr(track));
            }
        }

        let solved_intervals = solve_syncbase_timings(&timing_specs);
        let mut tracks = Vec::new();
        let mut motion_tracks = Vec::new();

        for (item, intervals) in compiled_items.into_iter().zip(solved_intervals.into_iter()) {
            if intervals.is_empty() {
                continue;
            }
            match item {
                CompiledRawTrack::Attr(mut t) => {
                    t.intervals = intervals;
                    tracks.push(t);
                }
                CompiledRawTrack::Motion(mut m) => {
                    m.intervals = intervals;
                    motion_tracks.push(m);
                }
            }
        }

        Ok(Self {
            dom,
            tracks,
            motion_tracks,
            snapshot_cache: Mutex::new(SnapshotCache::default()),
        })
    }

    pub fn has_any_tracks(&self) -> bool {
        !self.tracks.is_empty() || !self.motion_tracks.is_empty()
    }

    pub fn evaluate_overrides(&self, time_secs: f64) -> NodeOverrides {
        let mut grouped: HashMap<(XmlNodeId, String), Vec<(&SmilTrack, SmilSample)>> =
            HashMap::new();
        for track in &self.tracks {
            let sample = sample_intervals(&track.intervals, time_secs);
            if sample.active || sample.frozen {
                grouped
                    .entry((track.target_id, track.attr_name.clone()))
                    .or_default()
                    .push((track, sample));
            }
        }

        let mut motion_grouped: HashMap<XmlNodeId, Vec<(&MotionTrack, SmilSample)>> =
            HashMap::new();
        for mt in &self.motion_tracks {
            let sample = sample_intervals(&mt.intervals, time_secs);
            if sample.active || sample.frozen {
                motion_grouped
                    .entry(mt.target_id)
                    .or_default()
                    .push((mt, sample));
            }
        }

        let mut overrides: NodeOverrides = HashMap::new();

        // Evaluate non-transform attributes first in ascending XmlNodeId order (parents before
        // children) so inherited property lookup (including animated color-interpolation or
        // parent group attributes) observes ancestor overrides.
        let mut non_transform_keys: BTreeSet<(XmlNodeId, String)> = BTreeSet::new();
        let mut transform_nodes: BTreeSet<XmlNodeId> = BTreeSet::new();
        for &(nid, ref attr) in grouped.keys() {
            if attr == "transform" {
                transform_nodes.insert(nid);
            } else {
                non_transform_keys.insert((nid, attr.clone()));
            }
        }
        for &nid in motion_grouped.keys() {
            transform_nodes.insert(nid);
        }

        for (node_id, attr_name) in non_transform_keys {
            let Some(mut active_list) = grouped.remove(&(node_id, attr_name.clone())) else {
                continue;
            };
            // §19.2.8 Sandwich priority: latest begin wins; tie-break by document order.
            active_list.sort_by(|(ta, sa), (tb, sb)| {
                sa.interval_begin
                    .total_cmp(&sb.interval_begin)
                    .then_with(|| ta.doc_order.cmp(&tb.doc_order))
            });

            let first_attr_type = active_list
                .first()
                .map(|(t, _)| t.attr_type)
                .unwrap_or(AttributeType::Auto);
            let first_expected_kind = active_list
                .first()
                .map(|(t, _)| t.expected_kind)
                .unwrap_or(ValueExpectedKind::Discrete);

            let base_str = resolve_underlying_attr(
                &self.dom,
                &overrides,
                node_id,
                &attr_name,
                first_attr_type,
            );
            let mut current_val: Option<SmilValue> =
                base_str.map(|s| parse_value(&s, first_expected_kind));
            let mut winning_attr_type = AttributeType::Auto;
            let mut produced_any = false;

            let inherited_linear_rgb = resolve_linear_rgb(&self.dom, &overrides, node_id);

            for (track, sample) in active_list {
                let linear_rgb = track.linear_rgb_attr.unwrap_or(inherited_linear_rgb);
                let underlying_for_track = if current_val.is_some() {
                    current_val.clone()
                } else {
                    resolve_underlying_attr(
                        &self.dom,
                        &overrides,
                        node_id,
                        &attr_name,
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
                    winning_attr_type = track.attr_type;
                    produced_any = true;
                }
            }

            if !produced_any {
                continue;
            }
            if let Some(final_smil) = current_val {
                let final_str = format_value(&attr_name, &final_smil);
                let entry = overrides
                    .entry(node_id)
                    .or_insert_with(ElementOverride::default);
                if is_css_presentation_attr(&attr_name) && winning_attr_type != AttributeType::Xml
                {
                    entry.style_props.push((attr_name, final_str));
                } else {
                    if is_css_presentation_attr(&attr_name) {
                        entry.remove_style_props.push(attr_name.clone());
                    }
                    entry.attrs.push((attr_name, final_str));
                }
            }
        }

        // Compose <animateTransform> + <animateMotion> per node in ascending node_id order.
        for node_id in transform_nodes {
            let mut tf_list = grouped.remove(&(node_id, "transform".to_string())).unwrap_or_default();
            tf_list.sort_by(|(ta, sa), (tb, sb)| {
                sa.interval_begin
                    .total_cmp(&sb.interval_begin)
                    .then_with(|| ta.doc_order.cmp(&tb.doc_order))
            });

            let base_node = &self.dom.nodes[node_id];
            let base_transform = base_node
                .get_xml_attr("transform")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            let mut anim_transform: Option<String> = None;
            let mut replace_base = false;
            let mut tf_produced = false;
            for (track, sample) in tf_list {
                if let Some(accumulated) = eval_transform_step_value(track, sample) {
                    let formatted = format_value("transform", &accumulated);
                    if track.additive == AdditiveMode::Sum {
                        anim_transform = Some(match anim_transform {
                            Some(prev) => format!("{} {}", prev, formatted),
                            None => formatted,
                        });
                    } else {
                        anim_transform = Some(formatted);
                        replace_base = true;
                    }
                    tf_produced = true;
                }
            }

            let mut motion_acc: Option<MotionTransformSample> = None;
            if let Some(mut mt_list) = motion_grouped.remove(&node_id) {
                mt_list.sort_by(|(ma, sa), (mb, sb)| {
                    sa.interval_begin
                        .total_cmp(&sb.interval_begin)
                        .then_with(|| ma.doc_order.cmp(&mb.doc_order))
                });
                for (mt, sample) in mt_list {
                    if let Some(m) = eval_motion_sample(mt, sample) {
                        motion_acc = Some(match (motion_acc, mt.additive) {
                            (Some(prev), AdditiveMode::Sum) => MotionTransformSample {
                                tx: prev.tx + m.tx,
                                ty: prev.ty + m.ty,
                                angle_deg: match (prev.angle_deg, m.angle_deg) {
                                    (Some(a), Some(b)) => Some(a + b),
                                    (Some(a), None) => Some(a),
                                    (None, Some(b)) => Some(b),
                                    (None, None) => None,
                                },
                            },
                            _ => m,
                        });
                    }
                }
            }

            // Keep `base_transform` outermost (`base_transform * motion * animateTransform`)
            // unless an `<animateTransform additive="replace">` replaced the base.
            let final_transform = if motion_acc.is_none() && !tf_produced {
                None
            } else {
                let mut parts: Vec<String> = Vec::with_capacity(3);
                if !replace_base {
                    if let Some(base) = base_transform {
                        parts.push(base);
                    }
                }
                if let Some(m) = motion_acc {
                    parts.push(m.format_svg_transform());
                }
                if let Some(anim) = anim_transform {
                    if !anim.is_empty() {
                        parts.push(anim);
                    }
                }
                (!parts.is_empty()).then(|| parts.join(" "))
            };

            if let Some(tf_str) = final_transform {
                let entry = overrides
                    .entry(node_id)
                    .or_insert_with(ElementOverride::default);
                entry.attrs.push(("transform".to_string(), tf_str));
            }
        }

        overrides
    }

    /// Pure-functional evaluation at `time_secs` producing a `usvg::Tree`.
    /// Uses a bounded LRU snapshot cache keyed by `(isolated, override_hash)` so
    /// pre-begin, discrete-step, and post-freeze spans reuse cached trees with zero
    /// `usvg` re-parses.
    pub fn tree_at(&self, time_secs: f64, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        let t = if time_secs.is_finite() {
            time_secs
        } else {
            0.0
        };
        let overrides = self.evaluate_overrides(t);
        self.tree_with_overrides(&overrides, isolated)
    }

    /// Evaluates the static base SVG DOM (without any SMIL overrides applied).
    pub fn base_tree(&self, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        let empty = NodeOverrides::new();
        self.tree_with_overrides(&empty, isolated)
    }

    #[cfg(test)]
    pub(crate) fn snapshot_cache_len(&self) -> usize {
        self.snapshot_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .len()
    }

    fn tree_with_overrides(
        &self,
        overrides: &NodeOverrides,
        isolated: bool,
    ) -> Result<Arc<usvg::Tree>, String> {
        let hash = hash_overrides(overrides);
        {
            let mut cache = self
                .snapshot_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(tree) = cache.get(isolated, hash, overrides) {
                return Ok(tree);
            }
        }

        let mut xml_buf = Vec::with_capacity(4096);
        self.dom.serialize_with_overrides(overrides, &mut xml_buf);
        let parsed = if isolated {
            crate::svg::parse_svg_isolated(&xml_buf)?
        } else {
            crate::svg::parse_svg(&xml_buf)?
        };
        let tree = Arc::new(parsed);
        let mut cache = self
            .snapshot_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        Ok(cache.insert(isolated, hash, overrides.clone(), tree))
    }
}

pub fn parse_additive_mode(raw: Option<&str>) -> AdditiveMode {
    match raw.map(str::trim) {
        Some("sum") => AdditiveMode::Sum,
        _ => AdditiveMode::Replace,
    }
}

pub fn parse_accumulate_mode(raw: Option<&str>) -> AccumulateMode {
    match raw.map(str::trim) {
        Some("sum") => AccumulateMode::Sum,
        _ => AccumulateMode::None,
    }
}

pub(crate) fn resolve_linear_rgb(
    dom: &SvgXmlDom,
    overrides: &NodeOverrides,
    node_id: XmlNodeId,
) -> bool {
    if let Some(v) = resolve_underlying_attr(
        dom,
        overrides,
        node_id,
        "color-interpolation",
        AttributeType::Auto,
    ) {
        return v.trim().eq_ignore_ascii_case("linearRGB");
    }
    false
}

fn lookup_override_prop(
    ov: &ElementOverride,
    attr_name: &str,
    attr_type: AttributeType,
) -> Option<String> {
    match attr_type {
        AttributeType::Xml => ov
            .attrs
            .iter()
            .rev()
            .find(|(k, _)| k == attr_name)
            .map(|(_, v)| v.clone()),
        AttributeType::Css | AttributeType::Auto => ov
            .style_props
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(attr_name))
            .map(|(_, v)| v.clone())
            .or_else(|| {
                ov.attrs
                    .iter()
                    .rev()
                    .find(|(k, _)| k == attr_name)
                    .map(|(_, v)| v.clone())
            }),
    }
}

pub(crate) fn resolve_underlying_attr(
    dom: &SvgXmlDom,
    overrides: &NodeOverrides,
    node_id: XmlNodeId,
    attr_name: &str,
    attr_type: AttributeType,
) -> Option<String> {
    let node = dom.nodes.get(node_id)?;

    // Check this node according to attributeType (§19.2.5):
    // - XML: XML attributes only (do not let inline style / stylesheet override XML base)
    // - CSS: inline style -> <style> rules -> XML presentation attrs
    // - Auto: CSS for CSS presentation props, otherwise XML attr
    let direct = match attr_type {
        AttributeType::Xml => node.get_xml_attr(attr_name).map(str::to_string),
        AttributeType::Css => dom
            .get_css_only_prop(node_id, attr_name)
            .or_else(|| node.get_xml_attr(attr_name))
            .map(str::to_string),
        AttributeType::Auto => dom
            .get_effective_attr_on_node(node_id, attr_name)
            .map(str::to_string),
    };
    if let Some(val) = direct {
        if val != "inherit" {
            return Some(val);
        }
    }

    // §19.2.9 Inheritance propagation for inherited SVG properties on ancestors (<g>, <svg>).
    if is_inherited_svg_attr(attr_name) {
        let mut cursor = node.parent;
        while let Some(anc_id) = cursor {
            if let Some(ov) = overrides.get(&anc_id) {
                if let Some(ov_val) = lookup_override_prop(ov, attr_name, AttributeType::Auto) {
                    if ov_val != "inherit" {
                        return Some(ov_val);
                    }
                }
            }
            if let Some(anc_node) = dom.nodes.get(anc_id) {
                if let Some(val) = dom.get_effective_attr_on_node(anc_id, attr_name) {
                    if val != "inherit" {
                        return Some(val.to_string());
                    }
                }
                cursor = anc_node.parent;
            } else {
                break;
            }
        }
    }

    default_underlying_attr(attr_name).map(str::to_string)
}

fn compile_track(dom: &SvgXmlDom, raw: &RawSmilElement) -> Option<SmilTrack> {
    let kind = match raw.tag.as_str() {
        "animate" => AnimationKind::Animate,
        "set" => AnimationKind::Set,
        "animateColor" => AnimationKind::AnimateColor,
        "animateTransform" => AnimationKind::AnimateTransform,
        _ => return None,
    };

    let target_id = resolve_target_id(dom, raw)?;
    let target_tag = dom
        .nodes
        .get(target_id)
        .map(|n| n.tag.as_str())
        .unwrap_or("");

    let attr_name = match kind {
        AnimationKind::AnimateTransform => raw
            .attrs
            .get("attributeName")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("transform")
            .to_string(),
        _ => raw
            .attrs
            .get("attributeName")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())?
            .to_string(),
    };

    let attr_type = match raw.attrs.get("attributeType").map(|s| s.trim()) {
        Some(s) if s.eq_ignore_ascii_case("CSS") => AttributeType::Css,
        Some(s) if s.eq_ignore_ascii_case("XML") => AttributeType::Xml,
        _ => AttributeType::Auto,
    };

    let transform_type = if kind == AnimationKind::AnimateTransform {
        Some(
            raw.attrs
                .get("type")
                .and_then(|t| TransformKind::parse(t))
                .unwrap_or(TransformKind::Translate),
        )
    } else {
        None
    };

    let expected_kind = classify_attribute(&raw.tag, target_tag, &attr_name, transform_type);

    let mut additive = parse_additive_mode(raw.attrs.get("additive").map(String::as_str));
    let accumulate = parse_accumulate_mode(raw.attrs.get("accumulate").map(String::as_str));

    let value_spec = if kind == AnimationKind::Set {
        let to = raw.attrs.get("to")?.trim().to_string();
        additive = AdditiveMode::Replace;
        ValueSpec::SetTo(to)
    } else {
        parse_value_spec(raw, expected_kind, &mut additive)?
    };

    let mut calc_mode = if kind == AnimationKind::Set {
        CalcMode::Discrete
    } else {
        match raw.attrs.get("calcMode").map(|s| s.trim()) {
            Some("discrete") => CalcMode::Discrete,
            Some("paced") => CalcMode::Paced,
            Some("spline") => CalcMode::Spline,
            _ => CalcMode::Linear,
        }
    };

    if calc_mode != CalcMode::Discrete && !value_spec_is_interpolable(&value_spec) {
        calc_mode = CalcMode::Discrete;
    }

    let num_keyframes = match &value_spec {
        ValueSpec::Values(vs) => vs.len(),
        ValueSpec::FromTo(..) | ValueSpec::FromBy(..) | ValueSpec::ToOnly(..) | ValueSpec::ByOnly(..) => 2,
        ValueSpec::SetTo(_) => 1,
    };

    let key_times = raw
        .attrs
        .get("keyTimes")
        .and_then(|kt| parse_key_times(kt, num_keyframes, calc_mode));

    let key_splines = if calc_mode == CalcMode::Spline {
        let parsed = raw
            .attrs
            .get("keySplines")
            .and_then(|ks| parse_key_splines(ks, num_keyframes.saturating_sub(1)));
        let valid_kt = key_times.is_some();
        if parsed.is_none() || (raw.attrs.contains_key("keyTimes") && !valid_kt) {
            calc_mode = CalcMode::Linear;
            None
        } else {
            parsed
        }
    } else {
        None
    };

    let linear_rgb_attr = raw
        .attrs
        .get("color-interpolation")
        .map(|s| s.trim().eq_ignore_ascii_case("linearRGB"));

    let timing_spec = TimingSpec::from_attrs(&raw.attrs);

    Some(SmilTrack {
        target_id,
        kind,
        attr_name,
        attr_type,
        calc_mode,
        additive,
        accumulate,
        expected_kind,
        value_spec,
        key_times,
        key_splines,
        linear_rgb_attr,
        timing_spec,
        intervals: Vec::new(),
        doc_order: raw.doc_order,
    })
}

fn resolve_target_id(dom: &SvgXmlDom, raw: &RawSmilElement) -> Option<XmlNodeId> {
    if let Some(href) = raw.attrs.get("xlink:href").or_else(|| raw.attrs.get("href")) {
        let trimmed = href.trim();
        if let Some(id) = trimmed.strip_prefix('#') {
            return dom.id_map.get(id).copied();
        }
        return None;
    }
    raw.parent_id
}

fn parse_value_spec(
    raw: &RawSmilElement,
    expected_kind: ValueExpectedKind,
    additive: &mut AdditiveMode,
) -> Option<ValueSpec> {
    // §19.2.7 precedence: values > from/to > from/by > to > by
    if let Some(values_raw) = raw.attrs.get("values") {
        let mut parts: Vec<&str> = values_raw.split(';').map(str::trim).collect();
        if parts.last().is_some_and(|s| s.is_empty()) {
            parts.pop();
        }
        let parsed: Vec<SmilValue> = parts
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(|s| parse_value(s, expected_kind))
            .collect();
        if !parsed.is_empty() {
            return Some(ValueSpec::Values(parsed));
        }
    }

    let from_val = raw.attrs.get("from").map(|s| parse_value(s, expected_kind));
    let to_val = raw.attrs.get("to").map(|s| parse_value(s, expected_kind));
    let by_val = raw.attrs.get("by").map(|s| parse_value(s, expected_kind));

    match (from_val, to_val, by_val) {
        (Some(f), Some(t), _) => Some(ValueSpec::FromTo(f, t)),
        (Some(f), None, Some(b)) => Some(ValueSpec::FromBy(f, b)),
        (None, Some(t), _) => Some(ValueSpec::ToOnly(t)),
        (None, None, Some(b)) => {
            *additive = AdditiveMode::Sum;
            Some(ValueSpec::ByOnly(b))
        }
        (Some(f), None, None) => Some(ValueSpec::FromTo(f.clone(), f)),
        (None, None, None) => None,
    }
}

pub fn parse_key_times(raw: &str, expected_len: usize, calc_mode: CalcMode) -> Option<Vec<f64>> {
    if calc_mode == CalcMode::Paced || expected_len == 0 {
        return None;
    }
    let mut parts: Vec<&str> = raw.split(';').map(str::trim).collect();
    if parts.last().is_some_and(|s| s.is_empty()) {
        parts.pop();
    }
    let times: Vec<f64> = parts
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite() && (0.0..=1.0).contains(v)))
        .collect::<Option<Vec<f64>>>()?;

    if times.len() != expected_len {
        return None;
    }

    // Must be monotonically non-decreasing.
    if times.windows(2).any(|w| w[1] < w[0]) {
        return None;
    }

    // §19.2.7: first must be 0.0; for linear/spline last must be 1.0 (when len >= 2).
    if times[0].abs() > 1e-6 {
        return None;
    }
    if calc_mode != CalcMode::Discrete && expected_len >= 2 && (times[expected_len - 1] - 1.0).abs() > 1e-6 {
        return None;
    }

    Some(times)
}

pub fn parse_key_splines(raw: &str, expected_segments: usize) -> Option<Vec<(f64, f64, f64, f64)>> {
    if expected_segments == 0 {
        return None;
    }
    let mut parts: Vec<&str> = raw.split(';').map(str::trim).collect();
    if parts.last().is_some_and(|s| s.is_empty()) {
        parts.pop();
    }
    let mut splines = Vec::with_capacity(parts.len());
    for part in parts.into_iter().filter(|s| !s.is_empty()) {
        let nums: Vec<f64> = part
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect::<Option<Vec<f64>>>()?;
        if nums.len() != 4 {
            return None;
        }
        // Cubic-bezier x control points must lie in [0, 1].
        if !(0.0..=1.0).contains(&nums[0]) || !(0.0..=1.0).contains(&nums[2]) {
            return None;
        }
        splines.push((nums[0], nums[1], nums[2], nums[3]));
    }
    if splines.len() != expected_segments {
        return None;
    }
    Some(splines)
}

fn value_spec_is_interpolable(spec: &ValueSpec) -> bool {
    match spec {
        ValueSpec::Values(vs) => {
            if vs.len() < 2 {
                return true;
            }
            vs.windows(2).all(|w| can_interpolate(&w[0], &w[1]))
        }
        ValueSpec::FromTo(a, b) | ValueSpec::FromBy(a, b) => can_interpolate(a, b),
        ValueSpec::ToOnly(v) | ValueSpec::ByOnly(v) => !matches!(v, SmilValue::Keyword(_)),
        ValueSpec::SetTo(_) => false,
    }
}

fn map_progress_segment(
    num_points: usize,
    calc_mode: CalcMode,
    key_times: Option<&[f64]>,
    key_splines: Option<&[(f64, f64, f64, f64)]>,
    progress: f64,
) -> (usize, f64) {
    let p = progress.clamp(0.0, 1.0);
    if num_points <= 1 {
        return (0, 0.0);
    }

    if let Some(kt) = key_times {
        if kt.len() == num_points {
            if p >= kt[num_points - 1] && p >= 1.0 {
                return (num_points - 2, 1.0);
            }
            // Find active interval i such that kt[i] <= p < kt[i+1] (or duplicate zero-width kt).
            let mut idx = 0usize;
            for i in 0..(num_points - 1) {
                if p >= kt[i] {
                    idx = i;
                }
            }
            let t0 = kt[idx];
            let t1 = kt[idx + 1];
            let span = t1 - t0;
            let raw_u = if span <= 1e-12 {
                if p >= t1 {
                    1.0
                } else {
                    0.0
                }
            } else {
                ((p - t0) / span).clamp(0.0, 1.0)
            };
            let eased_u = if calc_mode == CalcMode::Spline {
                if let Some((x1, y1, x2, y2)) = key_splines.and_then(|ks| ks.get(idx)).copied() {
                    Easing::CubicBezier(x1 as f32, y1 as f32, x2 as f32, y2 as f32)
                        .evaluate(raw_u as f32) as f64
                } else {
                    raw_u
                }
            } else {
                raw_u
            };
            return (idx, eased_u);
        }
    }

    // Uniform spacing across num_points - 1 intervals
    let segments = (num_points - 1) as f64;
    if p >= 1.0 {
        let idx = num_points - 2;
        let eased = if calc_mode == CalcMode::Spline {
            if let Some((x1, y1, x2, y2)) = key_splines.and_then(|ks| ks.get(idx)).copied() {
                Easing::CubicBezier(x1 as f32, y1 as f32, x2 as f32, y2 as f32).evaluate(1.0)
                    as f64
            } else {
                1.0
            }
        } else {
            1.0
        };
        return (idx, eased);
    }

    let scaled = p * segments;
    let idx = (scaled.floor() as usize).min(num_points - 2);
    let raw_u = (scaled - idx as f64).clamp(0.0, 1.0);
    let eased_u = if calc_mode == CalcMode::Spline {
        if let Some((x1, y1, x2, y2)) = key_splines.and_then(|ks| ks.get(idx)).copied() {
            Easing::CubicBezier(x1 as f32, y1 as f32, x2 as f32, y2 as f32)
                .evaluate(raw_u as f32) as f64
        } else {
            raw_u
        }
    } else {
        raw_u
    };
    (idx, eased_u)
}

pub fn eval_scalar_keyframes(
    anchors: &[f64],
    calc_mode: CalcMode,
    key_times: Option<&[f64]>,
    key_splines: Option<&[(f64, f64, f64, f64)]>,
    progress: f64,
) -> f64 {
    if anchors.is_empty() {
        return progress.clamp(0.0, 1.0);
    }
    if anchors.len() == 1 {
        return anchors[0];
    }
    if calc_mode == CalcMode::Discrete {
        let idx = pick_discrete_index(anchors.len(), key_times, progress);
        return anchors[idx];
    }
    if calc_mode == CalcMode::Paced {
        let mut cum = Vec::with_capacity(anchors.len());
        cum.push(0.0);
        let mut total = 0.0_f64;
        for w in anchors.windows(2) {
            total += (w[1] - w[0]).abs();
            cum.push(total);
        }
        if total <= 1e-12 {
            let (idx, u) = map_progress_segment(anchors.len(), CalcMode::Linear, None, None, progress);
            return anchors[idx] + (anchors[idx + 1] - anchors[idx]) * u;
        }
        let target = progress.clamp(0.0, 1.0) * total;
        let idx = (0..anchors.len() - 1)
            .rfind(|&i| target >= cum[i])
            .unwrap_or(0);
        let seg = cum[idx + 1] - cum[idx];
        let u = if seg <= 1e-12 {
            1.0
        } else {
            ((target - cum[idx]) / seg).clamp(0.0, 1.0)
        };
        return anchors[idx] + (anchors[idx + 1] - anchors[idx]) * u;
    }

    let (idx, u) = map_progress_segment(anchors.len(), calc_mode, key_times, key_splines, progress);
    anchors[idx] + (anchors[idx + 1] - anchors[idx]) * u
}

fn eval_value_list(
    vs: &[SmilValue],
    calc_mode: CalcMode,
    key_times: Option<&[f64]>,
    key_splines: Option<&[(f64, f64, f64, f64)]>,
    progress: f64,
    linear_rgb: bool,
) -> SmilValue {
    if vs.len() == 1 {
        return vs[0].clone();
    }
    match calc_mode {
        CalcMode::Discrete => {
            let idx = pick_discrete_index(vs.len(), key_times, progress);
            vs[idx].clone()
        }
        CalcMode::Paced => {
            let mut cum = Vec::with_capacity(vs.len());
            cum.push(0.0);
            let mut total = 0.0_f64;
            for w in vs.windows(2) {
                total += value_distance(&w[0], &w[1], linear_rgb);
                cum.push(total);
            }
            if total <= 1e-12 {
                let (idx, u) =
                    map_progress_segment(vs.len(), CalcMode::Linear, None, None, progress);
                return interpolate_value_with_color_space(&vs[idx], &vs[idx + 1], u, linear_rgb);
            }
            let target = progress.clamp(0.0, 1.0) * total;
            let idx = (0..vs.len() - 1).rfind(|&i| target >= cum[i]).unwrap_or(0);
            let seg = cum[idx + 1] - cum[idx];
            let u = if seg <= 1e-12 {
                1.0
            } else {
                ((target - cum[idx]) / seg).clamp(0.0, 1.0)
            };
            interpolate_value_with_color_space(&vs[idx], &vs[idx + 1], u, linear_rgb)
        }
        CalcMode::Linear | CalcMode::Spline => {
            let (idx, u) =
                map_progress_segment(vs.len(), calc_mode, key_times, key_splines, progress);
            interpolate_value_with_color_space(&vs[idx], &vs[idx + 1], u, linear_rgb)
        }
    }
}

fn eval_pair_value(
    a: &SmilValue,
    b: &SmilValue,
    calc_mode: CalcMode,
    key_times: Option<&[f64]>,
    key_splines: Option<&[(f64, f64, f64, f64)]>,
    progress: f64,
    linear_rgb: bool,
) -> SmilValue {
    if calc_mode == CalcMode::Discrete {
        let idx = pick_discrete_index(2, key_times, progress);
        return if idx == 0 { a.clone() } else { b.clone() };
    }
    let (_, u) = map_progress_segment(2, calc_mode, key_times, key_splines, progress);
    interpolate_value_with_color_space(a, b, u, linear_rgb)
}

fn apply_accumulate(
    val: SmilValue,
    last_val: Option<&SmilValue>,
    accumulate: AccumulateMode,
    iteration: u32,
) -> SmilValue {
    if accumulate != AccumulateMode::Sum || iteration == 0 {
        return val;
    }
    let Some(last) = last_val else {
        return val;
    };
    let Some(scaled) = scale_value(last, iteration as f64) else {
        return val;
    };
    add_values(&val, &scaled).unwrap_or(val)
}

pub(crate) fn eval_track_value(
    track: &SmilTrack,
    sample: SmilSample,
    underlying: Option<&SmilValue>,
    linear_rgb: bool,
) -> Option<SmilValue> {
    if track.kind == AnimationKind::Set {
        if let ValueSpec::SetTo(ref to) = track.value_spec {
            return Some(SmilValue::Keyword(to.clone()));
        }
        return None;
    }

    let progress = sample.simple_progress.clamp(0.0, 1.0);
    let kt = track.key_times.as_deref();
    let ks = track.key_splines.as_deref();

    let (evaluated, acc_last): (SmilValue, Option<SmilValue>) = match &track.value_spec {
        ValueSpec::SetTo(s) => (SmilValue::Keyword(s.clone()), None),
        ValueSpec::Values(vs) => (
            eval_value_list(vs, track.calc_mode, kt, ks, progress, linear_rgb),
            vs.last().cloned(),
        ),
        ValueSpec::FromTo(a, b) => (
            eval_pair_value(a, b, track.calc_mode, kt, ks, progress, linear_rgb),
            Some(b.clone()),
        ),
        ValueSpec::FromBy(a, by) => {
            if let Some(b) = add_values(a, by) {
                (
                    eval_pair_value(a, &b, track.calc_mode, kt, ks, progress, linear_rgb),
                    Some(b),
                )
            } else {
                let v = if progress < 0.5 { a.clone() } else { by.clone() };
                (v, None)
            }
        }
        ValueSpec::ToOnly(to) => {
            // §19.2.8: accumulate="sum" is ignored for to-only animations.
            let val = if track.calc_mode == CalcMode::Discrete {
                to.clone()
            } else if let Some(base) = underlying {
                if can_interpolate(base, to) {
                    eval_pair_value(base, to, track.calc_mode, kt, ks, progress, linear_rgb)
                } else {
                    to.clone()
                }
            } else {
                to.clone()
            };
            return Some(val);
        }
        ValueSpec::ByOnly(by) => {
            let delta = if track.calc_mode == CalcMode::Discrete {
                by.clone()
            } else if let Some(z) = zero_like(by) {
                eval_pair_value(&z, by, track.calc_mode, kt, ks, progress, linear_rgb)
            } else {
                by.clone()
            };
            let delta = apply_accumulate(delta, Some(by), track.accumulate, sample.iteration);
            let summed = match underlying {
                Some(b) => add_values(b, &delta),
                None => Some(delta),
            };
            return summed;
        }
    };

    let accumulated = apply_accumulate(evaluated, acc_last.as_ref(), track.accumulate, sample.iteration);

    if track.additive == AdditiveMode::Sum {
        match underlying {
            Some(base) => Some(add_values(base, &accumulated).unwrap_or(accumulated)),
            None => Some(accumulated),
        }
    } else {
        Some(accumulated)
    }
}

pub(crate) fn eval_transform_step_value(
    track: &SmilTrack,
    sample: SmilSample,
) -> Option<SmilValue> {
    let progress = sample.simple_progress.clamp(0.0, 1.0);
    let kind = match track.expected_kind {
        ValueExpectedKind::Transform(k) => k,
        _ => TransformKind::Translate,
    };
    let kt = track.key_times.as_deref();
    let ks = track.key_splines.as_deref();

    let (evaluated, acc_last): (SmilValue, Option<SmilValue>) = match &track.value_spec {
        ValueSpec::Values(vs) => (
            eval_value_list(vs, track.calc_mode, kt, ks, progress, false),
            vs.last().cloned(),
        ),
        ValueSpec::FromTo(a, b) => (
            eval_pair_value(a, b, track.calc_mode, kt, ks, progress, false),
            Some(b.clone()),
        ),
        ValueSpec::FromBy(a, by) => {
            if let Some(b) = add_values(a, by) {
                (
                    eval_pair_value(a, &b, track.calc_mode, kt, ks, progress, false),
                    Some(b),
                )
            } else {
                let v = if progress < 0.5 { a.clone() } else { by.clone() };
                (v, None)
            }
        }
        ValueSpec::ToOnly(to) => {
            let val = if track.calc_mode == CalcMode::Discrete {
                to.clone()
            } else {
                let identity = identity_transform(kind);
                eval_pair_value(&identity, to, track.calc_mode, kt, ks, progress, false)
            };
            (val, None)
        }
        ValueSpec::ByOnly(by) => {
            if track.calc_mode == CalcMode::Discrete {
                (by.clone(), Some(by.clone()))
            } else if kind == TransformKind::Scale {
                let ident = identity_transform(TransformKind::Scale);
                if let Some(end) = add_values(&ident, by) {
                    (
                        eval_pair_value(&ident, &end, track.calc_mode, kt, ks, progress, false),
                        Some(by.clone()),
                    )
                } else {
                    (by.clone(), Some(by.clone()))
                }
            } else if let Some(z) = zero_like(by) {
                (
                    eval_pair_value(&z, by, track.calc_mode, kt, ks, progress, false),
                    Some(by.clone()),
                )
            } else {
                (by.clone(), Some(by.clone()))
            }
        }
        ValueSpec::SetTo(s) => (SmilValue::Keyword(s.clone()), None),
    };

    Some(apply_accumulate(
        evaluated,
        acc_last.as_ref(),
        track.accumulate,
        sample.iteration,
    ))
}

fn identity_transform(kind: TransformKind) -> SmilValue {
    match kind {
        TransformKind::Translate => SmilValue::Transform(kind, vec![0.0, 0.0]),
        TransformKind::Scale => SmilValue::Transform(kind, vec![1.0, 1.0]),
        TransformKind::Rotate | TransformKind::SkewX | TransformKind::SkewY => {
            SmilValue::Transform(kind, vec![0.0])
        }
    }
}

fn pick_discrete_index(len: usize, key_times: Option<&[f64]>, progress: f64) -> usize {
    if len <= 1 {
        return 0;
    }
    let p = progress.clamp(0.0, 1.0);
    if let Some(kt) = key_times {
        if kt.len() == len {
            let mut chosen = 0usize;
            for (i, &t) in kt.iter().enumerate() {
                if p >= t - 1e-12 {
                    chosen = i;
                }
            }
            return chosen;
        }
    }
    if p >= 1.0 {
        return len - 1;
    }
    ((p.max(0.0) * len as f64).floor() as usize).min(len - 1)
}

fn default_underlying_attr(attr_name: &str) -> Option<&'static str> {
    match attr_name {
        "x" | "y" | "cx" | "cy" | "dx" | "dy" | "r" | "rx" | "ry" | "width" | "height"
        | "x1" | "y1" | "x2" | "y2" | "stroke-dashoffset" => Some("0"),
        "opacity" | "fill-opacity" | "stroke-opacity" | "stop-opacity" | "flood-opacity"
        | "stroke-width" => Some("1"),
        "fill" => Some("#000000"),
        "stroke" => Some("none"),
        "visibility" => Some("visible"),
        "display" => Some("inline"),
        "color-interpolation" => Some("sRGB"),
        _ => None,
    }
}
