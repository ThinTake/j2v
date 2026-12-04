//! `<waveform>` node — spectrum bars, smooth wave line, radial ring, glow ribbons.
//!
//! Port of `packages/core/src/nodes/waveform.ts`. Two motion sources:
//!
//! - Decoded audio (`src` file, or the file of the `<audio>` node named by
//!   `audioId`, sampled on that node's playback clock): `pcm_envelope`
//!   reproduces the TS `AudioAnalyzer` RMS branch exactly (50ms window,
//!   0.005 silence gate, `(rms * 4.2) ^ 0.75` scaling, 3dp rounding).
//!   Decoding goes through the shared `j2v-audio::AudioCache` (base dir =
//!   project directory), so any Symphonia-supported container works.
//! - `synthetic: true`: the deterministic multi-harmonic wave from the TS
//!   `AudioAnalyzer` (`synthetic_frequencies`, same math and rounding).
//!
//! Gating mirrors the TS `sampleTime` logic: synthetic wins; `audioId` with
//! an unresolvable id or undecodable file falls back to flat zeros (the TS
//! empty-analyzer zeros); undecodable `src` likewise; no source at all →
//! renders nothing (`sampleTime < 0`).
//! All four `mode`s draw with Skia primitives (rounded rects, stroked
//! paths, radial spokes) with optional gradient fills.

use std::collections::HashMap;
use std::f32::consts::PI;

use j2v_audio::{AudioCache, AudioClip};
use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use skia_safe::{
    gradient::{Colors, Gradient, Interpolation},
    Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, RRect, Rect,
};

// ---------------------------------------------------------------------------
// Attr helpers
// ---------------------------------------------------------------------------

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else if let Some(s) = v.as_str() {
            s.trim().parse::<f64>().ok()
        } else {
            None
        }
    })
}

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<bool> {
    attrs.get(key).and_then(|v| v.as_bool())
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

fn parse_color_or(s: &str, fallback: Color4f) -> Color4f {
    parse_color_opt(s).unwrap_or(fallback)
}

fn gradient_colors(attrs: &HashMap<String, serde_json::Value>) -> Option<Vec<Color4f>> {
    let arr = attrs.get("gradient")?.as_array()?;
    if arr.len() < 2 {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        out.push(parse_color_opt(v.as_str()?)?);
    }
    Some(out)
}

fn gradient_spec(colors: &[Color4f]) -> Option<Gradient<'_>> {
    if colors.len() < 2 {
        return None;
    }
    let spec = Colors::new_evenly_spaced(
        colors,
        skia_safe::TileMode::Clamp,
        Some(skia_safe::ColorSpace::new_srgb()),
    );
    Some(Gradient::new(spec, Interpolation::from_flags(1)))
}

fn linear_shader(colors: &[Color4f], x0: f32, x1: f32, y: f32) -> Option<skia_safe::Shader> {
    let grad = gradient_spec(colors)?;
    skia_safe::gradient::shaders::linear_gradient(
        (Point::new(x0, y), Point::new(x1, y)),
        &grad,
        None,
    )
}

fn radial_shader(
    colors: &[Color4f],
    cx: f32,
    cy: f32,
    inner: f32,
    outer: f32,
) -> Option<skia_safe::Shader> {
    let grad = gradient_spec(colors)?;
    skia_safe::gradient::shaders::radial_gradient((Point::new(cx, cy), outer.max(inner + 1.0)), &grad, None)
}

// ---------------------------------------------------------------------------
// Deterministic synthetic spectrum (parity with AudioAnalyzer.isSynthetic)
// ---------------------------------------------------------------------------

/// Deterministic multi-harmonic amplitudes at `time` seconds, normalized to
/// `[0.05, 1]`, rounded to 3 decimals — byte-parity with the TS synthetic
/// branch (`h1/h2/h3` harmonics, `sin(pi * i/n) * 0.6 + 0.4` weighting).
pub fn synthetic_frequencies(time: f64, num_bars: usize) -> Vec<f32> {
    let t = time as f32;
    let n = num_bars.max(1) as f32;
    (0..num_bars)
        .map(|i| {
            let fi = i as f32;
            let normalized = fi / n;
            let h1 = (t * 5.2 + fi * 0.45).sin();
            let h2 = (t * 3.1 - fi * 0.3).cos();
            let h3 = (t * 9.0 + fi * 0.8).sin() * 0.4;
            let raw = (h1 * h2 + h3).abs();
            let weight = (normalized * PI).sin() * 0.6 + 0.4;
            let amp = (raw * weight).clamp(0.05, 1.0);
            (amp * 1000.0).round() / 1000.0
        })
        .collect()
}

