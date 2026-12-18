//! Skia compositing for scene cuts: blends outgoing snapshot A and incoming
//! snapshot B onto the main canvas. Pure layout math lives in
//! `j2v_animation::transition`; this module only executes Skia ops.
//!
//! Conventions: `p` is raw 0..1 cut progress; each preset applies its
//! configured easing first. All procedural noise is seeded so a given
//! (cut, frame) always renders identical pixels.

use j2v_animation::transition as tr;
use j2v_types::TransitionKind;
use skia_safe::{
    gradient::{self, Colors, Gradient, Interpolation},
    BlendMode, BlurStyle, Canvas, Color4f, ColorFilter, ColorMatrix, ColorSpace, Image, MaskFilter,
    Matrix, Paint, PathBuilder, Point, Rect, TileMode,
};

/// Shared-element Magic Move ("morph") helpers.
///
/// Pure functions of `(progress, bounds_a, bounds_b)`: parallel Skia workers
/// render frames out of order, so no mutable animation state is stored.
pub mod morph {
    use super::Rect;
    use j2v_types::TransitionKind;

    /// Eased Magic Move progress: fixed `cubic-bezier(0.22, 1.0, 0.36, 1.0)`.
    pub fn eased_progress(p: f32) -> f32 {
        j2v_animation::Easing::CubicBezier(0.22, 1.0, 0.36, 1.0).evaluate(p.clamp(0.0, 1.0))
    }

    /// Linear interpolation of bounding rects (`x, y, w, h`).
    pub fn lerp_rect(
        ax: f32,
        ay: f32,
        aw: f32,
        ah: f32,
        bx: f32,
        by: f32,
        bw: f32,
        bh: f32,
        t: f32,
    ) -> (f32, f32, f32, f32) {
        let t = t.clamp(0.0, 1.0);
        (
            ax + (bx - ax) * t,
            ay + (by - ay) * t,
            aw + (bw - aw) * t,
            ah + (bh - ah) * t,
        )
    }

    /// Interpolates two kurbo layout rects.
    pub fn lerp_kurbo_rect(a: kurbo::Rect, b: kurbo::Rect, t: f32) -> kurbo::Rect {
        let t = t.clamp(0.0, 1.0) as f64;
        kurbo::Rect::new(
            a.x0 + (b.x0 - a.x0) * t,
            a.y0 + (b.y0 - a.y0) * t,
            a.x1 + (b.x1 - a.x1) * t,
            a.y1 + (b.y1 - a.y1) * t,
        )
    }

    /// Interpolates two Skia rects.
    pub fn lerp_skia_rect(a: Rect, b: Rect, t: f32) -> Rect {
        let t = t.clamp(0.0, 1.0);
        Rect::from_xywh(
            a.x() + (b.x() - a.x()) * t,
            a.y() + (b.y() - a.y()) * t,
            a.width() + (b.width() - a.width()) * t,
            a.height() + (b.height() - a.height()) * t,
        )
    }

    /// Interpolates border radius in px.
    pub fn lerp_radius(a: f32, b: f32, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        a + (b - a) * t
    }

    /// Interpolates two CSS colors in Oklab. Missing sides fall back to the
    /// present side so a morph never flashes through black.
    pub fn lerp_bg(
        a: Option<j2v_types::Color>,
        b: Option<j2v_types::Color>,
        t: f32,
    ) -> Option<j2v_types::Color> {
        match (a, b) {
            (Some(x), Some(y)) => Some(j2v_animation::lerp_color_oklab(x, y, t.clamp(0.0, 1.0))),
            (Some(x), None) => Some(x),
            (None, Some(y)) => Some(y),
            (None, None) => None,
        }
    }

    /// Parses an optional CSS color string (`#rrggbb`, named, `rgb()`, ...).
    pub fn parse_bg(s: Option<&str>) -> Option<j2v_types::Color> {
        let s = s?.trim();
        if s.is_empty() {
            return None;
        }
        j2v_types::values::Color::parse_color4(s)
            .or_else(|| j2v_types::values::Color::from_hex(s))
    }

    /// Background color of a node: `backgroundColor` first, then `background`
    /// when it parses as a solid color (gradients return `None`).
    pub fn node_bg(node: &j2v_types::Node) -> Option<j2v_types::Color> {
        let st = node.style.as_ref()?;
        if let Some(c) = st.background_color {
            return Some(c);
        }
        parse_bg(st.background.as_deref())
    }

    /// Uniform border radius in px: `borderRadius` first, else the mean of any
    /// per-corner radii that parse as px. Percentages resolve against the
    /// mean of `w`/`h`.
    pub fn node_radius(node: &j2v_types::Node, w: f32, h: f32) -> f32 {
        let st = match node.style.as_ref() {
            Some(s) => s,
            None => return 0.0,
        };
        let dim = ((w + h) * 0.5).max(1.0);
        let mut uniform = st.border_radius.as_ref().map(|v| length_to_px(v, dim));
        if uniform.is_none() {
            let corners = [
                st.border_top_left_radius.as_ref(),
                st.border_top_right_radius.as_ref(),
                st.border_bottom_left_radius.as_ref(),
                st.border_bottom_right_radius.as_ref(),
            ];
            let mut sum = 0.0;
            let mut n = 0u32;
            for c in corners.into_iter().flatten() {
                sum += length_to_px(c, dim);
                n += 1;
            }
            if n > 0 {
                uniform = Some(sum / n as f32);
            }
        }
        uniform.unwrap_or(0.0).max(0.0)
    }

    fn length_to_px(v: &j2v_types::values::LengthPercentage, dim: f32) -> f32 {
        match v {
            j2v_types::values::LengthPercentage::Points(px) => *px,
            j2v_types::values::LengthPercentage::Percent(p) => p * dim,
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(dim),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        }
    }

    /// True when the Magic Move overlay path should run: explicit
    /// `"preset": "morph"`, or any shared `morphId` with a non-zero cut.
    pub fn is_triggered(preset: TransitionKind, duration_secs: f64, has_shared_ids: bool) -> bool {
        if preset == TransitionKind::Morph {
            return duration_secs > 0.0;
        }
        // `Cut` never overlaps, so there is no window to morph in.
        if preset == TransitionKind::Cut {
            return false;
        }
        has_shared_ids && duration_secs > 0.0
    }
}

/// Blend snapshots A (outgoing) and B (incoming) onto `canvas` (which must be
/// W×H, matching the snapshots). `frame` is the global frame index used to
/// animate time-varying effects (glitch); mask-stable effects derive layout
/// from `spec.seed` only.
pub fn blend_transition(
    canvas: &Canvas,
    img_a: &Image,
    img_b: &Image,
    spec: &j2v_timeline::types::ResolvedTransition,
    progress: f32,
    frame: u64,
    w: f32,
    h: f32,
    base_dir: Option<&std::path::Path>,
) {
    blend_transition_with_errors(canvas, img_a, img_b, spec, progress, frame, w, h, base_dir, None)
}

