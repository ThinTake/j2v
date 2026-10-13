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
    Paint, PathBuilder, Point, Rect, TileMode,
};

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
                let x_solid = if x1 >= w + th {
                    w + th
                } else {
                    (x1 - th * 0.35).max(0.0)
                };

                if x_solid > 0.0 {
                    builder.add_rect(Rect::from_xywh(0.0, yc - th / 2.0, x_solid, th), None, None);
                }

                // Fibrous bristle lines with tapered needle tips along the leading edge
                let bristles = 48u64;
                let b_step = th / bristles as f32;
                for k in 0..bristles {
                    let y_jit = (tr::hash01(s.seed_index, k, 11) - 0.5) * b_step * 0.7;
                    let yk = (yc - th * 0.5) + (k as f32 + 0.5) * b_step + y_jit;
                    let b_th = b_step * (1.25 + 0.5 * tr::hash01(s.seed_index, k, 23));
                    let reach = x1 + th * (tr::hash01(s.seed_index, k, 47) * 0.75 - 0.15);
                    let x_tip = reach.max(x_solid);
                    let tip_len = (th * 0.15).min((x_tip - x_solid).max(1.0));
                    let x_taper = (x_tip - tip_len).max(x_solid);

                    builder.move_to((x_solid, yk - b_th * 0.5));
                    builder.line_to((x_taper, yk - b_th * 0.35));
                    builder.line_to((x_tip, yk));
                    builder.line_to((x_taper, yk + b_th * 0.35));
                    builder.line_to((x_solid, yk + b_th * 0.5));
                    builder.close();
                }

                // Fine scratch lines / dry-brush streaks extending further ahead
                let scratch_count = 18u64;
                for sc in 0..scratch_count {
                    let sy = yc - th * 0.46 + th * tr::hash01(s.seed_index, sc, 61) * 0.92;
                    let s_len = th * (0.25 + 0.65 * tr::hash01(s.seed_index, sc, 73));
                    let s_start = (x1 - th * 0.15 * tr::hash01(s.seed_index, sc, 89)).max(x_solid);
                    let s_end = s_start + s_len;
                    let s_th = (th * 0.018).clamp(1.2, 3.5);
                    if s_end > s_start {
                        builder.move_to((s_start, sy - s_th * 0.5));
                        builder.line_to((s_end - s_th * 2.0, sy - s_th * 0.5));
                        builder.line_to((s_end, sy));
                        builder.line_to((s_end - s_th * 2.0, sy + s_th * 0.5));
                        builder.line_to((s_start, sy + s_th * 0.5));
                        builder.close();
                    }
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
    let radius = (std::f32::consts::PI * e).sin() * 0.14 * min_wh;
    let fx = tip.x - curl.dir_x * radius;
    let fy = tip.y - curl.dir_y * radius;
    // Keep side = away from the tip.
    let n = (-curl.dir_x, -curl.dir_y);
    let poly = half_plane_poly(w, h, Point::new(fx, fy), n);
    if poly.len() >= 3 {
        // Soft shadow on B along the fold line. Blur sigma is capped: large
        // radii are brutally expensive on the CPU rasterizer and add no
        // visible quality past ~12px.
        let shadow_w = (0.09 * min_wh * curl.shadow + 2.0).min(28.0);
        let sigma = (shadow_w / 2.0).min(12.0);
        let mut sp = Paint::default();
        sp.set_anti_alias(true);
        sp.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.38 * curl.shadow), None);
        sp.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma, None));
        // Shadow strip along the visible fold segment, thickened toward the
        // keep side. The segment is clipped to the viewport first so the
        // blur never processes huge offscreen regions.
        let dir = (-n.1, n.0); // along the fold
        let (fp0, fp1) = match clip_line_to_rect(Point::new(fx, fy), dir, w, h, shadow_w + 4.0) {
            Some(seg) => seg,
            None => {
                if e < 0.5 {
                    draw_full(canvas, img_a, None);
                }
                return;
            }
        };
        let mut builder = PathBuilder::new();
        builder.move_to((fp0.x + n.0 * shadow_w, fp0.y + n.1 * shadow_w));
        builder.line_to((fp1.x + n.0 * shadow_w, fp1.y + n.1 * shadow_w));
        builder.line_to((fp1.x - n.0 * shadow_w, fp1.y - n.1 * shadow_w));
        builder.line_to((fp0.x - n.0 * shadow_w, fp0.y - n.1 * shadow_w));
        builder.close();
        let shadow_path = builder.detach();
        canvas.save();
        canvas.clip_rect(Rect::from_wh(w, h), None, None);
        canvas.draw_path(&shadow_path, &sp);
        canvas.restore();

        // Outgoing page clipped to the keep side.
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
        canvas.restore();

        // Backface flap: visible fold segment -> tip.
        let mut fbuilder = PathBuilder::new();
        fbuilder.move_to((fp0.x, fp0.y));
        fbuilder.line_to((fp1.x, fp1.y));
        fbuilder.line_to((tip.x, tip.y));
        fbuilder.close();
        let flap = fbuilder.detach();
        // Only the small triangle near the fold reads as paper; clip it to
        // a band around the fold->tip area via the viewport clip.
        let cs = ColorSpace::new_srgb();
        let top = Point::new(fx, fy);
        let cols = [Color4f::new(0.92, 0.92, 0.94, 1.0), Color4f::new(0.55, 0.55, 0.58, 1.0)];
        let mut fp = Paint::default();
        fp.set_anti_alias(true);
        let colors_spec = Colors::new_evenly_spaced(&cols, TileMode::Clamp, Some(cs));
        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
        if let Some(sh) = gradient::shaders::linear_gradient((top, tip), &grad, None) {
            fp.set_shader(sh);
        }
        canvas.save();
        canvas.clip_rect(Rect::from_wh(w, h), None, None);
        canvas.draw_path(&flap, &fp);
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
            seed: 1234,
        }
    }

    #[test]
    fn bench_page_turn_1080p() {
        let (w, h) = (1920.0, 1080.0);
        let a = solid(w, h, 0.5, 0.2, 0.8);
        let b = solid(w, h, 0.0, 0.6, 0.4);
        let mut surf = skia_safe::surfaces::raster_n32_premul((w as i32, h as i32)).unwrap();
        let s = spec(TransitionKind::PageTurn);
        blend_transition(surf.canvas(), &a, &b, &s, 0.68, 99, w, h);
        // Perf guard: CPU blend of a full-HD cut must stay interactive even
        // in debug builds. (Catches e.g. unbounded blur radii.)
        for p in [0.1f32, 0.4, 0.68, 0.9] {
            let t = std::time::Instant::now();
            for _ in 0..5 {
                blend_transition(surf.canvas(), &a, &b, &s, p, 99, w, h);
            }
            let avg = t.elapsed() / 5;
            eprintln!("pageTurn p={} avg {:?}", p, avg);
            assert!(avg.as_millis() < 500, "pageTurn too slow at p={}: {:?}", p, avg);
        }
    }
}