/// RMS envelope over decoded PCM at `time` seconds — exact port of the TS
/// `AudioAnalyzer.getFrequenciesAt` PCM branch: 50ms window centered on the
/// sample, `span / bars` stride, per-bar RMS with the 0.005 silence gate and
/// `(rms * 4.2) ^ 0.75` scaling, 3-decimal rounding. First channel only,
/// like the TS `getChannelData(0)`.
pub fn pcm_envelope(clip: &AudioClip, time: f64, num_bars: usize) -> Vec<f32> {
    let n = num_bars.max(1);
    let ch = match clip.frames.first() {
        Some(c) if !c.is_empty() => c,
        _ => return vec![0.0; n],
    };
    if time < 0.0 {
        return vec![0.0; n];
    }
    let sample_rate = clip.sample_rate as f64;
    if sample_rate <= 0.0 || time > clip.duration {
        return vec![0.0; n];
    }
    let center = (time * sample_rate).floor() as isize;
    let window = (0.05 * sample_rate).floor() as isize;
    let start = (center - window / 2).max(0) as usize;
    let end = (start as isize + window).min(ch.len() as isize) as usize;
    let span = end.saturating_sub(start);
    if span == 0 {
        return vec![0.0; n];
    }
    let step = (span / n).max(1);
    (0..n)
        .map(|i| {
            let idx = start + i * step;
            let mut sum = 0.0f64;
            let mut count = 0usize;
            for j in 0..step {
                if let Some(&s) = ch.get(idx + j) {
                    sum += (s as f64) * (s as f64);
                    count += 1;
                }
            }
            let rms = if count > 0 { (sum / count as f64).sqrt() } else { 0.0 };
            if rms < 0.005 {
                0.0
            } else {
                ((rms * 4.2).powf(0.75).clamp(0.0, 1.0) * 1000.0).round() as f32 / 1000.0
            }
        })
        .collect()
}

fn num_bars(attrs: &HashMap<String, serde_json::Value>) -> usize {
    attr_f64(attrs, "bars")
        .map(|v| v as usize)
        .unwrap_or(36)
        .clamp(1, 256)
}

/// Finds an audio node by id in the active-node map (keys are node ids —
/// plain, like the TS `key.endsWith(`::${audioId}`)` match on plain ids).
fn find_audio_node<'a>(
    active_nodes: Option<&HashMap<String, &'a ActiveNodeState<'a>>>,
    audio_id: &str,
) -> Option<&'a ActiveNodeState<'a>> {
    let map = active_nodes?;
    if let Some(st) = map.get(audio_id) {
        return Some(*st);
    }
    for (key, st) in map.iter() {
        if key.ends_with(&format!("/{audio_id}")) || key.ends_with(&format!("::{audio_id}")) {
            return Some(*st);
        }
    }
    None
}

/// Resolves per-bar amplitudes for a frame. `None` means silent/blank (draw
/// nothing, mirroring `sampleTime < 0`); `Some(zeros)` means draw the flat
/// `minHeight` floor (mirrors zero PCM / undecodable sources with an active
/// clock).
pub fn waveform_values(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
    active_nodes: Option<&HashMap<String, &ActiveNodeState<'_>>>,
    audio_cache: &AudioCache,
) -> Option<Vec<f32>> {
    let n = num_bars(attrs);
    if attr_bool(attrs, "synthetic").unwrap_or(false) {
        return Some(synthetic_frequencies(local_time.max(0.0), n));
    }
    // `audioId` binding: sample the referenced audio node on its playback
    // clock (its node-local time plus `offset`), mirroring the TS
    // `currentPlaybackTime` lookup. Unresolvable id or undecodable file →
    // flat zeros (the TS empty-analyzer zeros, after its console warning).
    if let Some(id) = attr_str(attrs, "audioId").map(str::trim).filter(|s| !s.is_empty()) {
        match find_audio_node(active_nodes, id) {
            Some(st) => {
                let audio_attrs = &st.node.node.attrs;
                let src = audio_attrs.get("src").and_then(|v| v.as_str()).unwrap_or("");
                let clock = st.local_time.max(0.0)
                    + j2v_audio::parse_offset(audio_attrs.get("offset"), 30);
                match audio_cache.get_native(src) {
                    Ok(clip) => return Some(pcm_envelope(&clip, clock, n)),
                    Err(_) => return Some(vec![0.0; n]),
                }
            }
            None => return Some(vec![0.0; n]),
        }
    }
    // `src`: decode once via the shared cache, sample at node-local time.
    if let Some(src) = attr_str(attrs, "src").map(str::trim).filter(|s| !s.is_empty()) {
        match audio_cache.get_native(src) {
            Ok(clip) => return Some(pcm_envelope(&clip, local_time.max(0.0), n)),
            Err(_) => return Some(vec![0.0; n]),
        }
    }
    None
}