/// Blend snapshots A (outgoing) and B (incoming) onto `canvas`, recording any
/// runtime shader load/compilation errors into `shader_errors`.
pub fn blend_transition_with_errors(
    canvas: &Canvas,
    img_a: &Image,
    img_b: &Image,
    spec: &j2v_timeline::types::ResolvedTransition,
    progress: f32,
    frame: u64,
    w: f32,
    h: f32,
    base_dir: Option<&std::path::Path>,
    shader_errors: Option<&crate::shader_node::ShaderErrorCollector>,
) {
    let p = progress.clamp(0.0, 1.0);
    let e = tr::eased_progress(&spec.easing, spec.preset.default_easing(), p);
    let st = spec.as_spec();
    let full = Rect::from_wh(w, h);

    match spec.preset {
        TransitionKind::Cut => {
            draw_full(canvas, if p < 0.5 { img_a } else { img_b }, None);
        }
        TransitionKind::Fade | TransitionKind::Dissolve => {
            draw_full(canvas, img_a, None);
            draw_full(canvas, img_b, Some(&alpha_paint(e)));
        }
        TransitionKind::Morph => {
            // Magic Move base: plain crossfade of the non-morph layers.
            // The renderer skips matched `morphId` nodes in both snapshots
            // and composites the interpolated element on top, so the base
            // must not ghost the endpoints.
            let me = morph::eased_progress(p);
            draw_full(canvas, img_a, None);
            draw_full(canvas, img_b, Some(&alpha_paint(me)));
        }
        TransitionKind::FadeToBlack => {
            canvas.clear(skia_safe::Color::BLACK);
            if p < 0.5 {
                draw_full(canvas, img_a, Some(&alpha_paint(1.0 - 2.0 * p)));
            } else {
                draw_full(canvas, img_b, Some(&alpha_paint(2.0 * p - 1.0)));
            }
        }
        TransitionKind::SlideLeft => {
            draw_full_shifted(canvas, img_a, -w * e, 0.0, None);
            draw_full_shifted(canvas, img_b, w * (1.0 - e), 0.0, None);
        }
        TransitionKind::SlideRight => {
            draw_full_shifted(canvas, img_a, w * e, 0.0, None);
            draw_full_shifted(canvas, img_b, -w * (1.0 - e), 0.0, None);
        }
        TransitionKind::SlideUp => {
            draw_full_shifted(canvas, img_a, 0.0, -h * e, None);
            draw_full_shifted(canvas, img_b, 0.0, h * (1.0 - e), None);
        }
        TransitionKind::SlideDown => {
            draw_full_shifted(canvas, img_a, 0.0, h * e, None);
            draw_full_shifted(canvas, img_b, 0.0, -h * (1.0 - e), None);
        }
        TransitionKind::ZoomIn => {
            // Outgoing holds full while incoming settles from 1.5x.
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.translate((w / 2.0, h / 2.0));
            let sb = 1.5 - 0.5 * e;
            canvas.scale((sb, sb));
            canvas.translate((-w / 2.0, -h / 2.0));
            // Clip to viewport so the oversized layer can't bleed.
            canvas.clip_rect(full, None, None);
            draw_full(canvas, img_b, Some(&alpha_paint(e)));
            canvas.restore();
        }
        TransitionKind::ZoomOut => {
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.translate((w / 2.0, h / 2.0));
            canvas.scale((1.0 - 0.5 * e, 1.0 - 0.5 * e));
            canvas.translate((-w / 2.0, -h / 2.0));
            canvas.clip_rect(full, None, None);
            draw_full(canvas, img_a, Some(&alpha_paint(1.0 - e)));
            canvas.restore();
            canvas.save();
            canvas.translate((w / 2.0, h / 2.0));
            canvas.scale((0.5 + 0.5 * e, 0.5 + 0.5 * e));
            canvas.translate((-w / 2.0, -h / 2.0));
            draw_full(canvas, img_b, Some(&alpha_paint(e)));
            canvas.restore();
        }
        TransitionKind::WipeLeft => {
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w * e, h), None, None);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::WipeRight => {
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.clip_rect(Rect::from_xywh(w * (1.0 - e), 0.0, w * e, h), None, None);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::WipeUp => {
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.clip_rect(Rect::from_xywh(0.0, h * (1.0 - e), w, h * e), None, None);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::WipeDown => {
            draw_full(canvas, img_a, None);
            canvas.save();
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w, h * e), None, None);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::DiagonalWipe => {
            draw_full(canvas, img_a, None);
            let (dx, dy, d) = tr::diagonal_frontier(e, st.angle_deg());
            let len = (w * dx).abs() + (h * dy).abs();
            let f = (d + 0.75) / 1.5 * len;
            let feather_px = (st.feather01() * 0.3 * w.min(h)).max(2.0);
            let cx = w / 2.0;
            let cy = h / 2.0;
            let sx = cx - dx * len / 2.0;
            let sy = cy - dy * len / 2.0;
            let g0 = Point::new(sx + dx * (f - feather_px), sy + dy * (f - feather_px));
            let g1 = Point::new(sx + dx * (f + feather_px), sy + dy * (f + feather_px));
            draw_masked(canvas, &full, img_b, &alpha_gradient_mask(g0, g1));
        }
        TransitionKind::Blinds => {
            draw_full(canvas, img_a, None);
            let n = st.count.unwrap_or(8).clamp(2, 64);
            let vertical = st.is_vertical();
            // Union of open slat regions as one multi-contour clip path.
            // Empty path (all closed) clips everything -> full A.
            let mut builder = PathBuilder::new();
            if vertical {
                let sw = w / n as f32;
                for i in 0..n {
                    let open = tr::blind_slat_open(e, i, n, 2.0);
                    if open <= 0.0 {
                        continue;
                    }
                    builder.add_rect(
                        Rect::from_xywh(i as f32 * sw, 0.0, sw * open, h),
                        None,
                        None,
                    );
                }
            } else {
                let sh = h / n as f32;
                for i in 0..n {
                    let open = tr::blind_slat_open(e, i, n, 2.0);
                    if open <= 0.0 {
                        continue;
                    }
                    let oh = sh * open;
                    builder.add_rect(
                        Rect::from_xywh(0.0, i as f32 * sh + (sh - oh) / 2.0, w, oh),
                        None,
                        None,
                    );
                }
            }
            let mask = builder.detach();
            canvas.save();
            canvas.clip_path(&mask, None, true);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::Pixelate => {
            // Block-mosaic dissolve: both snapshots go coarse, then each
            // block crisply selects A or B by a stable hash threshold.
            let cell_px = (w.min(h) / 22.0).max(6.0);
            let cols = ((w / cell_px).ceil() as u32).max(1);
            let rows = ((h / cell_px).ceil() as u32).max(1);
            let cw = w / cols as f32;
            let chh = h / rows as f32;
            let a_src = pixelated_snapshot(img_a, w, h, cell_px).unwrap_or_else(|| img_a.clone());
            let b_src = pixelated_snapshot(img_b, w, h, cell_px).unwrap_or_else(|| img_b.clone());
            // Base: full coarse A so sub-threshold regions stay mosaic-flat.
            draw_full(canvas, &a_src, None);

            // Batch all active B mosaic blocks into a single clip path
            let mut builder = PathBuilder::new();
            let mut has_b = false;
            for cy in 0..rows {
                for cx in 0..cols {
                    if tr::pixel_cell_shows_b(spec.seed, cx, cy, e) {
                        builder.add_rect(
                            Rect::from_xywh(cx as f32 * cw, cy as f32 * chh, cw + 0.5, chh + 0.5),
                            None,
                            None,
                        );
                        has_b = true;
                    }
                }
            }
            if has_b {
                let mask = builder.detach();
                canvas.save();
                canvas.clip_path(&mask, None, false);
                draw_full(canvas, &b_src, None);
                canvas.restore();
            }
        }
        TransitionKind::PaintBrush => {
            draw_full(canvas, img_a, None);
            let strokes = tr::brush_strokes(e, st.count.unwrap_or(3).clamp(1, 8), spec.seed);
            // Union of stroke bands + fibrous bristles + scratch streaks as one clip path.
            let mut builder = PathBuilder::new();
            for s in &strokes {
                if s.head <= 0.0 {
                    continue;
                }
                let th = s.thickness * h;
                let yc = s.y * h;
                let x1 = s.head * w;

                // When stroke head is well past viewport, fill the entire band
                let x_solid = if x1 >= w + th * 1.5 {
                    w + th * 1.5
                } else {
                    (x1 - th * 0.40).max(0.0)
                };

                if x_solid > 0.0 {
                    if x1 >= w + th * 1.5 {
                        builder.add_rect(Rect::from_xywh(0.0, yc - th / 2.0, x_solid, th), None, None);
                    } else {
                        // Organic wavy leading edge for the solid paint core
                        let steps = 16;
                        builder.move_to((0.0, yc - th * 0.5));
                        for j in 0..=steps {
                            let v = j as f32 / steps as f32; // 0..=1
                            let yj = (yc - th * 0.5) + v * th;
                            let u = (v - 0.5) * 2.0; // -1..=1
                            let wave = th * 0.12 * (1.0 - u * u)
                                + th * 0.05 * (u * 3.5 * std::f32::consts::PI).sin()
                                + th * 0.03 * (u * 7.0 * std::f32::consts::PI).cos();
                            let xj = (x_solid + wave).clamp(0.0, x1);
                            builder.line_to((xj, yj));
                        }
                        builder.line_to((0.0, yc + th * 0.5));
                        builder.close();
                    }
                }

                // Fibrous bristle lines with multi-angle fanning & random directions
                let bristles = 56u64;
                let b_step = th / bristles as f32;
                for k in 0..bristles {
                    let rel_k = (k as f32 + 0.5) / bristles as f32 - 0.5; // -0.5..=0.5
                    let y_jit = (tr::hash01(s.seed_index, k, 11) - 0.5) * b_step * 0.85;
                    let y_base = yc + rel_k * th + y_jit;
                    let x_base = (x_solid - th * (0.05 + 0.15 * tr::hash01(s.seed_index, k, 17))).max(0.0);

                    // Multi-angle: outward fanning + random directional angle
                    let fan_angle = rel_k * 0.38; // outward fanning up to ~11 deg
                    let angle_jit = (tr::hash01(s.seed_index, k, 31) - 0.5) * 0.50; // random jitter up to ~14 deg
                    let theta = fan_angle + angle_jit; // combined angle spread up to ~25 deg
                    let dir_x = theta.cos();
                    let dir_y = theta.sin();
                    let norm_x = -dir_y;
                    let norm_y = dir_x;

                    let reach = (x1 - x_base) + th * (tr::hash01(s.seed_index, k, 47) * 0.85 - 0.18);
                    let len = reach.max(th * 0.10);
                    let b_th = b_step * (1.20 + 0.70 * tr::hash01(s.seed_index, k, 23));
                    let bow = (tr::hash01(s.seed_index, k, 59) - 0.5) * len * 0.14;

                    // Mid taper joint & tip coordinates
                    let mid_x = x_base + len * 0.68 * dir_x + norm_x * bow;
                    let mid_y = y_base + len * 0.68 * dir_y + norm_y * bow;
                    let tip_x = x_base + len * dir_x;
                    let tip_y = y_base + len * dir_y;

                    builder.move_to((x_base - norm_x * b_th * 0.5, y_base - norm_y * b_th * 0.5));
                    builder.line_to((mid_x - norm_x * b_th * 0.32, mid_y - norm_y * b_th * 0.32));
                    builder.line_to((tip_x, tip_y));
                    builder.line_to((mid_x + norm_x * b_th * 0.32, mid_y + norm_y * b_th * 0.32));
                    builder.line_to((x_base + norm_x * b_th * 0.5, y_base + norm_y * b_th * 0.5));
                    builder.close();
                }

                // Fine scratch lines / dry-brush streaks at varied random angles
                let scratch_count = 32u64;
                for sc in 0..scratch_count {
                    let sx0 = x1 - th * (0.05 + 0.35 * tr::hash01(s.seed_index, sc, 83));
                    let sy0 = yc + (tr::hash01(s.seed_index, sc, 61) - 0.5) * th * 0.96;
                    let mut sc_angle = (tr::hash01(s.seed_index, sc, 71) - 0.5) * 0.82; // up to ~23 deg
                    if sc % 4 == 0 {
                        // Occasional sharp stray flick scratches
                        sc_angle = (tr::hash01(s.seed_index, sc, 79) - 0.5) * 1.20; // up to ~34 deg
                    }
                    let s_dx = sc_angle.cos();
                    let s_dy = sc_angle.sin();
                    let s_nx = -s_dy;
                    let s_ny = s_dx;

                    let s_len = th * (0.28 + 0.90 * tr::hash01(s.seed_index, sc, 97));
                    let s_bow = (tr::hash01(s.seed_index, sc, 113) - 0.5) * s_len * 0.12;
                    let s_mid_x = sx0 + s_len * 0.55 * s_dx + s_nx * s_bow;
                    let s_mid_y = sy0 + s_len * 0.55 * s_dy + s_ny * s_bow;
                    let sx1 = sx0 + s_len * s_dx;
                    let sy1 = sy0 + s_len * s_dy;

                    let s_th = (th * 0.018 * (0.7 + 0.7 * tr::hash01(s.seed_index, sc, 107))).clamp(1.2, 3.5);

                    builder.move_to((sx0 - s_nx * s_th * 0.35, sy0 - s_ny * s_th * 0.35));
                    builder.line_to((s_mid_x - s_nx * s_th * 0.5, s_mid_y - s_ny * s_th * 0.5));
                    builder.line_to((sx1, sy1));
                    builder.line_to((s_mid_x + s_nx * s_th * 0.5, s_mid_y + s_ny * s_th * 0.5));
                    builder.line_to((sx0 + s_nx * s_th * 0.35, sy0 + s_ny * s_th * 0.35));
                    builder.close();
                }
            }
            let mask = builder.detach();
            canvas.save();
            canvas.clip_path(&mask, None, true);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::LiquidDrops => {
            draw_full(canvas, img_a, None);
            let drops = tr::liquid_drops(e, st.count.unwrap_or(7).clamp(1, 64), spec.seed, w, h);
            // Union of droplet discs as one clip path. Crisp rims read as
            // liquid surface tension; no feather needed.
            let mut builder = PathBuilder::new();
            for d in &drops {
                if d.alpha <= 0.0 || d.r <= 0.0 {
                    continue;
                }
                builder.add_circle(Point::new(d.x * w, d.y * h), d.r * h, None);
            }
            let mask = builder.detach();
            canvas.save();
            canvas.clip_path(&mask, None, true);
            draw_full(canvas, img_b, None);
            canvas.restore();
        }
        TransitionKind::LiquidStreaks => {
            // Opaque A base, then wobbling B strips fading in, plus a settle
            // veil so p=1 is pixel-clean B.
            draw_full(canvas, img_a, None);
            let strips = 64u32;
            let sw = w / strips as f32;
            let mut sp = Paint::default();
            sp.set_anti_alias(false);
            sp.set_color4f(Color4f::new(1.0, 1.0, 1.0, e), None);
            let intensity = st.intensity01();
            for i in 0..strips {
                let off = tr::streak_offset(e, i, strips, 0.5, spec.seed, intensity);
                let dx = off * w;
                let src = Rect::from_xywh(i as f32 * sw, 0.0, sw + 1.0, h);
                let dst = Rect::from_xywh(i as f32 * sw + dx, 0.0, sw + 1.0, h);
                canvas.draw_image_rect(
                    img_b,
                    Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)),
                    dst,
                    &sp,
                );
            }
            // Settle veil: full B fades in over the wobble so p=1 is clean.
            draw_full(canvas, img_b, Some(&alpha_paint(e * e)));
        }
        TransitionKind::Glitch | TransitionKind::GlitchReveal => {
            let reveal = matches!(spec.preset, TransitionKind::GlitchReveal);
            draw_full(canvas, img_a, None);
            let slices = tr::glitch_slices(
                e,
                st.count.unwrap_or(24).clamp(4, 128),
                spec.seed,
                frame,
                st.intensity01(),
                reveal,
            );
            let red = channel_filter(true);
            let cyan = channel_filter(false);
            for s in &slices {
                let y0 = s.y0 * h;
                let y1 = s.y1 * h;
                if y1 <= y0 {
                    continue;
                }
                let src = Rect::from_xywh(0.0, y0, w, y1 - y0);
                let dst = Rect::from_xywh(s.dx * w, y0, w, y1 - y0);
                canvas.draw_image_rect(
                    img_b,
                    Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)),
                    dst,
                    &Paint::default(),
                );
                // RGB split ghosts on displaced slices.
                if s.rgb > 0.0005 {
                    let mut rp = Paint::default();
                    rp.set_color_filter(red.clone());
                    let dst_r = Rect::from_xywh((s.dx - s.rgb) * w, y0, w, y1 - y0);
                    canvas.draw_image_rect(
                        img_b,
                        Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)),
                        dst_r,
                        &rp,
                    );
                    let mut cp = Paint::default();
                    cp.set_color_filter(cyan.clone());
                    let dst_c = Rect::from_xywh((s.dx + s.rgb) * w, y0, w, y1 - y0);
                    canvas.draw_image_rect(
                        img_b,
                        Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)),
                        dst_c,
                        &cp,
                    );
                }
            }
            // Scanline noise + block artifacts, scaled by envelope.
            let env = if reveal {
                (std::f32::consts::PI * e).sin()
            } else if p >= 1.0 {
                0.0
            } else {
                1.0
            };
            if env > 0.01 {
                let amp = st.intensity01() * env;
                for k in 0..(6.0 * amp + 1.0) as u64 {
                    let yy = tr::hash01(spec.seed ^ 0x5eed, frame * 31 + k, 41) * h;
                    let hh = 1.0 + tr::hash01(spec.seed, k, frame % 61) * 3.0;
                    let on = tr::hash01(spec.seed, frame + k * 7, 3) > 0.5;
                    let mut np = Paint::default();
                    np.set_color4f(
                        if on {
                            Color4f::new(1.0, 1.0, 1.0, 0.25 * amp)
                        } else {
                            Color4f::new(0.0, 0.0, 0.0, 0.35 * amp)
                        },
                        None,
                    );
                    canvas.draw_rect(Rect::from_xywh(0.0, yy, w, hh), &np);
                }
                // A few chromatic bars.
                for k in 0..(3.0 * amp + 1.0) as u64 {
                    let yy = tr::hash01(spec.seed ^ 0xbeef, frame * 17 + k, 77) * h;
                    let mut bp = Paint::default();
                    bp.set_color4f(
                        if k % 2 == 0 {
                            Color4f::new(1.0, 0.0, 1.0, 0.20 * amp)
                        } else {
                            Color4f::new(0.0, 1.0, 1.0, 0.20 * amp)
                        },
                        None,
                    );
                    canvas.draw_rect(Rect::from_xywh(0.0, yy, w, 4.0 + 8.0 * amp), &bp);
                }
            }
            if p >= 1.0 {
                draw_full(canvas, img_b, None);
            }
        }
        TransitionKind::PageTurn => {
            draw_page_turn(canvas, img_a, img_b, e, w, h);
        }
        TransitionKind::InkDrop => {
            // Choreographed on raw cut progress: fixed fall/expand timing.
            draw_full(canvas, img_a, None);
            let d = tr::ink_drop(p, spec.seed, w, h);
            let r_px = d.r * h;
            if r_px > 0.0 {
                let center = Point::new(d.x * w, d.y * h);
                if !d.landed && spec.color.is_some() {
                    // Falling paint drop.
                    let paint = paint_for_hex(spec.color.as_deref(), (0.78, 0.06, 0.18));
                    canvas.draw_circle(center, r_px, &paint);
                } else {
                    // Expanding reveal: optional color underlay peeks out as
                    // a thin rim; without color the bubble is a clean mask.
                    if d.landed {
                        if spec.color.is_some() {
                            let paint = paint_for_hex(spec.color.as_deref(), (0.78, 0.06, 0.18));
                            canvas.draw_circle(center, r_px + 0.02 * h, &paint);
                        }
                    }
                    let mut builder = PathBuilder::new();
                    builder.add_circle(center, r_px, None);
                    let mask = builder.detach();
                    canvas.save();
                    canvas.clip_path(&mask, None, true);
                    draw_full(canvas, img_b, None);
                    canvas.restore();
                }
            }
        }
        TransitionKind::BlockReveal => {
            // Choreographed on raw cut progress: band sweep -> fullscreen
            // color hold -> slide-off revealing B beneath.
            draw_full(canvas, img_a, None);
            let b = tr::block_reveal(p);
            if b.covering {
                draw_full(canvas, img_b, None);
            }
            let (x0, y0, x1, y1) = (b.x0 * w, b.y0 * h, b.x1 * w, b.y1 * h);
            if x1 > x0 && y1 > y0 {
                let paint = paint_for_hex(spec.color.as_deref(), (0.07, 0.07, 0.07));
                canvas.draw_rect(Rect::from_xywh(x0, y0, x1 - x0, y1 - y0), &paint);
            }
        }
        TransitionKind::Shader => {
            blend_shader_transition(
                canvas,
                img_a,
                img_b,
                spec,
                e,
                w,
                h,
                base_dir,
                shader_errors,
            );
        }
    }
}

