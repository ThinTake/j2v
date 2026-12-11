use super::dom::{RawSmilElement, SvgXmlDom, XmlNodeId};
use super::eval::{
    eval_scalar_keyframes, parse_accumulate_mode, parse_additive_mode, parse_key_splines,
    parse_key_times, AccumulateMode, AdditiveMode, CalcMode,
};
use super::timing::{SmilSample, TimingSpec};
use super::values::{format_f64, parse_normalized_path, parse_number_list, NormalizedPathCmd};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RotateMode {
    None,
    Auto,
    AutoReverse,
    Fixed(f64),
}

impl RotateMode {
    pub fn parse(raw: Option<&str>) -> Self {
        let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::None;
        };
        if s == "auto" {
            return Self::Auto;
        }
        if s == "auto-reverse" {
            return Self::AutoReverse;
        }
        if let Ok(angle) = s.parse::<svgtypes::Angle>() {
            if angle.number.is_finite() {
                return Self::Fixed(angle.to_degrees());
            }
        }
        if let Ok(deg) = s.parse::<f64>() {
            if deg.is_finite() {
                return Self::Fixed(deg);
            }
        }
        Self::None
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MotionTransformSample {
    pub tx: f64,
    pub ty: f64,
    pub angle_deg: Option<f64>,
}

impl MotionTransformSample {
    pub fn format_svg_transform(self) -> String {
        let tr = format!("translate({}, {})", format_f64(self.tx), format_f64(self.ty));
        match self.angle_deg {
            Some(deg) => format!("{} rotate({})", tr, format_f64(deg)),
            None => tr,
        }
    }
}

const MOTION_LUT_STEPS: usize = 512;

/// Pre-sampled point along a motion path (`Send + Sync`, pure floats).
#[derive(Debug, Clone, Copy)]
pub struct MotionLutSample {
    pub x: f64,
    pub y: f64,
    pub tx: f64,
    pub ty: f64,
}

/// Pre-sampled LUT for a single continuous path contour (`Send + Sync`).
/// Keeping contours separate guarantees disconnected `M` subpaths jump cleanly
/// instead of linearly interpolating across the gap.
#[derive(Debug, Clone)]
pub struct MotionContourLut {
    pub length: f64,
    pub samples: Vec<MotionLutSample>,
}

/// Pure-Rust (`Send + Sync`) compiled `<animateMotion>` track (§19.2.12).
/// Never stores `skia_safe::Path`; pre-samples per-contour arc-length LUTs at compile time.
#[derive(Debug, Clone)]
pub struct MotionTrack {
    pub target_id: XmlNodeId,
    pub path_d: String,
    pub total_length: f64,
    pub contour_lengths: Vec<f64>,
    pub segment_fracs: Vec<f64>,
    pub contour_luts: Vec<MotionContourLut>,
    pub first_point: (f64, f64),
    pub end_point: (f64, f64),
    pub is_to_only: bool,
    pub calc_mode: CalcMode,
    pub key_points: Option<Vec<f64>>,
    pub key_times: Option<Vec<f64>>,
    pub key_splines: Option<Vec<(f64, f64, f64, f64)>>,
    pub rotate: RotateMode,
    pub additive: AdditiveMode,
    pub accumulate: AccumulateMode,
    pub timing_spec: TimingSpec,
    pub intervals: Vec<super::timing::ActiveInterval>,
    pub doc_order: usize,
}

pub fn compile_motion_track(
    dom: &SvgXmlDom,
    raw: &RawSmilElement,
    target_id: XmlNodeId,
) -> Option<MotionTrack> {
    let mut additive = parse_additive_mode(raw.attrs.get("additive").map(String::as_str));
    let accumulate = parse_accumulate_mode(raw.attrs.get("accumulate").map(String::as_str));
    let _origin = raw.attrs.get("origin");

    let (path_d, is_to_only) = resolve_motion_path_d(dom, raw, &mut additive)?;
    let (total_length, contour_lengths, segment_fracs, contour_luts, first_point, end_point) =
        analyze_motion_path(&path_d)?;

    // §19.2.12: default calcMode for <animateMotion> is "paced".
    let mut calc_mode = match raw.attrs.get("calcMode").map(|s| s.trim()) {
        Some("linear") => CalcMode::Linear,
        Some("discrete") => CalcMode::Discrete,
        Some("spline") => CalcMode::Spline,
        Some("paced") | None => CalcMode::Paced,
        _ => CalcMode::Paced,
    };

    let key_points = raw
        .attrs
        .get("keyPoints")
        .and_then(|kp| parse_key_points(kp));

    let num_anchors = key_points
        .as_ref()
        .map(Vec::len)
        .unwrap_or_else(|| segment_fracs.len().max(2));

    let key_times = raw
        .attrs
        .get("keyTimes")
        .and_then(|kt| parse_key_times(kt, num_anchors, calc_mode));

    let key_splines = if calc_mode == CalcMode::Spline {
        let parsed = raw
            .attrs
            .get("keySplines")
            .and_then(|ks| parse_key_splines(ks, num_anchors.saturating_sub(1)));
        if parsed.is_none() || (raw.attrs.contains_key("keyTimes") && key_times.is_none()) {
            calc_mode = CalcMode::Linear;
        }
        parsed
    } else {
        None
    };

    let rotate = RotateMode::parse(raw.attrs.get("rotate").map(String::as_str));
    let timing_spec = TimingSpec::from_attrs(&raw.attrs);

    Some(MotionTrack {
        target_id,
        path_d,
        total_length,
        contour_lengths,
        segment_fracs,
        contour_luts,
        first_point,
        end_point,
        is_to_only,
        calc_mode,
        key_points,
        key_times,
        key_splines,
        rotate,
        additive,
        accumulate,
        timing_spec,
        intervals: Vec::new(),
        doc_order: raw.doc_order,
    })
}

fn resolve_motion_path_d(
    dom: &SvgXmlDom,
    raw: &RawSmilElement,
    additive: &mut AdditiveMode,
) -> Option<(String, bool)> {
    // 1. <mpath xlink:href="#id"/> overrides path, values, and from/by/to.
    if let Some(ref href) = raw.mpath_href {
        if let Some(id) = href.trim().strip_prefix('#') {
            if let Some(d) = dom.path_defs.get(id) {
                if !d.trim().is_empty() {
                    return Some((d.clone(), false));
                }
            }
        }
        return None;
    }

    // 2. path="..." attribute
    if let Some(path) = raw.attrs.get("path").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        return Some((path.to_string(), false));
    }