pub fn waveform_mode(attrs: &HashMap<String, serde_json::Value>) -> &str {
    match attr_str(attrs, "mode") {
        Some("wave") | Some("radial") | Some("glow-line") => attr_str(attrs, "mode").unwrap(),
        _ => "bars",
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn fill_paint(color: Color4f, shader: Option<skia_safe::Shader>) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Fill);
    p.set_anti_alias(true);
    if let Some(s) = shader {
        p.set_shader(s);
    } else {
        p.set_color4f(color, None);
    }
    p
}

fn stroke_paint(color: Color4f, shader: Option<skia_safe::Shader>, width: f32) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Stroke);
    p.set_stroke_width(width.max(0.5));
    p.set_stroke_cap(skia_safe::PaintCap::Round);
    p.set_stroke_join(skia_safe::PaintJoin::Round);
    p.set_anti_alias(true);
    if let Some(s) = shader {
        p.set_shader(s);
    } else {
        p.set_color4f(color, None);
    }
    p
}

/// Renders a `<waveform>` node into `rect` (local node space).
/// `active_nodes` resolves `audioId` bindings; `audio_cache` decodes `src`
/// and bound-audio files once and reuses the PCM across frames.
pub fn render_waveform_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    active_nodes: Option<&HashMap<String, &ActiveNodeState<'_>>>,
    audio_cache: &AudioCache,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let values = match waveform_values(attrs, active_state.local_time, active_nodes, audio_cache) {
        Some(v) => v,
        None => return,
    };
    if values.is_empty() {
        return;
    }
    let num_bars = values.len();

    let mode = waveform_mode(attrs);
    let gap = attr_f64(attrs, "gap").map(|v| v as f32).unwrap_or(4.0).max(0.0);
    let radius = attr_f64(attrs, "radius").map(|v| v as f32).unwrap_or(4.0).max(0.0);
    let mirror = attr_bool(attrs, "mirror").unwrap_or(true);
    let stroke_width = attr_f64(attrs, "strokeWidth").map(|v| v as f32).unwrap_or(3.0).max(0.5);
    let inner_radius = attr_f64(attrs, "innerRadius").map(|v| v as f32).unwrap_or(50.0).max(0.0);
    let min_height = attr_f64(attrs, "minHeight").map(|v| v as f32).unwrap_or(4.0).max(0.0);
    let max_height = attr_f64(attrs, "maxHeight")
        .map(|v| v as f32)
        .unwrap_or(h * 0.85)
        .max(1.0);
    let color = parse_color_or(
        attr_str(attrs, "color").unwrap_or("#38bdf8"),
        Color4f::new(0.22, 0.74, 0.97, 1.0),
    );
    let grad = gradient_colors(attrs);

    match mode {
        // -- Spectrum bars (mirrored around center, or bottom-anchored) --
        "bars" => {
            let total_gaps = (num_bars.saturating_sub(1)) as f32 * gap;
            let bar_w = ((w - total_gaps) / num_bars as f32).max(2.0);
            let center_y = h / 2.0;
            let shader = grad.as_ref().and_then(|c| linear_shader(c, 0.0, w, center_y));
            for (i, amp) in values.iter().enumerate() {
                let x = i as f32 * (bar_w + gap);
                let bar_h = min_height.max(*amp * max_height);
                let y = if mirror { center_y - bar_h / 2.0 } else { h - bar_h };
                let r = radius.min(bar_w / 2.0).min(bar_h / 2.0);
                let rrect = RRect::new_rect_xy(Rect::from_xywh(x, y, bar_w, bar_h), r, r);
                canvas.draw_rrect(rrect, &fill_paint(color, shader.clone()));
            }
        }
        // -- Continuous smooth wave line (alternating-sign offsets, quad smoothing) --
        "wave" => {
            if num_bars < 2 {
                return;
            }
            let center_y = h / 2.0;
            let step = w / (num_bars - 1) as f32;
            let pts: Vec<(f32, f32)> = values
                .iter()
                .enumerate()
                .map(|(i, amp)| {
                    let x = i as f32 * step;
                    let offset = if *amp == 0.0 {
                        0.0
                    } else {
                        (if i % 2 == 0 { 1.0 } else { -1.0 }) * (*amp * (max_height / 2.0))
                    };
                    (x, center_y - offset)
                })
                .collect();
            let shader = grad.as_ref().and_then(|c| linear_shader(c, 0.0, w, center_y));
            let mut b = PathBuilder::new();
            b.move_to((pts[0].0, pts[0].1));
            for win in pts.windows(2) {
                let (p0, p1) = (win[0], win[1]);
                let cp_x = (p0.0 + p1.0) / 2.0;
                b.quad_to((p0.0, p0.1), (cp_x, (p0.1 + p1.1) / 2.0));
            }
            let last = pts[num_bars - 1];
            b.line_to((last.0, last.1));
            canvas.draw_path(&b.detach(), &stroke_paint(color, shader, stroke_width));
        }
        // -- Radial voice ring (round-capped spokes from innerRadius) --
        "radial" => {
            let cx = w / 2.0;
            let cy = h / 2.0;
            let angle_step = (PI * 2.0) / num_bars as f32;
            let thickness = ((2.0 * PI * inner_radius) / num_bars as f32 - gap).max(2.0);
            let shader = grad
                .as_ref()
                .and_then(|c| radial_shader(c, cx, cy, inner_radius, w.min(h) / 2.0));
            for (i, amp) in values.iter().enumerate() {
                let angle = i as f32 * angle_step - PI / 2.0;
                let len = min_height.max(*amp * (max_height / 2.0));
                let (dx, dy) = (angle.cos(), angle.sin());
                let mut b = PathBuilder::new();
                b.move_to((cx + dx * inner_radius, cy + dy * inner_radius));
                b.line_to((cx + dx * (inner_radius + len), cy + dy * (inner_radius + len)));
                canvas.draw_path(&b.detach(), &stroke_paint(color, shader.clone(), thickness));
            }
        }
        // -- Glow line (three phase-offset Siri-style ribbons) --
        _ => {
            let center_y = h / 2.0;
            let t = active_state.local_time.max(0.0) as f32;
            let shader = grad.as_ref().and_then(|c| linear_shader(c, 0.0, w, center_y));
            let ribbons = [
                (0.0f32, 1.0f32, 0.9f32, 1.0f32),
                (1.2f32, 0.7f32, 0.5f32, 0.8f32),
                (2.4f32, 0.4f32, 0.3f32, 0.6f32),
            ];
            for (phase, scale, alpha, wscale) in ribbons {
                let mut ribbon_color = color;
                ribbon_color.a *= alpha;
                let mut b = PathBuilder::new();
                let mut first = true;
                let mut x = 0.0f32;
                while x <= w {
                    let progress = if w > 0.0 { x / w } else { 0.0 };
                    // Smoothly interpolate between adjacent bars (the JS node
                    // steps per-bar, which reads as stairs at 4px sampling;
                    // interpolation keeps the same motion, minus the aliasing).
                    let fpos = (progress * (num_bars - 1) as f32).clamp(0.0, (num_bars - 1) as f32);
                    let i0 = (fpos.floor() as usize).min(num_bars - 1);
                    let i1 = (i0 + 1).min(num_bars - 1);
                    let amp = values[i0] + (values[i1] - values[i0]) * (fpos - i0 as f32);
                    let envelope = (progress * PI).sin();
                    let y = center_y
                        + (progress * 12.0 + t * 6.0 + phase).sin()
                            * amp
                            * (max_height / 2.0)
                            * envelope
                            * scale;
                    if first {
                        b.move_to((x, y));
                        first = false;
                    } else {
                        b.line_to((x, y));
                    }
                    x += 4.0;
                }
                canvas.draw_path(
                    &b.detach(),
                    &stroke_paint(ribbon_color, shader.clone(), stroke_width * wscale),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    fn read_rgba(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (w, h) = (surface.width(), surface.height());
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (w * 4) as usize;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)));
        buf
    }

    fn resolved_node() -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "waveform"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "waveform".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn render_pixels(
        w: i32,
        h: i32,
        attrs_map: &HashMap<String, serde_json::Value>,
        local_time: f64,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let audio_cache = AudioCache::new();
        render_waveform_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, w as f32, h as f32),
            attrs_map,
            None,
            &st,
            None,
            &audio_cache,
        );
        read_rgba(&mut surface)
    }

    fn empty_audio_cache() -> AudioCache {
        AudioCache::new()
    }

    fn synth_attrs(mode: &str) -> HashMap<String, serde_json::Value> {
        attrs(&[
            ("mode", serde_json::json!(mode)),
            ("synthetic", serde_json::json!(true)),
            ("bars", serde_json::json!(36)),
            ("color", serde_json::json!("#38bdf8")),
        ])
    }

    #[test]
    fn test_synthetic_values_match_js_math() {
        // t=0, i=0: h1=0, h2=1, h3=0 → raw=0 → clamped floor 0.05.
        let v = synthetic_frequencies(0.0, 36);
        assert_eq!(v.len(), 36);
        assert!((v[0] - 0.05).abs() < 1e-6, "floor, got {}", v[0]);
        for x in &v {
            assert!(*x >= 0.05 && *x <= 1.0, "range, got {x}");
            // 3-decimal rounding.
            assert!(((x * 1000.0).round() - x * 1000.0).abs() < 1e-3);
        }
        // Deterministic across calls.
        assert_eq!(v, synthetic_frequencies(0.0, 36));
        // Varies with time.
        assert_ne!(v, synthetic_frequencies(1.7, 36));
    }

    #[test]
    fn test_synthetic_spot_value_against_js_formula() {
        // Hand-computed via the TS expression at t=1.0, i=5, n=36.
        let t = 1.0f64;
        let i = 5usize;
        let n = 36.0f64;
        let h1 = (t * 5.2 + i as f64 * 0.45).sin();
        let h2 = (t * 3.1 - i as f64 * 0.3).cos();
        let h3 = (t * 9.0 + i as f64 * 0.8).sin() * 0.4;
        let raw = (h1 * h2 + h3).abs();
        let weight = ((i as f64 / n) * std::f64::consts::PI).sin() * 0.6 + 0.4;
        let expected = ((raw * weight).clamp(0.05, 1.0) * 1000.0).round() / 1000.0;
        let v = synthetic_frequencies(1.0, 36);
        assert!((v[5] as f64 - expected).abs() < 1e-6, "got {} want {expected}", v[5]);
    }

    #[test]
    fn test_sample_source_gating_matches_js() {
        let cache = empty_audio_cache();
        // No synthetic, no src → blank (None), like sampleTime < 0.
        assert!(waveform_values(&attrs(&[]), 1.0, None, &cache).is_none());
        // Unresolvable audioId → flat zeros (TS warns, empty analyzer → zeros).
        let missing = waveform_values(
            &attrs(&[("audioId", serde_json::json!("nope"))]),
            1.0,
            None,
            &cache,
        )
        .unwrap();
        assert!(missing.iter().all(|&x| x == 0.0));
        // Undecodable src → flat zeros (renders the minHeight floor).
        let flat = waveform_values(
            &attrs(&[("src", serde_json::json!("/nonexistent/a.mp3"))]),
            1.0,
            None,
            &cache,
        )
        .unwrap();
        assert!(flat.iter().all(|&x| x == 0.0));
        // synthetic → live values.
        let live = waveform_values(
            &attrs(&[("synthetic", serde_json::json!(true))]),
            1.0,
            None,
            &cache,
        )
        .unwrap();
        assert!(live.iter().any(|&x| x > 0.05));
    }

    #[test]
    fn test_pcm_envelope_matches_js_scaling() {
        // Constant 0.1 PCM: rms=0.1 → min(1, (0.1*4.2)^0.75) ≈ 0.522.
        let clip = AudioClip::constant(44100, 1, 1.0, 0.1);
        let v = pcm_envelope(&clip, 0.5, 32);
        assert_eq!(v.len(), 32);
        let expected = ((0.1f64 * 4.2).powf(0.75) * 1000.0).round() / 1000.0;
        for x in &v {
            assert!((*x as f64 - expected).abs() < 1e-6, "got {x} want {expected}");
        }
        // Loud constant clamps to 1.
        let loud = pcm_envelope(&AudioClip::constant(44100, 1, 1.0, 0.9), 0.5, 8);
        assert!(loud.iter().all(|&x| x == 1.0));
        // Digital silence → zeros (below the 0.005 gate).
        let silent = pcm_envelope(&AudioClip::constant(44100, 1, 1.0, 0.0), 0.5, 8);
        assert!(silent.iter().all(|&x| x == 0.0));
        // Out-of-range clocks → zeros, like the TS guards.
        assert!(pcm_envelope(&clip, -1.0, 8).iter().all(|&x| x == 0.0));
        assert!(pcm_envelope(&clip, 5.0, 8).iter().all(|&x| x == 0.0));
        // Deterministic.
        assert_eq!(v, pcm_envelope(&clip, 0.5, 32));
    }

    #[test]
    fn test_audio_id_binds_to_audio_node_clock() {
        use j2v_timeline::query::ActiveNodeState as ANS;
        let cache = AudioCache::new();
        cache.insert("groove", AudioClip::sine(44100, 1, 4.0, 440.0));
        let mut audio_attrs = HashMap::new();
        audio_attrs.insert("src".to_string(), serde_json::json!("groove"));
        let audio_node = j2v_types::Node {
            tag: "audio".to_string(),
            id: Some("groove".to_string()),
            attrs: audio_attrs,
            ..Default::default()
        };
        let audio_resolved = j2v_timeline::types::ResolvedNode {
            id: Some("groove".to_string()),
            tag: "audio".to_string(),
            resolved_start: 0.0,
            resolved_end: 4.0,
            node: audio_node,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let audio_state = ANS {
            node: &audio_resolved,
            local_time: 1.25,
            progress: 0.3,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut map = HashMap::new();
        map.insert("groove".to_string(), &audio_state);
        let a = attrs(&[("audioId", serde_json::json!("groove")), ("bars", serde_json::json!(24))]);
        let bound = waveform_values(&a, 0.0, Some(&map), &cache).unwrap();
        // Clock comes from the audio node (1.25s), not the waveform's own time.
        let direct = pcm_envelope(&AudioClip::sine(44100, 1, 4.0, 440.0), 1.25, 24);
        assert_eq!(bound, direct);
        assert!(bound.iter().any(|&x| x > 0.0), "sine must carry energy");
    }

    #[test]
    fn test_all_modes_draw_animate_and_deterministic() {
        for mode in ["bars", "wave", "radial", "glow-line"] {
            let a = synth_attrs(mode);
            let early = render_pixels(400, 200, &a, 0.2);
            let late = render_pixels(400, 200, &a, 1.9);
            assert!(early.iter().any(|&v| v > 0), "mode {mode} must draw");
            assert_ne!(early, late, "mode {mode} must animate");
            assert_eq!(late, render_pixels(400, 200, &a, 1.9), "mode {mode} deterministic");
        }
    }

    #[test]
    fn test_blank_and_flat_and_mirror_variants() {
        // Blank: nothing drawn.
        let px = render_pixels(300, 120, &attrs(&[]), 1.0);
        assert!(px.iter().all(|&v| v == 0));
        // Flat src: minHeight floor still draws.
        let flat = render_pixels(
            300,
            120,
            &attrs(&[("src", serde_json::json!("a.mp3")), ("bars", serde_json::json!(24))]),
            1.0,
        );
        assert!(flat.iter().any(|&v| v > 0));
        // Bottom-anchored + gradient + unknown mode falls back to bars.
        let variants = render_pixels(
            300,
            120,
            &attrs(&[
                ("synthetic", serde_json::json!(true)),
                ("mode", serde_json::json!("bogus")),
                ("mirror", serde_json::json!(false)),
                ("gradient", serde_json::json!(["#38bdf8", "#c084fc"])),
            ]),
            1.0,
        );
        assert!(variants.iter().any(|&v| v > 0));
        // Empty rect is a no-op (no panic).
        let empty = render_pixels(64, 64, &synth_attrs("bars"), 1.0);
        assert!(empty.iter().any(|&v| v > 0));
        let mut surface = surfaces::raster_n32_premul((64, 64)).unwrap();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_waveform_node(
            surface.canvas(),
            Rect::from_xywh(0.0, 0.0, 0.0, 10.0),
            &synth_attrs("radial"),
            None,
            &st,
            None,
            &empty_audio_cache(),
        );
    }
}