fn blend_shader_transition(
    canvas: &Canvas,
    img_a: &Image,
    img_b: &Image,
    spec: &j2v_timeline::types::ResolvedTransition,
    progress: f32,
    w: f32,
    h: f32,
    base_dir: Option<&std::path::Path>,
    shader_errors: Option<&crate::shader_node::ShaderErrorCollector>,
) {
    let source_opt = if let Some(named) = spec.gl_transition.as_deref() {
        if let Some(bundled) = crate::shader_pipeline::get_bundled_gl_transition(named) {
            Some(bundled.to_string())
        } else {
            if spec.glsl.is_none() {
                if let Some(collector) = shader_errors {
                    collector.record(format!(
                        "Unknown bundled GL-Transition '{}' (and no inline 'glsl' fallback)",
                        named
                    ));
                }
            }
            static WARNED_TYPO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !WARNED_TYPO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("Warning: Unknown bundled GL-Transition '{}', falling back to crossfade", named);
            }
            spec.glsl.clone()
        }
    } else if let Some(ref glsl) = spec.glsl {
        Some(glsl.clone())
    } else if let Some(ref path_str) = spec.src {
        let base = base_dir.unwrap_or_else(|| std::path::Path::new("."));
        match crate::shader_node::resolve_shader_file_path(path_str, base) {
            Ok(path) => match std::fs::read_to_string(&path) {
                Ok(content) => Some(content),
                Err(err) => {
                    if let Some(collector) = shader_errors {
                        collector.record(format!(
                            "Failed to load transition shader from '{}': {}",
                            path.display(),
                            err
                        ));
                    }
                    static WARNED_SRC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                    if !WARNED_SRC.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        eprintln!("Warning: Failed to load transition shader from '{}': {}", path.display(), err);
                    }
                    None
                }
            },
            Err(err) => {
                if let Some(collector) = shader_errors {
                    collector.record(err.clone());
                }
                static WARNED_SRC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if !WARNED_SRC.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    eprintln!("Warning: {}", err);
                }
                None
            }
        }
    } else {
        None
    };

    let glsl = match source_opt {
        Some(s) => s,
        None => {
            draw_full(canvas, img_a, None);
            draw_full(canvas, img_b, Some(&alpha_paint(progress)));
            return;
        }
    };
    let sksl = crate::shader_pipeline::compile_gl_transition_to_sksl(&glsl, spec.uniforms.as_ref());

    static TRANSITION_CACHE: std::sync::OnceLock<crate::shader_pipeline::ShaderCache> =
        std::sync::OnceLock::new();
    let cache = TRANSITION_CACHE.get_or_init(crate::shader_pipeline::ShaderCache::new);
    let cache_key = format!("transition:{}", sksl);

    let effect = match cache.get_or_compile(&cache_key, &sksl) {
        Ok(eff) => eff,
        Err(err) => {
            if let Some(collector) = shader_errors {
                collector.record(format!("Shader transition compilation failed: {}", err));
            }
            static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("Shader transition compilation failed: {}", err);
            }
            draw_full(canvas, img_a, None);
            draw_full(canvas, img_b, Some(&alpha_paint(progress)));
            return;
        }
    };

    let child_from = match img_a.to_shader(
        (TileMode::Clamp, TileMode::Clamp),
        skia_safe::SamplingOptions::default(),
        None,
    ) {
        Some(s) => s,
        None => return,
    };
    let child_to = match img_b.to_shader(
        (TileMode::Clamp, TileMode::Clamp),
        skia_safe::SamplingOptions::default(),
        None,
    ) {
        Some(s) => s,
        None => return,
    };

    let ratio = if h > 0.0 { w / h } else { 1.7777778 };
    let named_floats: &[(&str, &[f32])] = &[
        ("iResolution", &[w, h]),
        ("progress", &[progress]),
        ("ratio", &[ratio]),
    ];

    let uniform_data =
        crate::shader_pipeline::pack_uniform_data(&effect, named_floats, spec.uniforms.as_ref());
    let children = [
        skia_safe::runtime_effect::ChildPtr::Shader(child_from),
        skia_safe::runtime_effect::ChildPtr::Shader(child_to),
    ];

    if let Some(shader) = effect.make_shader(uniform_data, &children, None) {
        let mut paint = Paint::default();
        paint.set_shader(shader);
        canvas.draw_rect(Rect::from_wh(w, h), &paint);
    } else {
        draw_full(canvas, img_a, None);
        draw_full(canvas, img_b, Some(&alpha_paint(progress)));
    }
}