    // 3. values="x1,y1; x2,y2; ..."
    if let Some(values_raw) = raw.attrs.get("values") {
        let mut parts: Vec<&str> = values_raw.split(';').map(str::trim).collect();
        if parts.last().is_some_and(|s| s.is_empty()) {
            parts.pop();
        }
        let coords: Vec<(f64, f64)> = parts
            .into_iter()
            .filter(|s| !s.is_empty())
            .filter_map(parse_coord_pair)
            .collect();
        if !coords.is_empty() {
            return Some((coords_to_path_d(&coords), false));
        }
    }

    // 4. from / to / by coordinate pairs
    let from_pt = raw.attrs.get("from").and_then(|s| parse_coord_pair(s));
    let to_pt = raw.attrs.get("to").and_then(|s| parse_coord_pair(s));
    let by_pt = raw.attrs.get("by").and_then(|s| parse_coord_pair(s));

    match (from_pt, to_pt, by_pt) {
        (Some(f), Some(t), _) => Some((coords_to_path_d(&[f, t]), false)),
        (Some(f), None, Some(b)) => Some((coords_to_path_d(&[f, (f.0 + b.0, f.1 + b.1)]), false)),
        (None, Some(t), _) => Some((coords_to_path_d(&[(0.0, 0.0), t]), true)),
        (None, None, Some(b)) => {
            *additive = AdditiveMode::Sum;
            Some((coords_to_path_d(&[(0.0, 0.0), b]), false))
        }
        (Some(f), None, None) => Some((coords_to_path_d(&[f]), false)),
        (None, None, None) => None,
    }
}

