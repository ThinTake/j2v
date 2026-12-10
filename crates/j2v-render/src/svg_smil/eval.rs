use std::collections::HashMap;
use std::sync::Arc;

use super::dom::{
    is_css_presentation_attr, ElementOverride, NodeOverrides, RawSmilElement, SvgXmlDom, XmlNodeId,
};
use super::timing::{sample_intervals, ActiveInterval, SmilSample, TimingSpec};
use super::values::{
    add_values, can_interpolate, classify_attribute, format_value, interpolate_value, parse_value,
    zero_like, SmilValue, TransformKind, ValueExpectedKind,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdditiveMode {
    Replace,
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
    pub expected_kind: ValueExpectedKind,
    pub value_spec: ValueSpec,
    pub intervals: Vec<ActiveInterval>,
    pub doc_order: usize,
}

/// Compiled DOM + SMIL tracks for an animated SVG document (`Send + Sync`).
#[derive(Debug)]
pub struct AnimatedSvg {
    pub dom: SvgXmlDom,
    pub tracks: Vec<SmilTrack>,
}

impl AnimatedSvg {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (dom, raw_elements) = SvgXmlDom::parse(bytes)?;
        let mut tracks = Vec::with_capacity(raw_elements.len());
        for raw in raw_elements {
            if let Some(track) = compile_track(&dom, &raw) {
                tracks.push(track);
            }
        }
        Ok(Self { dom, tracks })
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

        let mut overrides: NodeOverrides = HashMap::new();

        for ((node_id, attr_name), mut active_list) in grouped {
            // §19.2.8 Sandwich priority: latest begin wins; tie-break by document order.
            active_list.sort_by(|(ta, sa), (tb, sb)| {
                sa.interval_begin
                    .total_cmp(&sb.interval_begin)
                    .then_with(|| ta.doc_order.cmp(&tb.doc_order))
            });

            let base_node = &self.dom.nodes[node_id];
            let mut current_val: Option<String> = base_node
                .get_effective_attr(&attr_name)
                .map(str::to_string);

            let mut winning_attr_type = AttributeType::Auto;
            let mut produced_any = false;

            for (track, sample) in active_list {
                if let Some(next_val) = eval_track_step(track, sample, &attr_name, current_val.as_deref()) {
                    current_val = Some(next_val);
                    winning_attr_type = track.attr_type;
                    produced_any = true;
                }
            }

            if !produced_any {
                continue;
            }
            if let Some(final_val) = current_val {
                let entry = overrides
                    .entry(node_id)
                    .or_insert_with(ElementOverride::default);
                if is_css_presentation_attr(&attr_name) && winning_attr_type != AttributeType::Xml {
                    entry.style_props.push((attr_name, final_val));
                } else {
                    if is_css_presentation_attr(&attr_name) {
                        entry.remove_style_props.push(attr_name.clone());
                    }
                    entry.attrs.push((attr_name, final_val));
                }
            }
        }

        overrides
    }

    /// Pure-functional evaluation at `time_secs` producing a `usvg::Tree`.
    pub fn tree_at(&self, time_secs: f64, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        let overrides = self.evaluate_overrides(time_secs);
        let mut xml_buf = Vec::with_capacity(4096);
        self.dom.serialize_with_overrides(&overrides, &mut xml_buf);
        let tree = if isolated {
            crate::svg::parse_svg_isolated(&xml_buf)?
        } else {
            crate::svg::parse_svg(&xml_buf)?
        };
        Ok(Arc::new(tree))
    }
}