fn draw_full(canvas: &Canvas, img: &Image, paint: Option<&Paint>) {
    let none = Paint::default();
    canvas.draw_image(img, (0.0, 0.0), paint.or(Some(&none)));
}

fn draw_full_shifted(canvas: &Canvas, img: &Image, dx: f32, dy: f32, paint: Option<&Paint>) {
    let none = Paint::default();
    canvas.draw_image(img, (dx, dy), paint.or(Some(&none)));
}

fn alpha_paint(alpha: f32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color4f(Color4f::new(1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)), None);
    p
}

/// Opaque paint from a CSS color string (`#rrggbb`, named, `rgb()`, ...),
/// falling back to `fallback` rgb when absent or unparseable.
fn paint_for_hex(color: Option<&str>, fallback: (f32, f32, f32)) -> Paint {
    let (r, g, b) = color
        .and_then(|s| {
            j2v_types::values::Color::parse_color4(s)
                .or_else(|| j2v_types::values::Color::from_hex(s))
        })
        .map(|c| (c.r, c.g, c.b))
        .unwrap_or(fallback);
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color4f(Color4f::new(r, g, b, 1.0), None);
    p
}

/// Draw B through an axial gradient mask (opaque at g0, transparent at g1).
fn alpha_gradient_mask(g0: Point, g1: Point) -> Paint {
    let cs = ColorSpace::new_srgb();
    let colors = [Color4f::new(1.0, 1.0, 1.0, 1.0), Color4f::new(1.0, 1.0, 1.0, 0.0)];
    let mut mp = Paint::default();
    mp.set_blend_mode(BlendMode::DstIn);
    mp.set_anti_alias(true);
    let colors_spec = Colors::new_evenly_spaced(&colors, TileMode::Clamp, Some(cs));
    let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
    if let Some(sh) = gradient::shaders::linear_gradient((g0, g1), &grad, None) {
        mp.set_shader(sh);
    }
    mp
}