fn parse_coord_pair(raw: &str) -> Option<(f64, f64)> {
    let nums = parse_number_list(raw)?;
    match nums.as_slice() {
        [x, y] => Some((*x, *y)),
        [x] => Some((*x, 0.0)),
        _ => None,
    }
}

fn coords_to_path_d(coords: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, &(x, y)) in coords.iter().enumerate() {
        if i == 0 {
            d.push_str(&format!("M {} {}", format_f64(x), format_f64(y)));
        } else {
            d.push_str(&format!(" L {} {}", format_f64(x), format_f64(y)));
        }
    }
    d
}

fn parse_key_points(raw: &str) -> Option<Vec<f64>> {
    let mut parts: Vec<&str> = raw.split(';').map(str::trim).collect();
    if parts.last().is_some_and(|s| s.is_empty()) {
        parts.pop();
    }
    if parts.is_empty() {
        return None;
    }
    let vals: Vec<f64> = parts
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite() && (0.0..=1.0).contains(v)))
        .collect::<Option<Vec<f64>>>()?;
    if vals.len() < 2 {
        return None;
    }
    Some(vals)
}

fn analyze_motion_path(
    path_d: &str,
) -> Option<(
    f64,
    Vec<f64>,
    Vec<f64>,
    Vec<MotionContourLut>,
    (f64, f64),
    (f64, f64),
)> {
    let path = skia_safe::Path::from_svg(path_d)?;
    let mut measure = skia_safe::PathMeasure::new(&path, false, None);
    let mut contour_lengths = Vec::new();
    let mut total_length = 0.0_f64;

    loop {
        let len = (measure.length() as f64).max(0.0);
        contour_lengths.push(len);
        total_length += len;
        if !measure.next_contour() {
            break;
        }
    }

    let mut measure = skia_safe::PathMeasure::new(&path, false, None);
    let mut contour_luts = Vec::with_capacity(contour_lengths.len());
    let mut first_point = (0.0_f64, 0.0_f64);
    let mut first_tan = (1.0_f64, 0.0_f64);
    let mut first_set = false;

    for &clen in &contour_lengths {
        let c_first = measure
            .pos_tan(0.0)
            .map(|(p, t)| ((p.x as f64, p.y as f64), (t.x as f64, t.y as f64)));
        if !first_set {
            if let Some((fp, ft)) = c_first {
                first_point = fp;
                first_tan = ft;
                first_set = true;
            }
        }

        let steps = if clen <= 1e-9 || total_length <= 1e-9 {
            0usize
        } else {
            ((clen / total_length) * MOTION_LUT_STEPS as f64)
                .round()
                .clamp(1.0, MOTION_LUT_STEPS as f64) as usize
        };

        let mut samples = Vec::with_capacity(steps + 1);
        if steps == 0 {
            let ((px, py), (tx, ty)) = c_first.unwrap_or((first_point, first_tan));
            samples.push(MotionLutSample {
                x: px,
                y: py,
                tx,
                ty,
            });
        } else {
            for step in 0..=steps {
                let local_dist = (clen * (step as f64 / steps as f64)).clamp(0.0, clen) as f32;
                let ((px, py), (tx, ty)) = measure
                    .pos_tan(local_dist)
                    .map(|(p, t)| ((p.x as f64, p.y as f64), (t.x as f64, t.y as f64)))
                    .or(c_first)
                    .unwrap_or((first_point, first_tan));
                samples.push(MotionLutSample {
                    x: px,
                    y: py,
                    tx,
                    ty,
                });
            }
        }

        contour_luts.push(MotionContourLut {
            length: clen,
            samples,
        });

        if !measure.next_contour() {
            break;
        }
    }

    let end_point = sample_contour_luts(&contour_luts, total_length, first_point, 1.0).0;
    let segment_fracs = compute_segment_fracs(path_d, total_length);

    Some((
        total_length,
        contour_lengths,
        segment_fracs,
        contour_luts,
        first_point,
        end_point,
    ))
}