fn compile_track(dom: &SvgXmlDom, raw: &RawSmilElement) -> Option<SmilTrack> {
    let kind = match raw.tag.as_str() {
        "animate" => AnimationKind::Animate,
        "set" => AnimationKind::Set,
        "animateColor" => AnimationKind::AnimateColor,
        "animateTransform" => AnimationKind::AnimateTransform,
        // Phase 2: <animateMotion> is stripped from XML without failing parsing.
        _ => return None,
    };

    let target_id = resolve_target_id(dom, raw)?;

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

    let expected_kind = classify_attribute(&raw.tag, &attr_name, transform_type);

    let mut additive = match raw.attrs.get("additive").map(|s| s.trim()) {
        Some("sum") => AdditiveMode::Sum,
        _ => AdditiveMode::Replace,
    };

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
            _ => CalcMode::Linear,
        }
    };

    if calc_mode == CalcMode::Linear && !value_spec_is_interpolable(&value_spec) {
        calc_mode = CalcMode::Discrete;
    }

    let timing = TimingSpec::from_attrs(&raw.attrs);
    let intervals = timing.compile_intervals();
    if intervals.is_empty() {
        return None;
    }

    Some(SmilTrack {
        target_id,
        kind,
        attr_name,
        attr_type,
        calc_mode,
        additive,
        expected_kind,
        value_spec,
        intervals,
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
        // Strip trailing empty segment when `values` ends with `;`.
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
            // §19.2.7: by-only animation implies additive="sum".
            *additive = AdditiveMode::Sum;
            Some(ValueSpec::ByOnly(b))
        }
        (Some(f), None, None) => Some(ValueSpec::FromTo(f.clone(), f)),
        (None, None, None) => None,
    }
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