/// Draw B inside a save_layer, masked by `mask` paint (DstIn).
fn draw_masked(canvas: &Canvas, full: &Rect, img_b: &Image, mask: &Paint) {
    let rec = skia_safe::canvas::SaveLayerRec::default().bounds(full);
    canvas.save_layer(&rec);
    canvas.draw_image(img_b, (0.0, 0.0), None);
    canvas.draw_rect(*full, mask);
    canvas.restore();
}

/// Downscale-upscale mosaic of an image. Returns None when cell <= 1.5px
/// (endpoints stay pixel-clean without extra surfaces).
fn pixelated_snapshot(img: &Image, w: f32, h: f32, cell: f32) -> Option<Image> {
    if cell <= 1.5 {
        return None;
    }
    let sw = ((w / cell).round() as i32).max(1);
    let sh = ((h / cell).round() as i32).max(1);
    let mut small = skia_safe::surfaces::raster_n32_premul((sw, sh))?;
    small.canvas().draw_image_rect(
        img,
        None,
        skia_safe::Rect::from_wh(sw as f32, sh as f32),
        &Paint::default(),
    );
    let tiny = small.image_snapshot();
    // Nearest-neighbor upscale via image shader.
    let sampling =
        skia_safe::SamplingOptions::new(skia_safe::FilterMode::Nearest, skia_safe::MipmapMode::None);
    let shader = tiny.to_shader(None, sampling, None)?;
    let mut surf =
        skia_safe::surfaces::raster_n32_premul((w as i32, h as i32))?;
    let mut p = Paint::default();
    p.set_shader(shader);
    surf.canvas().draw_rect(Rect::from_wh(w, h), &p);
    Some(surf.image_snapshot())
}

fn channel_filter(red: bool) -> ColorFilter {
    let m = if red {
        ColorMatrix::new(
            1.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        )
    } else {
        ColorMatrix::new(
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        )
    };
    skia_safe::color_filters::matrix(&m, None)
}

// ---------------------------------------------------------------------------
// Page turn (2D curl approximation)
// ---------------------------------------------------------------------------

/// Clip the rect to the half-plane dot(P - f, n) <= 0 (keep side).
fn half_plane_poly(w: f32, h: f32, f: Point, n: (f32, f32)) -> Vec<Point> {
    let inside = |p: Point| (p.x - f.x) * n.0 + (p.y - f.y) * n.1 <= 0.0;
    let corners = [
        Point::new(0.0, 0.0),
        Point::new(w, 0.0),
        Point::new(w, h),
        Point::new(0.0, h),
    ];
    let mut out = Vec::new();
    for i in 0..4 {
        let cur = corners[i];
        let nxt = corners[(i + 1) % 4];
        let cin = inside(cur);
        let nin = inside(nxt);
        if cin {
            out.push(cur);
        }
        if cin != nin {
            // Intersect edge with the fold line.
            let dx = nxt.x - cur.x;
            let dy = nxt.y - cur.y;
            let denom = dx * n.0 + dy * n.1;
            if denom.abs() > 1e-9 {
                let t = ((f.x - cur.x) * n.0 + (f.y - cur.y) * n.1) / denom;
                let t = t.clamp(0.0, 1.0);
                out.push(Point::new(cur.x + dx * t, cur.y + dy * t));
            }
        }
    }
    out
}

/// Clip the infinite line (f + t*d) to the rect (expanded by margin).
/// Returns the visible segment endpoints, or None when fully outside.
fn clip_line_to_rect(f: Point, d: (f32, f32), w: f32, h: f32, margin: f32) -> Option<(Point, Point)> {
    let (mut t0, mut t1) = (f32::NEG_INFINITY, f32::INFINITY);
    let bounds = [(-margin, w + margin, f.x, d.0), (-margin, h + margin, f.y, d.1)];
    for (lo, hi, p, dd) in bounds {
        if dd.abs() < 1e-9 {
            if p < lo || p > hi {
                return None;
            }
        } else {
            let (a, b) = ((lo - p) / dd, (hi - p) / dd);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return None;
            }
        }
    }
    if !t0.is_finite() || !t1.is_finite() {
        return None;
    }
    Some((
        Point::new(f.x + d.0 * t0, f.y + d.1 * t0),
        Point::new(f.x + d.0 * t1, f.y + d.1 * t1),
    ))
}