fn sample_single_contour(
    contour: &MotionContourLut,
    local_frac: f64,
    fallback_point: (f64, f64),
) -> ((f64, f64), (f64, f64)) {
    let lut = &contour.samples;
    if lut.is_empty() {
        return (fallback_point, (1.0, 0.0));
    }
    if lut.len() == 1 || contour.length <= 1e-9 {
        let s = lut[0];
        return ((s.x, s.y), (s.tx, s.ty));
    }
    let f = local_frac.clamp(0.0, 1.0) * (lut.len() - 1) as f64;
    let idx = (f.floor() as usize).min(lut.len() - 2);
    let u = (f - idx as f64).clamp(0.0, 1.0);
    let a = lut[idx];
    let b = lut[idx + 1];
    let pos = (a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u);
    // Interpolate tangents smoothly along curves, but keep sharp corner transitions crisp.
    let dot = a.tx * b.tx + a.ty * b.ty;
    let tan = if dot > 0.99 {
        (a.tx + (b.tx - a.tx) * u, a.ty + (b.ty - a.ty) * u)
    } else if u < 0.5 {
        (a.tx, a.ty)
    } else {
        (b.tx, b.ty)
    };
    (pos, tan)
}

fn sample_contour_luts(
    contour_luts: &[MotionContourLut],
    total_length: f64,
    first_point: (f64, f64),
    dist_frac: f64,
) -> ((f64, f64), (f64, f64)) {
    if contour_luts.is_empty() {
        return (first_point, (1.0, 0.0));
    }
    if total_length <= 1e-9 {
        return sample_single_contour(&contour_luts[0], 0.0, first_point);
    }

    let frac = dist_frac.clamp(0.0, 1.0);
    let mut remaining = frac * total_length;
    let last_active_idx = contour_luts
        .iter()
        .rposition(|c| c.length > 1e-9)
        .unwrap_or(contour_luts.len() - 1);

    for (idx, contour) in contour_luts.iter().enumerate() {
        if contour.length <= 1e-9 && idx != last_active_idx {
            continue;
        }
        // Half-open [0, clen) on non-final contours so disconnected `M` subpaths jump cleanly.
        if idx == last_active_idx || remaining < contour.length - 1e-9 {
            let local_frac = if contour.length > 1e-9 {
                (remaining / contour.length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return sample_single_contour(contour, local_frac, first_point);
        }
        remaining -= contour.length;
    }

    sample_single_contour(&contour_luts[last_active_idx], 1.0, first_point)
}

fn sample_lut(track: &MotionTrack, dist_frac: f64) -> ((f64, f64), (f64, f64)) {
    sample_contour_luts(
        &track.contour_luts,
        track.total_length,
        track.first_point,
        dist_frac,
    )
}

fn compute_segment_fracs(path_d: &str, total_length: f64) -> Vec<f64> {
    if total_length <= 1e-9 {
        return vec![0.0, 1.0];
    }
    let Some(cmds) = parse_normalized_path(path_d) else {
        return vec![0.0, 1.0];
    };
    let draw_count = cmds
        .iter()
        .filter(|c| !matches!(c, NormalizedPathCmd::MoveTo(..)))
        .count();
    if draw_count <= 1 {
        return vec![0.0, 1.0];
    }

    let mut fracs = Vec::with_capacity(draw_count + 1);
    fracs.push(0.0);
    let mut prefix = String::new();
    let mut first = true;
    for cmd in &cmds {
        if !first {
            prefix.push(' ');
        }
        first = false;
        append_cmd_svg(&mut prefix, cmd);
        if matches!(cmd, NormalizedPathCmd::MoveTo(..)) {
            continue;
        }
        let cum_len = skia_safe::Path::from_svg(&prefix)
            .map(|p| sum_contour_lengths(&p))
            .unwrap_or(0.0);
        fracs.push((cum_len / total_length).clamp(0.0, 1.0));
    }
    if let Some(last) = fracs.last_mut() {
        *last = 1.0;
    }
    fracs
}

fn sum_contour_lengths(path: &skia_safe::Path) -> f64 {
    let mut m = skia_safe::PathMeasure::new(path, false, None);
    let mut total = 0.0_f64;
    loop {
        total += (m.length() as f64).max(0.0);
        if !m.next_contour() {
            break;
        }
    }
    total
}

fn append_cmd_svg(out: &mut String, cmd: &NormalizedPathCmd) {
    match *cmd {
        NormalizedPathCmd::MoveTo(x, y) => {
            out.push_str(&format!("M {} {}", format_f64(x), format_f64(y)));
        }
        NormalizedPathCmd::LineTo(x, y) => {
            out.push_str(&format!("L {} {}", format_f64(x), format_f64(y)));
        }
        NormalizedPathCmd::CurveTo(x1, y1, x2, y2, x, y) => {
            out.push_str(&format!(
                "C {} {} {} {} {} {}",
                format_f64(x1),
                format_f64(y1),
                format_f64(x2),
                format_f64(y2),
                format_f64(x),
                format_f64(y)
            ));
        }
        NormalizedPathCmd::QuadTo(x1, y1, x, y) => {
            out.push_str(&format!(
                "Q {} {} {} {}",
                format_f64(x1),
                format_f64(y1),
                format_f64(x),
                format_f64(y)
            ));
        }
        NormalizedPathCmd::ArcTo {
            rx,
            ry,
            x_axis_rotation,
            large_arc,
            sweep,
            x,
            y,
        } => {
            out.push_str(&format!(
                "A {} {} {} {} {} {} {}",
                format_f64(rx.max(0.0)),
                format_f64(ry.max(0.0)),
                format_f64(x_axis_rotation),
                u8::from(large_arc),
                u8::from(sweep),
                format_f64(x),
                format_f64(y)
            ));
        }
        NormalizedPathCmd::ClosePath => out.push('Z'),
    }
}

pub fn eval_motion_sample(track: &MotionTrack, sample: SmilSample) -> Option<MotionTransformSample> {
    let progress = sample.simple_progress.clamp(0.0, 1.0);

    let dist_frac = match track.calc_mode {
        CalcMode::Paced => {
            if let Some(ref kp) = track.key_points {
                // §19.2.12: calcMode="paced" ignores keyTimes and paces along keyPoints.
                eval_scalar_keyframes(kp, CalcMode::Paced, None, None, progress)
            } else {
                progress
            }
        }
        mode => {
            let anchors: &[f64] = track
                .key_points
                .as_deref()
                .unwrap_or(&track.segment_fracs);
            eval_scalar_keyframes(
                anchors,
                mode,
                track.key_times.as_deref(),
                track.key_splines.as_deref(),
                progress,
            )
        }
    };

    let (mut pos, tan) = sample_lut(track, dist_frac);

    if track.accumulate == AccumulateMode::Sum && !track.is_to_only && sample.iteration > 0 {
        let rep = sample.iteration as f64;
        pos.0 += rep * track.end_point.0;
        pos.1 += rep * track.end_point.1;
    }

    let angle_deg = match track.rotate {
        RotateMode::None => None,
        RotateMode::Auto => {
            let len_sq = tan.0 * tan.0 + tan.1 * tan.1;
            if len_sq > 1e-12 {
                Some(tan.1.atan2(tan.0).to_degrees())
            } else {
                Some(0.0)
            }
        }
        RotateMode::AutoReverse => {
            let len_sq = tan.0 * tan.0 + tan.1 * tan.1;
            if len_sq > 1e-12 {
                Some(tan.1.atan2(tan.0).to_degrees() + 180.0)
            } else {
                Some(180.0)
            }
        }
        RotateMode::Fixed(deg) => Some(deg),
    };

    Some(MotionTransformSample {
        tx: pos.0,
        ty: pos.1,
        angle_deg,
    })
}