fn eval_track_step(
    track: &SmilTrack,
    sample: SmilSample,
    attr_name: &str,
    underlying: Option<&str>,
) -> Option<String> {
    if track.kind == AnimationKind::Set {
        if let ValueSpec::SetTo(ref to) = track.value_spec {
            return Some(to.clone());
        }
        return None;
    }

    if track.kind == AnimationKind::AnimateTransform {
        return eval_transform_step(track, sample, underlying);
    }

    let progress = sample.simple_progress.clamp(0.0, 1.0);
    let underlying_str = underlying.or_else(|| default_underlying_attr(attr_name));

    let evaluated = match (&track.value_spec, track.calc_mode) {
        (ValueSpec::SetTo(s), _) => SmilValue::Keyword(s.clone()),
        (ValueSpec::Values(vs), CalcMode::Discrete) => pick_discrete(vs, progress).clone(),
        (ValueSpec::Values(vs), CalcMode::Linear) => {
            if vs.len() == 1 {
                vs[0].clone()
            } else {
                let scaled = progress * (vs.len() - 1) as f64;
                let idx = (scaled.floor() as usize).min(vs.len() - 2);
                let local_t = scaled - idx as f64;
                interpolate_value(&vs[idx], &vs[idx + 1], local_t)
            }
        }
        (ValueSpec::FromTo(a, b), CalcMode::Discrete) => {
            if progress < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
        (ValueSpec::FromTo(a, b), CalcMode::Linear) => interpolate_value(a, b, progress),
        (ValueSpec::FromBy(a, by), CalcMode::Discrete) => {
            let b = add_values(a, by).unwrap_or_else(|| by.clone());
            if progress < 0.5 {
                a.clone()
            } else {
                b
            }
        }
        (ValueSpec::FromBy(a, by), CalcMode::Linear) => {
            if let Some(b) = add_values(a, by) {
                interpolate_value(a, &b, progress)
            } else if progress < 0.5 {
                a.clone()
            } else {
                by.clone()
            }
        }
        (ValueSpec::ToOnly(to), CalcMode::Discrete) => to.clone(),
        (ValueSpec::ToOnly(to), CalcMode::Linear) => {
            if let Some(u_str) = underlying_str {
                let base = parse_value(u_str, track.expected_kind);
                if can_interpolate(&base, to) {
                    interpolate_value(&base, to, progress)
                } else {
                    to.clone()
                }
            } else {
                to.clone()
            }
        }
        (ValueSpec::ByOnly(by), calc_mode) => {
            let delta = match calc_mode {
                CalcMode::Discrete => by.clone(),
                CalcMode::Linear => {
                    if let Some(z) = zero_like(by) {
                        interpolate_value(&z, by, progress)
                    } else {
                        by.clone()
                    }
                }
            };
            let base = underlying_str
                .map(|s| parse_value(s, track.expected_kind))
                .or_else(|| zero_like(by));
            match base.and_then(|b| add_values(&b, &delta)) {
                Some(summed) => summed,
                None => return None,
            }
        }
    };

    // Handle explicit additive="sum" for non-ByOnly animations (ByOnly already added above).
    let final_val = if track.additive == AdditiveMode::Sum
        && !matches!(track.value_spec, ValueSpec::ByOnly(_))
    {
        if let Some(u_str) = underlying_str {
            let base = parse_value(u_str, track.expected_kind);
            add_values(&base, &evaluated).unwrap_or(evaluated)
        } else {
            evaluated
        }
    } else {
        evaluated
    };

    Some(format_value(attr_name, &final_val))
}

fn eval_transform_step(
    track: &SmilTrack,
    sample: SmilSample,
    underlying: Option<&str>,
) -> Option<String> {
    let progress = sample.simple_progress.clamp(0.0, 1.0);
    let kind = match track.expected_kind {
        ValueExpectedKind::Transform(k) => k,
        _ => TransformKind::Translate,
    };

    let evaluated = match (&track.value_spec, track.calc_mode) {
        (ValueSpec::Values(vs), CalcMode::Discrete) => pick_discrete(vs, progress).clone(),
        (ValueSpec::Values(vs), CalcMode::Linear) => {
            if vs.len() == 1 {
                vs[0].clone()
            } else {
                let scaled = progress * (vs.len() - 1) as f64;
                let idx = (scaled.floor() as usize).min(vs.len() - 2);
                let local_t = scaled - idx as f64;
                interpolate_value(&vs[idx], &vs[idx + 1], local_t)
            }
        }
        (ValueSpec::FromTo(a, b), CalcMode::Discrete) => {
            if progress < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
        (ValueSpec::FromTo(a, b), CalcMode::Linear) => interpolate_value(a, b, progress),
        (ValueSpec::FromBy(a, by), CalcMode::Discrete) => {
            let b = add_values(a, by).unwrap_or_else(|| by.clone());
            if progress < 0.5 {
                a.clone()
            } else {
                b
            }
        }
        (ValueSpec::FromBy(a, by), CalcMode::Linear) => {
            if let Some(b) = add_values(a, by) {
                interpolate_value(a, &b, progress)
            } else if progress < 0.5 {
                a.clone()
            } else {
                by.clone()
            }
        }
        (ValueSpec::ToOnly(to), CalcMode::Discrete) => to.clone(),
        (ValueSpec::ToOnly(to), CalcMode::Linear) => {
            let identity = identity_transform(kind);
            interpolate_value(&identity, to, progress)
        }
        (ValueSpec::ByOnly(by), CalcMode::Discrete) => by.clone(),
        (ValueSpec::ByOnly(by), CalcMode::Linear) => {
            if let Some(z) = zero_like(by) {
                interpolate_value(&z, by, progress)
            } else {
                by.clone()
            }
        }
        (ValueSpec::SetTo(s), _) => SmilValue::Keyword(s.clone()),
    };

    let formatted = format_value("transform", &evaluated);
    if track.additive == AdditiveMode::Sum {
        match underlying.map(str::trim).filter(|s| !s.is_empty()) {
            Some(prev) => Some(format!("{} {}", prev, formatted)),
            None => Some(formatted),
        }
    } else {
        Some(formatted)
    }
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

fn pick_discrete(values: &[SmilValue], progress: f64) -> &SmilValue {
    if values.len() <= 1 || progress >= 1.0 {
        return values.last().unwrap_or(&values[0]);
    }
    let idx = ((progress.max(0.0) * values.len() as f64).floor() as usize).min(values.len() - 1);
    &values[idx]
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
        _ => None,
    }
}