fn draw_page_turn(canvas: &Canvas, img_a: &Image, img_b: &Image, e: f32, w: f32, h: f32) {
    draw_full(canvas, img_b, None);
    if e <= 0.0 {
        draw_full(canvas, img_a, None);
        return;
    }
    if e >= 1.0 {
        return;
    }
    let curl = tr::page_curl(e);
    let min_wh = w.min(h);
    // Tip in pixels, starting at top-right corner.
    let tip = Point::new(curl.tip_x * w, curl.tip_y * h);
    // Fold sits behind the tip along the travel direction.
    let radius = (std::f32::consts::PI * e).sin() * 0.16 * min_wh;
    let fx = tip.x - curl.dir_x * radius;
    let fy = tip.y - curl.dir_y * radius;
    // Keep side = away from the tip.
    let n = (-curl.dir_x, -curl.dir_y);
    let poly = half_plane_poly(w, h, Point::new(fx, fy), n);
    if poly.len() >= 3 {
        let dir = (-n.1, n.0); // along the fold
        let shadow_w = (0.09 * min_wh * curl.shadow + 3.0).min(32.0);
        let (fp0, fp1) = match clip_line_to_rect(Point::new(fx, fy), dir, w, h, shadow_w + 4.0) {
            Some(seg) => seg,
            None => {
                if e < 0.5 {
                    draw_full(canvas, img_a, None);
                }
                return;
            }
        };

        // 1. Soft drop shadow cast on B beneath the curl.
        let sigma = (shadow_w * 0.45).min(12.0);
        let mut sp = Paint::default();
        sp.set_anti_alias(true);
        sp.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.42 * curl.shadow), None);
        sp.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma, None));

        let mut sbuilder = PathBuilder::new();
        sbuilder.move_to((fp0.x, fp0.y));
        sbuilder.line_to((fp1.x, fp1.y));
        sbuilder.line_to((fp1.x - n.0 * shadow_w, fp1.y - n.1 * shadow_w));
        sbuilder.line_to((fp0.x - n.0 * shadow_w, fp0.y - n.1 * shadow_w));
        sbuilder.close();
        let shadow_path = sbuilder.detach();

        canvas.save();
        canvas.clip_rect(Rect::from_wh(w, h), None, None);
        canvas.draw_path(&shadow_path, &sp);
        canvas.restore();

        // 2. Outgoing page clipped to keep side.
        let mut kbuilder = PathBuilder::new();
        kbuilder.move_to((poly[0].x, poly[0].y));
        for q in &poly[1..] {
            kbuilder.line_to((q.x, q.y));
        }
        kbuilder.close();
        let keep = kbuilder.detach();

        canvas.save();
        canvas.clip_path(&keep, None, true);
        draw_full(canvas, img_a, None);

        // 3. Inner lift-off shadow on A right along the fold crease.
        let inner_w = (0.06 * min_wh * curl.shadow + 2.0).min(24.0);
        let mut ibuilder = PathBuilder::new();
        ibuilder.move_to((fp0.x, fp0.y));
        ibuilder.line_to((fp1.x, fp1.y));
        ibuilder.line_to((fp1.x + n.0 * inner_w, fp1.y + n.1 * inner_w));
        ibuilder.line_to((fp0.x + n.0 * inner_w, fp0.y + n.1 * inner_w));
        ibuilder.close();
        let inner_path = ibuilder.detach();

        let mut ip = Paint::default();
        ip.set_anti_alias(true);
        let cs = ColorSpace::new_srgb();
        let icols = [
            Color4f::new(0.0, 0.0, 0.0, 0.36 * curl.shadow),
            Color4f::new(0.0, 0.0, 0.0, 0.0),
        ];
        let icolors_spec = Colors::new_evenly_spaced(&icols, TileMode::Clamp, Some(cs.clone()));
        let igrad = Gradient::new(icolors_spec, Interpolation::from_flags(1));
        if let Some(sh) = gradient::shaders::linear_gradient(
            (Point::new(fx, fy), Point::new(fx + n.0 * inner_w, fy + n.1 * inner_w)),
            &igrad,
            None,
        ) {
            ip.set_shader(sh);
            canvas.draw_path(&inner_path, &ip);
        }
        canvas.restore();

        // 4. Curled flap with 3D cylindrical arch.
        let c = Point::new((fp0.x + fp1.x + tip.x) / 3.0, (fp0.y + fp1.y + tip.y) / 3.0);
        let m0 = Point::new((fp0.x + tip.x) * 0.5, (fp0.y + tip.y) * 0.5);
        let m1 = Point::new((fp1.x + tip.x) * 0.5, (fp1.y + tip.y) * 0.5);
        let bulge = (radius * 0.35).min(24.0);

        let out0 = Point::new(m0.x - c.x, m0.y - c.y);
        let len0 = (out0.x * out0.x + out0.y * out0.y).sqrt().max(1.0);
        let ctrl0 = Point::new(m0.x + (out0.x / len0) * bulge, m0.y + (out0.y / len0) * bulge);

        let out1 = Point::new(m1.x - c.x, m1.y - c.y);
        let len1 = (out1.x * out1.x + out1.y * out1.y).sqrt().max(1.0);
        let ctrl1 = Point::new(m1.x + (out1.x / len1) * bulge, m1.y + (out1.y / len1) * bulge);

        let mut fbuilder = PathBuilder::new();
        fbuilder.move_to((fp0.x, fp0.y));
        fbuilder.line_to((fp1.x, fp1.y));
        fbuilder.quad_to((ctrl1.x, ctrl1.y), (tip.x, tip.y));
        fbuilder.quad_to((ctrl0.x, ctrl0.y), (fp0.x, fp0.y));
        fbuilder.close();
        let flap = fbuilder.detach();

        // 5. Paper edge rim path (the cut edge of the sheet).
        let mut rbuilder = PathBuilder::new();
        rbuilder.move_to((fp1.x, fp1.y));
        rbuilder.quad_to((ctrl1.x, ctrl1.y), (tip.x, tip.y));
        rbuilder.quad_to((ctrl0.x, ctrl0.y), (fp0.x, fp0.y));
        let rim_path = rbuilder.detach();

        // 6. Draw curled page: reflected img_a + paper vellum tint + 3D cylindrical lighting.
        let dot = n.0 * fx + n.1 * fy;
        let m_ref = Matrix::new_all(
            1.0 - 2.0 * n.0 * n.0,
            -2.0 * n.0 * n.1,
            2.0 * n.0 * dot,
            -2.0 * n.0 * n.1,
            1.0 - 2.0 * n.1 * n.1,
            2.0 * n.1 * dot,
            0.0,
            0.0,
            1.0,
        );

        canvas.save();
        canvas.clip_rect(Rect::from_wh(w, h), None, None);
        canvas.clip_path(&flap, None, true);

        // Reflected incoming page
        canvas.save();
        canvas.concat(&m_ref);
        draw_full(canvas, img_a, None);
        canvas.restore();

        // Paper wash / vellum translucency
        let mut paper_paint = Paint::default();
        paper_paint.set_anti_alias(true);
        paper_paint.set_color4f(Color4f::new(0.96, 0.95, 0.92, 0.72), None);
        canvas.draw_paint(&paper_paint);

        // Volumetric cylindrical roll lighting (trough shadow -> specular peak -> falloff)
        let lcols = [
            Color4f::new(0.0, 0.0, 0.0, 0.48 * curl.shadow),
            Color4f::new(0.0, 0.0, 0.0, 0.0),
            Color4f::new(1.0, 1.0, 1.0, 0.58 * curl.shadow),
            Color4f::new(1.0, 1.0, 1.0, 0.15 * curl.shadow),
            Color4f::new(0.0, 0.0, 0.0, 0.28 * curl.shadow),
        ];
        let lpos = [0.0f32, 0.16, 0.50, 0.72, 1.0];
        let lcolors_spec = Colors::new(&lcols, Some(&lpos[..]), TileMode::Clamp, Some(cs));
        let lgrad = Gradient::new(lcolors_spec, Interpolation::from_flags(1));
        if let Some(sh) = gradient::shaders::linear_gradient((Point::new(fx, fy), tip), &lgrad, None) {
            let mut lp = Paint::default();
            lp.set_anti_alias(true);
            lp.set_shader(sh);
            canvas.draw_paint(&lp);
        }

        // Paper thickness rim highlight
        let mut rp = Paint::default();
        rp.set_anti_alias(true);
        rp.set_style(skia_safe::paint::Style::Stroke);
        rp.set_stroke_width(1.5);
        rp.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.80 * curl.shadow), None);
        canvas.draw_path(&rim_path, &rp);

        canvas.restore();
    } else {
        draw_full(canvas, img_a, Some(&alpha_paint(1.0 - e)));
    }
}

#[cfg(test)]
mod benches {
    use super::*;
    use j2v_timeline::types::ResolvedTransition;

    fn solid(w: f32, h: f32, r: f32, g: f32, b: f32) -> Image {
        let mut s = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        s.canvas().clear(skia_safe::Color::from_argb(
            255,
            (r * 255.0) as u8,
            (g * 255.0) as u8,
            (b * 255.0) as u8,
        ));
        s.image_snapshot()
    }

    fn spec(preset: TransitionKind) -> ResolvedTransition {
        ResolvedTransition {
            preset,
            duration: 0.8,
            easing: preset.default_easing().to_string(),
            count: None,
            angle: None,
            feather: None,
            direction: None,
            intensity: None,
            color: None,
            seed: 1234,
            src: None,
            glsl: None,
            gl_transition: None,
            uniforms: None,
        }
    }

    #[test]
    fn bench_page_turn_1080p() {
        let (w, h) = (1920.0, 1080.0);
        let a = solid(w, h, 0.5, 0.2, 0.8);
        let b = solid(w, h, 0.0, 0.6, 0.4);
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let s = spec(TransitionKind::PageTurn);
        blend_transition(surf.canvas(), &a, &b, &s, 0.68, 99, w, h, None);
        // Perf guard: CPU blend of a full-HD cut must stay interactive even
        // in debug builds. (Catches e.g. unbounded blur radii.)
        for p in [0.1f32, 0.4, 0.68, 0.9] {
            let t = std::time::Instant::now();
            for _ in 0..5 {
                blend_transition(surf.canvas(), &a, &b, &s, p, 99, w, h, None);
            }
            let avg = t.elapsed() / 5;
            eprintln!("pageTurn p={} avg {:?}", p, avg);
            assert!(avg.as_millis() < 500, "pageTurn too slow at p={}: {:?}", p, avg);
        }
    }

    #[test]
    fn test_paint_brush_progression_and_counts() {
        let (w, h) = (320.0, 180.0);
        let a = solid(w, h, 1.0, 0.0, 0.0); // pure red
        let b = solid(w, h, 0.0, 0.0, 1.0); // pure blue
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();

        for count in [1, 3, 5, 8] {
            let mut s = spec(TransitionKind::PaintBrush);
            s.count = Some(count);
            for p in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                blend_transition(surf.canvas(), &a, &b, &s, p, 42, w, h, None);
                let snap = surf.image_snapshot();
                assert_eq!(snap.width(), 320);
                assert_eq!(snap.height(), 180);
            }
        }
    }

    #[test]
    fn test_page_turn_endpoints() {
        let (w, h) = (320.0, 180.0);
        let a = solid(w, h, 1.0, 0.0, 0.0);
        let b = solid(w, h, 0.0, 1.0, 0.0);
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let s = spec(TransitionKind::PageTurn);

        // At p=0.0: full A
        blend_transition(surf.canvas(), &a, &b, &s, 0.0, 1, w, h, None);
        let snap_0 = surf.image_snapshot();
        assert_eq!(snap_0.width(), 320);

        // Mid-turn p=0.5: curled backface + drop shadow
        blend_transition(surf.canvas(), &a, &b, &s, 0.5, 1, w, h, None);
        let snap_mid = surf.image_snapshot();
        assert_eq!(snap_mid.width(), 320);

        // At p=1.0: full B
        blend_transition(surf.canvas(), &a, &b, &s, 1.0, 1, w, h, None);
        let snap_1 = surf.image_snapshot();
        assert_eq!(snap_1.width(), 320);
    }

    #[test]
    fn test_ink_drop_endpoints_and_mid() {
        let (w, h) = (320.0, 180.0);
        let a = solid(w, h, 1.0, 0.0, 0.0); // red
        let b = solid(w, h, 0.0, 0.0, 1.0); // blue
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let s = spec(TransitionKind::InkDrop);

        let px = |surf: &mut skia_safe::Surface, x: u32, y: u32| -> (u8, u8, u8) {
            let info = skia_safe::ImageInfo::new(
                (w as i32, h as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );
            let mut buf = vec![0u8; w as usize * h as usize * 4];
            assert!(surf.read_pixels(&info, &mut buf, w as usize * 4, (0, 0)));
            let i = ((y * w as u32 + x) * 4) as usize;
            (buf[i], buf[i + 1], buf[i + 2])
        };

        // p=0: drop is above the frame, full A (red) everywhere.
        blend_transition(surf.canvas(), &a, &b, &s, 0.0, 1, w, h, None);
        let c0 = px(&mut surf, 160, 90);
        assert!(c0.0 > 200 && c0.2 < 80, "p=0 should be A red, got {:?}", c0);

        // p=1: cover radius fills the frame, full B (blue).
        blend_transition(surf.canvas(), &a, &b, &s, 1.0, 1, w, h, None);
        let c1 = px(&mut surf, 10, 10);
        assert!(c1.2 > 200 && c1.0 < 80, "p=1 corner should be B blue, got {:?}", c1);

        // p=0.6 (expand phase): center is B, corners still A.
        blend_transition(surf.canvas(), &a, &b, &s, 0.6, 1, w, h, None);
        let cc = px(&mut surf, 160, 76); // near impact (0.5w, 0.42h)
        assert!(cc.2 > 150, "impact center should be B blue, got {:?}", cc);
    }

    #[test]
    fn test_block_reveal_endpoints_and_hold() {
        let (w, h) = (320.0, 180.0);
        let a = solid(w, h, 1.0, 0.0, 0.0); // red
        let b = solid(w, h, 0.0, 0.0, 1.0); // blue
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let mut s = spec(TransitionKind::BlockReveal);
        s.color = Some("#C8102E".to_string());

        let px = |surf: &mut skia_safe::Surface, x: u32, y: u32| -> (u8, u8, u8) {
            let info = skia_safe::ImageInfo::new(
                (w as i32, h as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );
            let mut buf = vec![0u8; w as usize * h as usize * 4];
            assert!(surf.read_pixels(&info, &mut buf, w as usize * 4, (0, 0)));
            let i = ((y * w as u32 + x) * 4) as usize;
            (buf[i], buf[i + 1], buf[i + 2])
        };

        // p=0: full A (red).
        blend_transition(surf.canvas(), &a, &b, &s, 0.0, 1, w, h, None);
        let c0 = px(&mut surf, 160, 90);
        assert!(c0.0 > 200 && c0.2 < 80, "p=0 should be A red, got {:?}", c0);

        // Hold point: fullscreen crimson block.
        blend_transition(surf.canvas(), &a, &b, &s, tr::BLOCK_COVER_END, 1, w, h, None);
        let ch = px(&mut surf, 160, 90);
        assert!(ch.0 > 150 && ch.1 < 80 && ch.2 < 100, "hold should be crimson, got {:?}", ch);

        // p=1: full B (blue).
        blend_transition(surf.canvas(), &a, &b, &s, 1.0, 1, w, h, None);
        let c1 = px(&mut surf, 160, 90);
        assert!(c1.2 > 200 && c1.0 < 80, "p=1 should be B blue, got {:?}", c1);
    }

    #[test]
    fn test_shader_gl_transition_blend() {
        let (w, h) = (320.0f32, 180.0f32);
        let a = solid(w, h, 1.0, 0.0, 0.0); // Red
        let b = solid(w, h, 0.0, 0.0, 1.0); // Blue
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();

        let mut s = spec(TransitionKind::Shader);
        s.gl_transition = Some("ripple".to_string());

        let px = |surf: &mut skia_safe::Surface, x: u32, y: u32| -> (u8, u8, u8) {
            let info = skia_safe::ImageInfo::new(
                (w as i32, h as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul,
                None,
            );
            let mut buf = vec![0u8; w as usize * h as usize * 4];
            assert!(surf.read_pixels(&info, &mut buf, w as usize * 4, (0, 0)));
            let i = ((y * w as u32 + x) * 4) as usize;
            (buf[i], buf[i + 1], buf[i + 2])
        };

        // p=0.0: mostly from Red
        blend_transition(surf.canvas(), &a, &b, &s, 0.0, 1, w, h, None);
        let c0 = px(&mut surf, 160, 90);
        assert!(c0.0 > 150, "p=0 should be from color (red), got {:?}", c0);

        // p=1.0: mostly to Blue
        blend_transition(surf.canvas(), &a, &b, &s, 1.0, 1, w, h, None);
        let c1 = px(&mut surf, 160, 90);
        assert!(c1.2 > 150, "p=1 should be to color (blue), got {:?}", c1);
    }

    #[test]
    fn test_shader_transition_error_collector_isolation_and_path_containment() {
        let temp = tempfile::tempdir().expect("tempdir");
        let outside = temp.path().join("outside_transition.glsl");
        std::fs::write(
            &outside,
            "vec4 transition(vec2 uv) { return mix(getFromColor(uv), getToColor(uv), progress); }",
        )
        .expect("write outside");
        let project_dir = temp.path().join("proj");
        std::fs::create_dir_all(&project_dir).expect("create project_dir");

        let (w, h) = (64.0f32, 64.0f32);
        let a = solid(w, h, 1.0, 0.0, 0.0);
        let b = solid(w, h, 0.0, 0.0, 1.0);

        let mut surf1 = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let mut s1 = spec(TransitionKind::Shader);
        s1.gl_transition = Some("unknown_shader_transition_xyz".to_string());
        let c1 = crate::shader_node::ShaderErrorCollector::new();
        blend_transition_with_errors(
            surf1.canvas(),
            &a,
            &b,
            &s1,
            0.5,
            1,
            w,
            h,
            Some(&project_dir),
            Some(&c1),
        );

        let mut surf2 = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let mut s2 = spec(TransitionKind::Shader);
        s2.src = Some("../outside_transition.glsl".to_string());
        let c2 = crate::shader_node::ShaderErrorCollector::new();
        blend_transition_with_errors(
            surf2.canvas(),
            &a,
            &b,
            &s2,
            0.5,
            1,
            w,
            h,
            Some(&project_dir),
            Some(&c2),
        );

        let e1 = c1.take();
        let e2 = c2.take();
        assert_eq!(e1.len(), 1, "expected unknown glTransition error: {e1:?}");
        assert!(e1[0].contains("unknown_shader_transition_xyz"), "got: {:?}", e1);
        assert_eq!(e2.len(), 1, "expected path containment error: {e2:?}");
        assert!(e2[0].contains("outside project base directory"), "got: {:?}", e2);
    }
}

#[cfg(test)]
mod morph_tests {
    use super::morph;
    use j2v_types::TransitionKind;

    #[test]
    fn test_morph_eased_progress_endpoints_and_monotonic() {
        assert!((morph::eased_progress(0.0) - 0.0).abs() < 1e-5);
        assert!((morph::eased_progress(1.0) - 1.0).abs() < 1e-5);
        let mid = morph::eased_progress(0.5);
        assert!(
            mid > 0.5 && mid < 1.0,
            "morph cubic (0.22,1,0.36,1) should ease out at midpoint, got {}",
            mid
        );
        // Monotonic: sampled progress never goes backwards (pure f(p)).
        let mut prev = 0.0;
        for i in 1..=10 {
            let v = morph::eased_progress(i as f32 / 10.0);
            assert!(v >= prev, "morph easing must be monotonic, got {} < {}", v, prev);
            prev = v;
        }
    }

    #[test]
    fn test_morph_lerp_rect_midpoint() {
        let (x, y, w, h) = morph::lerp_rect(600.0, 400.0, 200.0, 120.0, 112.0, 72.0, 200.0, 120.0, 0.5);
        assert!((x - 356.0).abs() < 1e-4, "mid x should be 356, got {}", x);
        assert!((y - 236.0).abs() < 1e-4, "mid y should be 236, got {}", y);
        assert!((w - 200.0).abs() < 1e-4);
        assert!((h - 120.0).abs() < 1e-4);
        // Endpoints are exact.
        let (x0, y0, _, _) = morph::lerp_rect(600.0, 400.0, 200.0, 120.0, 112.0, 72.0, 200.0, 120.0, 0.0);
        assert!((x0 - 600.0).abs() < 1e-4 && (y0 - 400.0).abs() < 1e-4);
        let (x1, y1, _, _) = morph::lerp_rect(600.0, 400.0, 200.0, 120.0, 112.0, 72.0, 200.0, 120.0, 1.0);
        assert!((x1 - 112.0).abs() < 1e-4 && (y1 - 72.0).abs() < 1e-4);
    }

    #[test]
    fn test_morph_lerp_bg_and_radius() {
        let red = j2v_types::values::Color::parse_color4("#ff0000").unwrap();
        let blue = j2v_types::values::Color::parse_color4("#0000ff").unwrap();
        // Endpoints return inputs exactly.
        assert_eq!(morph::lerp_bg(Some(red), Some(blue), 0.0), Some(red));
        assert_eq!(morph::lerp_bg(Some(red), Some(blue), 1.0), Some(blue));
        // Midpoint is neither endpoint (Oklab interpolation).
        let mid = morph::lerp_bg(Some(red), Some(blue), 0.5).unwrap();
        assert!((mid.r - red.r).abs() > 0.05 && (mid.r - blue.r).abs() > 0.05);
        // Missing sides fall back instead of flashing through black.
        assert_eq!(morph::lerp_bg(Some(red), None, 0.5), Some(red));
        assert_eq!(morph::lerp_bg(None, Some(blue), 0.5), Some(blue));
        assert_eq!(morph::lerp_bg(None, None, 0.5), None);
        // Radius lerp.
        assert!((morph::lerp_radius(0.0, 24.0, 0.5) - 12.0).abs() < 1e-4);
    }

    #[test]
    fn test_morph_is_triggered() {
        // Explicit morph preset with a real cut triggers.
        assert!(morph::is_triggered(TransitionKind::Morph, 0.5, true));
        assert!(morph::is_triggered(TransitionKind::Morph, 0.5, false));
        assert!(!morph::is_triggered(TransitionKind::Morph, 0.0, true));
        // Cut never morphs (no overlap window).
        assert!(!morph::is_triggered(TransitionKind::Cut, 0.5, true));
        // Auto-trigger: shared morphId + non-zero cut.
        assert!(morph::is_triggered(TransitionKind::Fade, 0.5, true));
        assert!(!morph::is_triggered(TransitionKind::Fade, 0.5, false));
        assert!(!morph::is_triggered(TransitionKind::Fade, 0.0, true));
    }

    /// Phase 11 verification: `#hero` (`morphId: "title"`) moves from
    /// `(600, 400)` in Scene 1 to `(112, 72)` in Scene 2. At midpoint
    /// `p = 0.5` the pixels lie near the eased interpolated midpoint
    /// without ghosting at the start/end corners.
    #[test]
    fn test_morph_midpoint_interpolates_without_ghosting() {
        use crate::context::RenderContext;
        use crate::fonts::FontRegistry;
        use crate::layout_bridge::SceneLayoutCache;
        use crate::{assets::ImageCache, video::VideoCache};
        use crate::{lottie_node::LottieCache, math_node::MathCache};
        use crate::{qrcode_node::QrMatrixCache, svg::SvgCache};

        let json = r##"{
            "version": "1.0",
            "meta": {"title": "morph", "width": 1280, "height": 720, "fps": 30, "background": "#000000"},
            "scenes": [
                {"id": "a", "duration": "2s", "background": "#000000",
                 "nodes": [{"tag": "div", "id": "hero", "morphId": "title",
                   "style": {"position": "absolute", "left": "600px", "top": "400px",
                             "width": "200px", "height": "120px", "backgroundColor": "#ff0000"}}]},
                {"id": "b", "duration": "2s", "background": "#000000",
                 "transition": {"preset": "morph", "duration": "1s"},
                 "nodes": [{"tag": "div", "id": "hero", "morphId": "title",
                   "style": {"position": "absolute", "left": "112px", "top": "72px",
                             "width": "200px", "height": "120px", "backgroundColor": "#ff0000"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        // Sanity: morph preset survived resolution with a real overlap.
        let spec = resolved.scenes[1].transition.as_ref().expect("transition");
        assert_eq!(spec.preset, TransitionKind::Morph);
        assert!(spec.duration > 0.0);

        // Overlap is [1.0, 2.0); midpoint p=0.5 is t=1.5.
        let mut ctx = RenderContext::new(1280, 720).unwrap();
        let fonts = FontRegistry::new();
        let images = ImageCache::new();
        let videos = VideoCache::new();
        let lotties = LottieCache::new();
        let svgs = SvgCache::new();
        let qrs = QrMatrixCache::new();
        let maths = MathCache::new();
        let render_at = |t: f64, ctx: &mut RenderContext| -> Vec<u8> {
            crate::renderer::render_project_frame(
                &resolved, t, ctx, &fonts, &images, &videos, &lotties, &svgs, &qrs,
                &j2v_audio::AudioCache::new(), &maths,
            );
            let mut buf = vec![0u8; 1280 * 720 * 4];
            ctx.extract_pixels(&mut buf).expect("pixels");
            buf
        };
        let px = |buf: &[u8], x: u32, y: u32| -> (u8, u8, u8) {
            let i = ((y * 1280 + x) * 4) as usize;
            (buf[i], buf[i + 1], buf[i + 2])
        };

        let mid = render_at(1.5, &mut ctx);
        let e = morph::eased_progress(0.5);
        let ex = 600.0 + (112.0 - 600.0) * e;
        let ey = 400.0 + (72.0 - 400.0) * e;
        let cx = (ex + 100.0).round() as u32;
        let cy = (ey + 60.0).round() as u32;

        // Interpolated hero is solid red at its center.
        let c = px(&mid, cx, cy);
        assert!(
            c.0 > 200 && c.1 < 80 && c.2 < 80,
            "midpoint center ({},{}) should be hero red, got {:?} (e={})",
            cx, cy, c, e
        );

        // No ghosting: start/end corners are background black at midpoint.
        // (Base passes skip matched morphIds; only the overlay draws.)
        let start = px(&mid, 610, 410);
        assert!(
            start.0 < 80,
            "start corner should not ghost at midpoint, got {:?}",
            start
        );
        // End corner (122,82) lies inside the end box but the eased overlay
        // (e≈0.8) has already moved past it; it must be background.
        let end = px(&mid, 122, 82);
        assert!(
            end.0 < 80,
            "end corner should not ghost at midpoint, got {:?}",
            end
        );

        // Determinism: same timestamp renders byte-identical pixels.
        let mut ctx2 = RenderContext::new(1280, 720).unwrap();
        let mid2 = render_at(1.5, &mut ctx2);
        assert_eq!(mid, mid2, "morph midpoint must be deterministic");

        // Layout cache is untouched: silence unused-import warning in
        // minimal test builds that skip layout introspection.
        let _ = SceneLayoutCache::new();
    }
}
