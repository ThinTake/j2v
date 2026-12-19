use j2v_timeline::types::{ResolvedNode, ResolvedProject, ResolvedScene};
use skia_safe::{BlendMode, Canvas, Color4f};

use crate::assets::ImageCache;
use crate::context::RenderContext;
use crate::fonts::FontRegistry;
use crate::lottie_node::LottieCache;
use crate::painter::paint_node_with_keyframes_and_errors;
use crate::math_node::MathCache;
use crate::qrcode_node::QrMatrixCache;
use crate::svg::SvgCache;
use crate::transition_blend::{blend_transition_with_errors, morph};
use crate::video::VideoCache;

pub struct SceneCaches<'a> {
    pub fonts: &'a FontRegistry,
    pub images: &'a ImageCache,
    pub videos: &'a VideoCache,
    pub lotties: &'a LottieCache,
    pub svgs: &'a SvgCache,
    pub qrs: &'a QrMatrixCache,
    pub audios: &'a j2v_audio::AudioCache,
    pub maths: &'a MathCache,
    pub layouts: crate::layout_bridge::SceneLayoutCache,
    pub paragraphs: crate::text::ParagraphCache,
    pub backgrounds: crate::background::BackgroundCache,
    pub keyframes: &'a std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>,
    pub fps: f32,
    pub shader_errors: crate::shader_node::ShaderErrorCollector,
}

pub fn render_project_frame(
    project: &ResolvedProject,
    time: f64,
    ctx: &mut RenderContext,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    audio_cache: &j2v_audio::AudioCache,
    math_cache: &MathCache,
) {
    let caches = SceneCaches {
        fonts: font_registry,
        images: image_cache,
        videos: video_cache,
        lotties: lottie_cache,
        svgs: svg_cache,
        qrs: qr_cache,
        audios: audio_cache,
        maths: math_cache,
        layouts: ctx.layout_cache.clone(),
        paragraphs: ctx.paragraph_cache.clone(),
        backgrounds: ctx.background_cache.clone(),
        keyframes: &project.keyframes,
        fps: project.fps as f32,
        shader_errors: ctx.shader_errors.clone(),
    };
    // The scene layouts are memoised in `caches.layouts`; they are
    // computed on demand for the scenes that are actually drawn. The
    // parallel renderer pre-warms the whole project once, before its
    // workers start, so that no frame pays the layout cost.
    let frame_state = project.get_frame_state(time);
    let w = project.width as f32;
    let h = project.height as f32;
    let (sx, sy) = ctx.canvas_scale();
    let is_scaled = (sx - 1.0).abs() > 1e-4 || (sy - 1.0).abs() > 1e-4;
    let blend_w = ctx.width as f32;
    let blend_h = ctx.height as f32;

    // 1. Live cut between two scenes: snapshot both, blend once.
    let mut rendered_transition = false;
    if let Some(ov) = frame_state.overlap {
        let out_scene = &project.scenes[ov.out_index];
        let in_scene = &project.scenes[ov.in_index];
        let out_local = time - out_scene.start_time;
        let in_local = time - in_scene.start_time;
        // Shared-element Magic Move: pair nodes by `morphId` across the cut.
        let morph_pairs = collect_morph_pairs(out_scene, in_scene);
        let use_morph = morph::is_triggered(
            ov.spec.preset,
            ov.spec.duration,
            !morph_pairs.is_empty(),
        );
        let morph_skip: Option<std::collections::HashSet<String>> = if use_morph {
            Some(morph_pairs.iter().map(|(id, _, _)| id.clone()).collect())
        } else {
            None
        };
        let pair = ctx.scratch_pair();
        match pair {
            Ok((surf_a, surf_b)) => {
                let t0 = std::time::Instant::now();
                {
                    let ca = surf_a.canvas();
                    if is_scaled {
                        ca.save();
                        ca.scale((sx, sy));
                    }
                    render_scene_into_with_skip(
                        ca,
                        project,
                        out_scene,
                        out_local,
                        &caches,
                        None,
                        true,
                        morph_skip.as_ref(),
                    );
                    if is_scaled {
                        ca.restore();
                    }
                }
                let t1 = std::time::Instant::now();
                {
                    let cb = surf_b.canvas();
                    if is_scaled {
                        cb.save();
                        cb.scale((sx, sy));
                    }
                    render_scene_into_with_skip(
                        cb,
                        project,
                        in_scene,
                        in_local,
                        &caches,
                        None,
                        true,
                        morph_skip.as_ref(),
                    );
                    if is_scaled {
                        cb.restore();
                    }
                }
                let t2 = std::time::Instant::now();
                let img_a = surf_a.image_snapshot();
                let img_b = surf_b.image_snapshot();
                let t3 = std::time::Instant::now();
                // Start from a clean base: every blend arm overdraws opaquely,
                // so no previous-frame pixel can leak through.
                ctx.surface.canvas().clear(skia_safe::Color::TRANSPARENT);
                blend_transition_with_errors(
                    ctx.surface.canvas(),
                    &img_a,
                    &img_b,
                    ov.spec,
                    ov.progress,
                    frame_state.frame_index,
                    blend_w,
                    blend_h,
                    caches.images.base_dir(),
                    Some(&caches.shader_errors),
                );
                if use_morph {
                    let canvas = ctx.surface.canvas();
                    if is_scaled {
                        canvas.save();
                        canvas.scale((sx, sy));
                    }
                    draw_morph_overlay(
                        canvas,
                        project,
                        &caches,
                        out_scene,
                        in_scene,
                        out_local,
                        in_local,
                        &morph_pairs,
                        ov.progress,
                    );
                    if is_scaled {
                        canvas.restore();
                    }
                }
                let t4 = std::time::Instant::now();
                if std::env::var("J2V_TRANSITION_TIMING").is_ok() {
                    eprintln!(
                        "overlap sceneA {:?} sceneB {:?} snapshot {:?} blend {:?}",
                        t1 - t0,
                        t2 - t1,
                        t3 - t2,
                        t4 - t3
                    );
                }
                rendered_transition = true;
            }
            Err(_) => {
                // Scratch allocation failed: fall through to a hard cut.
                let canvas = ctx.surface.canvas();
                if is_scaled {
                    canvas.save();
                    canvas.scale((sx, sy));
                }
                render_scene_into(
                    canvas,
                    project,
                    if ov.progress < 0.5 {
                        out_scene
                    } else {
                        in_scene
                    },
                    if ov.progress < 0.5 { out_local } else { in_local },
                    &caches,
                    None,
                    true,
                );
                if is_scaled {
                    canvas.restore();
                }
                rendered_transition = true;
            }
        }
    }

    // 2. First-scene entrance from the project background.
    if !rendered_transition {
        if let Some(edge) = frame_state.entrance {
            if edge.scene_index == 0 {
                let scene = &project.scenes[0];
                blend_edge_from_bg(ctx, project, scene, time - scene.start_time, edge.spec, edge.progress, frame_state.frame_index, &caches, true);
                rendered_transition = true;
            }
        }
    }

    // 3. Project outro into the background.
    if !rendered_transition {
        if let Some(edge) = frame_state.outro {
            if let Some(scene) = project.scenes.get(edge.scene_index) {
                blend_edge_from_bg(ctx, project, scene, time - scene.start_time, edge.spec, edge.progress, frame_state.frame_index, &caches, false);
                rendered_transition = true;
            }
        }
    }

    // 4. Steady state: direct render of every active scene.
    if !rendered_transition {
        let canvas = ctx.surface.canvas();
        if is_scaled {
            canvas.save();
            canvas.scale((sx, sy));
        }
        if frame_state.active_scenes.is_empty() {
            draw_project_background(canvas, &project.background, w, h, &caches.backgrounds);
        } else {
            for (idx, active_scene) in frame_state.active_scenes.iter().enumerate() {
                render_scene_into(
                    canvas,
                    project,
                    active_scene.scene,
                    active_scene.local_time,
                    &caches,
                    Some(&active_scene.active_nodes),
                    idx == 0,
                );
            }
        }
        if is_scaled {
            canvas.restore();
        }
    }

    // 5. Project-level overlay nodes rendered on top of composite canvas
    if !project.overlays.is_empty() {
        let canvas = ctx.surface.canvas();
        if is_scaled {
            canvas.save();
            canvas.scale((sx, sy));
        }
        render_overlays_into(
            canvas,
            project,
            time,
            &caches,
            Some(&frame_state.active_overlays),
        );
        if is_scaled {
            canvas.restore();
        }
    }
}

/// Entrance/outro edge: blend between the project background and a scene
/// snapshot using the same cut effects (A = solid bg, B = scene or vice
/// versa). `incoming` selects bg->scene (entrance) vs scene->bg (outro).
#[allow(clippy::too_many_arguments)]
fn blend_edge_from_bg(
    ctx: &mut RenderContext,
    project: &ResolvedProject,
    scene: &ResolvedScene,
    local_time: f64,
    spec: &j2v_timeline::types::ResolvedTransition,
    progress: f32,
    frame: u64,
    caches: &SceneCaches,
    incoming: bool,
) {
    let w = project.width as f32;
    let h = project.height as f32;
    let (sx, sy) = ctx.canvas_scale();
    let is_scaled = (sx - 1.0).abs() > 1e-4 || (sy - 1.0).abs() > 1e-4;
    let blend_w = ctx.width as f32;
    let blend_h = ctx.height as f32;
    // Edge base is always the project background: entrances arrive from it,
    // outros dissolve into it.
    match ctx.scratch_pair() {
        Ok((surf_a, surf_b)) => {
            {
                let ca = surf_a.canvas();
                if is_scaled {
                    ca.save();
                    ca.scale((sx, sy));
                }
                draw_project_background(ca, &project.background, w, h, &caches.backgrounds);
                if is_scaled {
                    ca.restore();
                }
            }
            {
                let cb = surf_b.canvas();
                if is_scaled {
                    cb.save();
                    cb.scale((sx, sy));
                }
                render_scene_into(cb, project, scene, local_time, caches, None, true);
                if is_scaled {
                    cb.restore();
                }
            }
            let img_bg = surf_a.image_snapshot();
            let img_scene = surf_b.image_snapshot();
            let (a, b) = if incoming {
                (&img_bg, &img_scene)
            } else {
                (&img_scene, &img_bg)
            };
            blend_transition_with_errors(
                ctx.surface.canvas(),
                a,
                b,
                spec,
                progress,
                frame,
                blend_w,
                blend_h,
                caches.images.base_dir(),
                Some(&caches.shader_errors),
            );
        }
        Err(_) => {
            // Fallback: plain alpha fade without snapshots.
            let canvas = ctx.surface.canvas();
            if is_scaled {
                canvas.save();
                canvas.scale((sx, sy));
            }
            draw_project_background(canvas, &project.background, w, h, &caches.backgrounds);
            render_scene_into(canvas, project, scene, local_time, caches, None, false);
            if is_scaled {
                canvas.restore();
            }
        }
    }
}

fn draw_project_background(
    canvas: &Canvas,
    project_bg: &str,
    w: f32,
    h: f32,
    backgrounds: &crate::background::BackgroundCache,
) {
    if let Some(image) = backgrounds.get_or_shaded(project_bg, w as i32, h as i32) {
        if !crate::background::background_is_opaque(project_bg) {
            // A translucent gradient would let stale scratch pixels show
            // through, so start from a clean surface.
            canvas.clear(skia_safe::Color::TRANSPARENT);
        }
        // Identity transform: Skia takes the fast 1:1 blit path.
        canvas.draw_image(&image, (0.0, 0.0), None);
        return;
    }
    let bg = project_background_color(project_bg);
    canvas.clear(bg_to_color(bg));
}

/// Paints a full-canvas scene background.
///
/// Gradients are shaded once into a cached raster image and blitted on
/// every later frame: shading 1920x1080 costs ~20 ms/frame, the blit ~2 ms.
fn paint_scene_background(
    canvas: &Canvas,
    bg: &str,
    w: f32,
    h: f32,
    backgrounds: &crate::background::BackgroundCache,
) {
    if let Some(image) = backgrounds.get_or_shaded(bg, w as i32, h as i32) {
        // Identity transform: Skia takes the fast 1:1 blit path.
        canvas.draw_image(&image, (0.0, 0.0), None);
        return;
    }

    let trimmed = bg.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("none")
        || crate::background::is_procedural_pattern(trimmed)
    {
        return;
    }
    let bg_color = match j2v_types::values::Color::parse(trimmed) {
        // A fully transparent background must leave the canvas clear, so
        // that `j2v frame`/`--alpha` keep their alpha channel instead of
        // getting an opaque black fill.
        Some(c) if c.a <= 0.0 => return,
        Some(c) => Color4f::new(c.r, c.g, c.b, c.a),
        // Unknown value: keep the visible black fallback.
        None => Color4f::new(0.0, 0.0, 0.0, 1.0),
    };

    canvas.draw_color(bg_color, BlendMode::SrcOver);
}

fn bg_to_color(c: Color4f) -> skia_safe::Color {
    skia_safe::Color::from_argb(
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn project_background_color(project_bg: &str) -> Color4f {
    // `Color::parse` understands `transparent` and named colours, so an
    // alpha project keeps its transparent edges during entrance/outro
    // blends instead of fading through opaque black.
    j2v_types::values::Color::parse(project_bg)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0))
}

/// Paints the background for a scene.
///
/// If `is_base_layer` is true (e.g. scratch surfaces, single-scene steady state,
/// or the base scene in a multi-scene frame), the scene paints its declared
/// background, or falls back to `project.background`.
/// If the scene background is translucent, the opaque project background is
/// drawn underneath it first.
/// If `is_base_layer` is false, only an explicitly declared scene background
/// is painted on top of the existing base layer.
fn paint_scene_background_layer(
    canvas: &Canvas,
    project: &ResolvedProject,
    scene: &ResolvedScene,
    is_base_layer: bool,
    caches: &SceneCaches,
) {
    let w = project.width as f32;
    let h = project.height as f32;
    match scene.background.as_deref() {
        Some(bg) => {
            let trimmed = bg.trim();
            if trimmed.eq_ignore_ascii_case("transparent") {
                if is_base_layer {
                    canvas.clear(skia_safe::Color::TRANSPARENT);
                }
            } else if crate::background::background_is_opaque(trimmed) {
                paint_scene_background(canvas, trimmed, w, h, &caches.backgrounds);
            } else {
                if is_base_layer {
                    draw_project_background(canvas, &project.background, w, h, &caches.backgrounds);
                }
                paint_scene_background(canvas, trimmed, w, h, &caches.backgrounds);
            }
        }
        None => {
            if is_base_layer {
                draw_project_background(canvas, &project.background, w, h, &caches.backgrounds);
            }
        }
    }
}

/// Renders one scene (background + active nodes) onto `canvas`.
pub fn render_scene_into(
    canvas: &Canvas,
    project: &ResolvedProject,
    scene: &ResolvedScene,
    local_time: f64,
    caches: &SceneCaches,
    pre_collected_active_nodes: Option<&[j2v_timeline::query::ActiveNodeState<'_>]>,
    is_base_layer: bool,
) {
    render_scene_into_with_skip(
        canvas,
        project,
        scene,
        local_time,
        caches,
        pre_collected_active_nodes,
        is_base_layer,
        None,
    )
}

/// Skip-aware scene render for Magic Move base passes. Matched `morphId`s are
/// skipped so they aren't double-drawn beneath the interpolated element.
pub fn render_scene_into_with_skip(
    canvas: &Canvas,
    project: &ResolvedProject,
    scene: &ResolvedScene,
    local_time: f64,
    caches: &SceneCaches,
    pre_collected_active_nodes: Option<&[j2v_timeline::query::ActiveNodeState<'_>]>,
    is_base_layer: bool,
    skip_morph_ids: Option<&std::collections::HashSet<String>>,
) {
    // 1. Draw scene / project background layer
    paint_scene_background_layer(canvas, project, scene, is_base_layer, caches);

    // 2. Compute scene layout via Taffy and text measurement bridge.
    // Property animations that affect layout are evaluated at this frame's
    // local time; scenes without such animations keep their cached layout.
    let scene_nodes: Vec<&_> = scene.nodes.iter().collect();
    let layout = caches.layouts.get_or_compute_at(
        &scene.id,
        &scene_nodes,
        project.width as f32,
        project.height as f32,
        caches.fonts,
        local_time,
        project.fps,
    );

    let fallback_nodes;
    let active_nodes: &[j2v_timeline::query::ActiveNodeState<'_>] = match pre_collected_active_nodes {
        Some(nodes) => nodes,
        None => {
            fallback_nodes = j2v_timeline::query::collect_active_nodes(&scene.nodes, local_time, project.fps);
            &fallback_nodes
        }
    };
    let active_map: std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>> =
        active_nodes
            .iter()
            .map(|an| (crate::layout_bridge::get_node_key(an.node), an))
            .collect();

    // 3. Paint top-level scene nodes hierarchically sorted by z-index
    for root_node in crate::painter::get_sorted_children_at(&scene.nodes, Some(&active_map)) {
        let key = crate::layout_bridge::get_node_key(root_node);
        if let Some(active_state) = active_map.get(&key) {
            // 9A: a top-level `display: contents` root has no box/bounds in
            // layout; pass a zero anchor rect — its spliced children paint
            // from bounds relative to the viewport origin.
            let contents_zero;
            let bounds = match layout.node_bounds.get(&key) {
                Some(b) => Some(b),
                None if crate::painter::is_display_contents_node(root_node) => {
                    contents_zero = kurbo::Rect::new(0.0, 0.0, 0.0, 0.0);
                    Some(&contents_zero)
                }
                None => None,
            };
            if let Some(bounds) = bounds {
                paint_node_with_keyframes_and_errors(
                    canvas,
                    root_node,
                    active_state,
                    *bounds,
                    Some(&layout),
                    Some(&active_map),
                    caches.fonts,
                    caches.images,
                    caches.videos,
                    caches.lotties,
                    caches.svgs,
                    caches.qrs,
                    Some(&caches.paragraphs),
                    caches.audios,
                    caches.maths,
                    Some(caches.keyframes),
                    caches.fps,
                    skip_morph_ids,
                    Some(&caches.shader_errors),
                    scene.start_time,
                );
            }
        }
    }
}

/// Collects `morphId -> node` (first occurrence wins) recursing into children.
fn collect_morph_nodes<'a>(
    nodes: &'a [ResolvedNode],
    map: &mut std::collections::HashMap<String, &'a ResolvedNode>,
) {
    for n in nodes {
        if let Some(id) = crate::painter::morph_id_of(&n.node) {
            map.entry(id.to_string()).or_insert(n);
        }
        if !n.children.is_empty() {
            collect_morph_nodes(&n.children, map);
        }
    }
}

/// Pairs nodes sharing a `morphId` across adjacent scenes. Duplicate ids
/// within one scene warn at validation time; the first occurrence wins here.
fn collect_morph_pairs<'a>(
    out_scene: &'a ResolvedScene,
    in_scene: &'a ResolvedScene,
) -> Vec<(String, &'a ResolvedNode, &'a ResolvedNode)> {
    let mut map_a = std::collections::HashMap::new();
    let mut map_b = std::collections::HashMap::new();
    collect_morph_nodes(&out_scene.nodes, &mut map_a);
    collect_morph_nodes(&in_scene.nodes, &mut map_b);
    let mut pairs = Vec::new();
    for (id, a) in map_a {
        if let Some(b) = map_b.remove(&id) {
            pairs.push((id, a, b));
        }
    }
    pairs.sort_by(|x, y| x.0.cmp(&y.0));
    pairs
}

/// Magic Move overlay: interpolates each matched pair's absolute Taffy box,
/// `borderRadius`, and `backgroundColor` (Oklab), crossfades full node
/// subtrees via offscreen surfaces, and composites on top of the blended base.
#[allow(clippy::too_many_arguments)]
fn draw_morph_overlay(
    canvas: &Canvas,
    project: &ResolvedProject,
    caches: &SceneCaches,
    out_scene: &ResolvedScene,
    in_scene: &ResolvedScene,
    out_local: f64,
    in_local: f64,
    pairs: &[(String, &ResolvedNode, &ResolvedNode)],
    progress: f32,
) {
    if pairs.is_empty() {
        return;
    }
    let e = morph::eased_progress(progress);
    let w = project.width as f32;
    let h = project.height as f32;

    let out_nodes: Vec<&ResolvedNode> = out_scene.nodes.iter().collect();
    let in_nodes: Vec<&ResolvedNode> = in_scene.nodes.iter().collect();
    let layout_a = caches.layouts.get_or_compute_at(
        &out_scene.id,
        &out_nodes,
        w,
        h,
        caches.fonts,
        out_local,
        project.fps,
    );
    let layout_b = caches.layouts.get_or_compute_at(
        &in_scene.id,
        &in_nodes,
        w,
        h,
        caches.fonts,
        in_local,
        project.fps,
    );

    // Active states for isolated subtree renders (fall back to bg rect when
    // a morph node is inactive at the sampled local time).
    let active_a = j2v_timeline::query::collect_active_nodes(&out_scene.nodes, out_local, project.fps);
    let active_b = j2v_timeline::query::collect_active_nodes(&in_scene.nodes, in_local, project.fps);
    let map_a: std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>> = active_a
        .iter()
        .map(|an| (crate::layout_bridge::get_node_key(an.node), an))
        .collect();
    let map_b: std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>> = active_b
        .iter()
        .map(|an| (crate::layout_bridge::get_node_key(an.node), an))
        .collect();

    for (id, node_a, node_b) in pairs {
        let key_a = crate::layout_bridge::get_node_key(node_a);
        let key_b = crate::layout_bridge::get_node_key(node_b);
        let bounds_a = layout_a
            .abs_node_bounds
            .get(&key_a)
            .or_else(|| layout_a.node_bounds.get(&key_a));
        let bounds_b = layout_b
            .abs_node_bounds
            .get(&key_b)
            .or_else(|| layout_b.node_bounds.get(&key_b));
        let (Some(ba), Some(bb)) = (bounds_a, bounds_b) else {
            continue;
        };
        if ba.width() <= 0.5 || ba.height() <= 0.5 || bb.width() <= 0.5 || bb.height() <= 0.5 {
            continue;
        }
        let interp = morph::lerp_kurbo_rect(*ba, *bb, e);
        let iw = interp.width() as f32;
        let ih = interp.height() as f32;
        if iw <= 0.5 || ih <= 0.5 {
            continue;
        }
        let dst = skia_safe::Rect::from_xywh(
            interp.x0 as f32,
            interp.y0 as f32,
            iw,
            ih,
        );

        let wa = ba.width() as f32;
        let ha = ba.height() as f32;
        let wb = bb.width() as f32;
        let hb = bb.height() as f32;
        let bg = morph::lerp_bg(
            morph::node_bg(&node_a.node),
            morph::node_bg(&node_b.node),
            e,
        );
        let radius = morph::lerp_radius(
            morph::node_radius(&node_a.node, wa, ha),
            morph::node_radius(&node_b.node, wb, hb),
            e,
        )
        .clamp(0.0, (iw.min(ih) * 0.5).max(0.0));

        // Render the full subtree of both matched nodes into offscreen surfaces
        // and crossfade into the interpolated rect. Containers fall back to the
        // interpolated bg only when inactive at this timestamp or allocation fails.
        let mut drew_content = false;
        if let (Some(st_a), Some(st_b)) =
            (map_a.get(&key_a), map_b.get(&key_b))
        {
            let nested_skip: Option<std::collections::HashSet<String>> = if pairs.len() > 1
                && (!node_a.children.is_empty() || !node_b.children.is_empty())
            {
                let set: std::collections::HashSet<String> = pairs
                    .iter()
                    .filter(|(pid, _, _)| pid != id)
                    .map(|(pid, _, _)| pid.clone())
                    .collect();
                if set.is_empty() { None } else { Some(set) }
            } else {
                None
            };
            if let Some(pair) = render_morph_subtree_pair(
                caches,
                node_a,
                *st_a,
                &layout_a,
                &map_a,
                wa,
                ha,
                node_b,
                *st_b,
                &layout_b,
                &map_b,
                wb,
                hb,
                nested_skip.as_ref(),
                out_scene.start_time,
                in_scene.start_time,
            ) {
                canvas.save();
                if radius > 0.5 {
                    let rrect = skia_safe::RRect::new_rect_xy(dst, radius, radius);
                    canvas.clip_rrect(rrect, None, true);
                } else {
                    canvas.clip_rect(dst, None, true);
                }
                if e < 0.999 {
                    let mut pa = skia_safe::Paint::default();
                    pa.set_alpha(((1.0 - e).clamp(0.0, 1.0) * 255.0).round() as u8);
                    canvas.draw_image_rect(
                        &pair.0,
                        None,
                        dst,
                        &pa,
                    );
                }
                if e > 0.001 {
                    let mut pb = skia_safe::Paint::default();
                    pb.set_alpha((e.clamp(0.0, 1.0) * 255.0).round() as u8);
                    canvas.draw_image_rect(
                        &pair.1,
                        None,
                        dst,
                        &pb,
                    );
                }
                canvas.restore();
                drew_content = true;
            }
        }
        if !drew_content {
            if let Some(c) = bg {
                let mut paint = skia_safe::Paint::default();
                paint.set_anti_alias(true);
                paint.set_color4f(Color4f::new(c.r, c.g, c.b, c.a), None);
                if radius > 0.5 {
                    canvas.draw_rrect(skia_safe::RRect::new_rect_xy(dst, radius, radius), &paint);
                } else {
                    canvas.draw_rect(dst, &paint);
                }
            }
        }
    }
}

/// Renders two matched morph node subtrees into offscreen surfaces of their own
/// sizes using their resolved scene layouts and active states. Returns `None`
/// when surfaces can't be allocated so the caller falls back to the interpolated
/// background rect.
#[allow(clippy::too_many_arguments)]
fn render_morph_subtree_pair(
    caches: &SceneCaches,
    node_a: &ResolvedNode,
    st_a: &j2v_timeline::query::ActiveNodeState<'_>,
    layout_a: &crate::layout_bridge::ComputedSceneLayout,
    active_map_a: &std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>>,
    wa: f32,
    ha: f32,
    node_b: &ResolvedNode,
    st_b: &j2v_timeline::query::ActiveNodeState<'_>,
    layout_b: &crate::layout_bridge::ComputedSceneLayout,
    active_map_b: &std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>>,
    wb: f32,
    hb: f32,
    nested_skip: Option<&std::collections::HashSet<String>>,
    out_scene_start: f64,
    in_scene_start: f64,
) -> Option<(skia_safe::Image, skia_safe::Image)> {
    let wai = wa.round().clamp(2.0, 2048.0) as i32;
    let hai = ha.round().clamp(2.0, 2048.0) as i32;
    let wbi = wb.round().clamp(2.0, 2048.0) as i32;
    let hbi = hb.round().clamp(2.0, 2048.0) as i32;
    let mut surf_a = skia_safe::surfaces::raster_n32_premul((wai, hai))?;
    let mut surf_b = skia_safe::surfaces::raster_n32_premul((wbi, hbi))?;
    surf_a.canvas().clear(skia_safe::Color::TRANSPARENT);
    surf_b.canvas().clear(skia_safe::Color::TRANSPARENT);
    let bounds_a = kurbo::Rect::new(0.0, 0.0, wai as f64, hai as f64);
    let bounds_b = kurbo::Rect::new(0.0, 0.0, wbi as f64, hbi as f64);
    paint_node_with_keyframes_and_errors(
        surf_a.canvas(),
        node_a,
        st_a,
        bounds_a,
        Some(layout_a),
        Some(active_map_a),
        caches.fonts,
        caches.images,
        caches.videos,
        caches.lotties,
        caches.svgs,
        caches.qrs,
        Some(&caches.paragraphs),
        caches.audios,
        caches.maths,
        Some(caches.keyframes),
        caches.fps,
        nested_skip,
        Some(&caches.shader_errors),
        out_scene_start,
    );
    paint_node_with_keyframes_and_errors(
        surf_b.canvas(),
        node_b,
        st_b,
        bounds_b,
        Some(layout_b),
        Some(active_map_b),
        caches.fonts,
        caches.images,
        caches.videos,
        caches.lotties,
        caches.svgs,
        caches.qrs,
        Some(&caches.paragraphs),
        caches.audios,
        caches.maths,
        Some(caches.keyframes),
        caches.fps,
        nested_skip,
        Some(&caches.shader_errors),
        in_scene_start,
    );
    Some((surf_a.image_snapshot(), surf_b.image_snapshot()))
}

/// Renders project-level overlay nodes onto `canvas` on top of all scenes.
pub fn render_overlays_into(
    canvas: &Canvas,
    project: &ResolvedProject,
    global_time: f64,
    caches: &SceneCaches,
    pre_collected_active_overlays: Option<&[j2v_timeline::query::ActiveNodeState<'_>]>,
) {
    if project.overlays.is_empty() {
        return;
    }

    let overlay_nodes: Vec<&_> = project.overlays.iter().collect();
    let layout = caches.layouts.get_or_compute_at(
        crate::layout_bridge::OVERLAYS_LAYOUT_KEY,
        &overlay_nodes,
        project.width as f32,
        project.height as f32,
        caches.fonts,
        global_time,
        project.fps,
    );

    let fallback_nodes;
    let active_nodes: &[j2v_timeline::query::ActiveNodeState<'_>] = match pre_collected_active_overlays {
        Some(nodes) => nodes,
        None => {
            fallback_nodes = j2v_timeline::query::collect_active_nodes(&project.overlays, global_time, project.fps);
            &fallback_nodes
        }
    };

    if active_nodes.is_empty() {
        return;
    }

    let active_map: std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>> =
        active_nodes
            .iter()
            .map(|an| (crate::layout_bridge::get_node_key(an.node), an))
            .collect();

    // Paint top-level overlay nodes hierarchically sorted by z-index
    for root_node in crate::painter::get_sorted_children_at(&project.overlays, Some(&active_map)) {
        let key = crate::layout_bridge::get_node_key(root_node);
        if let Some(active_state) = active_map.get(&key) {
            // 9A: a top-level `display: contents` root has no box/bounds in
            // layout; pass a zero anchor rect — its spliced children paint
            // from bounds relative to the viewport origin.
            let contents_zero;
            let bounds = match layout.node_bounds.get(&key) {
                Some(b) => Some(b),
                None if crate::painter::is_display_contents_node(root_node) => {
                    contents_zero = kurbo::Rect::new(0.0, 0.0, 0.0, 0.0);
                    Some(&contents_zero)
                }
                None => None,
            };
            if let Some(bounds) = bounds {
                paint_node_with_keyframes_and_errors(
                    canvas,
                    root_node,
                    active_state,
                    *bounds,
                    Some(&layout),
                    Some(&active_map),
                    caches.fonts,
                    caches.images,
                    caches.videos,
                    caches.lotties,
                    caches.svgs,
                    caches.qrs,
                    Some(&caches.paragraphs),
                    caches.audios,
                    caches.maths,
                    Some(caches.keyframes),
                    caches.fps,
                    None,
                    Some(&caches.shader_errors),
                    0.0,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_scene_project(preset_json: &str) -> j2v_timeline::types::ResolvedProject {
        let json = format!(
            r##"{{
                "version": "1.0",
                "meta": {{"title": "t", "width": 160, "height": 90, "fps": 30, "background": "#000000"}},
                "scenes": [
                    {{"id": "a", "duration": "2s", "background": "#dc2626",
                      "nodes": [{{"tag": "h1", "content": "AAA", "style": {{"color": "#ffffff", "fontSize": "24px"}}}}]}},
                    {{"id": "b", "duration": "2s", "background": "#2563eb",
                      "transition": {},
                      "nodes": [{{"tag": "h1", "content": "BBB", "style": {{"color": "#ffffff", "fontSize": "24px"}}}}]}}
                ]
            }}"##,
            preset_json
        );
        let proj = j2v_types::parse_project_json(&json).expect("parse");
        j2v_timeline::resolve_project(&proj).expect("resolve")
    }

    fn render_at(
        resolved: &j2v_timeline::types::ResolvedProject,
        t: f64,
        ctx: &mut RenderContext,
    ) -> Vec<u8> {
        let fonts = FontRegistry::new();
        let images = ImageCache::new();
        let videos = VideoCache::new();
        let lotties = LottieCache::new();
        let svgs = SvgCache::new();
        let qrs = QrMatrixCache::new();
        let maths = MathCache::new();
        render_project_frame(
            resolved, t, ctx, &fonts, &images, &videos, &lotties, &svgs, &qrs,
            &j2v_audio::AudioCache::new(), &maths,
        );
        let mut buf = vec![0u8; 160 * 90 * 4];
        ctx.extract_pixels(&mut buf).expect("pixels");
        buf
    }

    fn frac_diff(a: &[u8], b: &[u8]) -> f64 {
        assert_eq!(a.len(), b.len());
        let n = a.len() / 4;
        let mut diff = 0u64;
        for i in 0..n {
            let d = (a[i * 4] as i32 - b[i * 4] as i32).abs()
                + (a[i * 4 + 1] as i32 - b[i * 4 + 1] as i32).abs()
                + (a[i * 4 + 2] as i32 - b[i * 4 + 2] as i32).abs();
            if d > 24 {
                diff += 1;
            }
        }
        diff as f64 / n as f64
    }

    /// Every preset: cut window [1.5, 2.0). Midpoint must be a true blend
    /// (differs from both sides) and deterministic across renders.
    /// `cuts/<preset>.json` cases generated from this table.
    #[test]
    fn test_all_preset_midpoints_blend_and_repeat() {
        let cases = [
            (r#"{"preset": "cut", "duration": "0.5s"}"#, true),
            (r#"{"preset": "fade", "duration": "0.5s"}"#, false),
            (r#"{"preset": "dissolve", "duration": "0.5s"}"#, false),
            (r#"{"preset": "fadeToBlack", "duration": "0.5s"}"#, false),
            (r#"{"preset": "slideLeft", "duration": "0.5s"}"#, false),
            (r#"{"preset": "slideRight", "duration": "0.5s"}"#, false),
            (r#"{"preset": "slideUp", "duration": "0.5s"}"#, false),
            (r#"{"preset": "slideDown", "duration": "0.5s"}"#, false),
            (r#"{"preset": "wipeLeft", "duration": "0.5s"}"#, false),
            (r#"{"preset": "wipeRight", "duration": "0.5s"}"#, false),
            (r#"{"preset": "wipeUp", "duration": "0.5s"}"#, false),
            (r#"{"preset": "wipeDown", "duration": "0.5s"}"#, false),
            (r#"{"preset": "diagonalWipe", "duration": "0.5s", "angle": 30}"#, false),
            (r#"{"preset": "zoomIn", "duration": "0.5s"}"#, false),
            (r#"{"preset": "zoomOut", "duration": "0.5s"}"#, false),
            (r#"{"preset": "blinds", "duration": "0.5s", "count": 6}"#, false),
            (r#"{"preset": "blinds", "duration": "0.5s", "count": 6, "direction": "vertical"}"#, false),
            (r#"{"preset": "pixelate", "duration": "0.5s"}"#, false),
            (r#"{"preset": "paintBrush", "duration": "0.5s", "count": 3}"#, false),
            (r#"{"preset": "liquidStreaks", "duration": "0.5s"}"#, false),
            (r#"{"preset": "liquidDrops", "duration": "0.5s", "count": 5}"#, false),
            (r#"{"preset": "glitch", "duration": "0.5s"}"#, false),
            (r#"{"preset": "glitchReveal", "duration": "0.5s"}"#, false),
            (r#"{"preset": "pageTurn", "duration": "0.5s"}"#, false),
            (r##"{"preset": "inkDrop", "duration": "0.5s", "color": "#C8102E"}"##, false),
            (r##"{"preset": "inkDrop", "duration": "0.5s"}"##, false),
            (r##"{"preset": "blockReveal", "duration": "0.5s", "color": "#C8102E"}"##, false),
        ];
        for (preset_json, is_cut) in cases {
            let resolved = two_scene_project(preset_json);
            let mut ctx = RenderContext::new(160, 90).unwrap();
            let before = render_at(&resolved, 1.0, &mut ctx);
            let mid = render_at(&resolved, 1.75, &mut ctx);
            let after = render_at(&resolved, 2.5, &mut ctx);
            // Sanity: endpoints are pure scenes.
            assert!(
                frac_diff(&before, &after) > 0.5,
                "{}: endpoints should differ strongly",
                preset_json
            );
            if is_cut {
                // No overlap for cuts: B starts right at 2.0, so 1.75 is pure A.
                assert_eq!(mid, before, "{}: cut midpoint is still A", preset_json);
                assert!(
                    frac_diff(&mid, &after) > 0.5,
                    "{}: cut midpoint differs from B",
                    preset_json
                );
            } else {
                assert!(
                    frac_diff(&mid, &before) > 0.02,
                    "{}: midpoint should differ from A",
                    preset_json
                );
                assert!(
                    frac_diff(&mid, &after) > 0.02,
                    "{}: midpoint should differ from B",
                    preset_json
                );
            }
            // Determinism: same timestamp renders byte-identical pixels.
            let mid2 = render_at(&resolved, 1.75, &mut ctx);
            assert_eq!(mid, mid2, "{}: must be deterministic", preset_json);
        }
    }

    #[test]
    fn test_outro_fades_to_project_background() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "t", "width": 160, "height": 90, "fps": 30, "background": "#000000"},
            "outro": {"preset": "fade", "duration": "0.5s"},
            "scenes": [
                {"id": "a", "duration": "2s", "background": "#dc2626",
                 "nodes": [{"tag": "h1", "content": "AAA", "style": {"color": "#ffffff", "fontSize": "24px"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        assert!(resolved.outro.is_some());
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let steady = render_at(&resolved, 1.0, &mut ctx);
        let tail = render_at(&resolved, 1.9, &mut ctx);
        assert!(
            frac_diff(&steady, &tail) > 0.02,
            "outro tail should fade toward background"
        );
    }

    #[test]
    fn test_attrs_text_fallback_renders_visible_text() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "t", "width": 160, "height": 90, "fps": 30, "background": "#000000"},
            "scenes": [
                {"id": "a", "duration": "2s",
                 "nodes": [{"tag": "h1", "attrs": {"text": "AAA"}, "style": {"color": "#ffffff", "fontSize": "24px"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let frame = render_at(&resolved, 1.0, &mut ctx);
        let light_pixels = frame
            .chunks_exact(4)
            .filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200)
            .count();
        assert!(
            light_pixels > 0,
            "attrs.text should render as visible text for text tags"
        );
    }

    #[test]
    fn test_gradient_project_background_entrance_and_outro() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "t", "width": 160, "height": 90, "fps": 30, "background": "linear-gradient(90deg, #10b981, #6366f1)"},
            "outro": {"preset": "fade", "duration": "0.5s"},
            "scenes": [
                {"id": "a", "duration": "2s", "background": "#dc2626",
                 "transition": {"preset": "fade", "duration": "0.5s"},
                 "nodes": [{"tag": "h1", "content": "AAA", "style": {"color": "#ffffff", "fontSize": "24px"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let entrance = render_at(&resolved, 0.1, &mut ctx);
        let steady = render_at(&resolved, 1.0, &mut ctx);
        let outro = render_at(&resolved, 1.9, &mut ctx);
        assert!(frac_diff(&entrance, &steady) > 0.02, "entrance blends from gradient background");
        assert!(frac_diff(&outro, &steady) > 0.02, "outro blends to gradient background");
    }

    #[test]
    fn test_root_scene_nodes_sorted_by_z_index() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "z-index test", "width": 100, "height": 100, "fps": 30},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "1s",
                    "nodes": [
                        {
                            "tag": "div",
                            "style": {
                                "position": "absolute",
                                "left": "0px",
                                "top": "0px",
                                "width": "100px",
                                "height": "100px",
                                "zIndex": 99,
                                "background": "#ff0000"
                            }
                        },
                        {
                            "tag": "div",
                            "style": {
                                "position": "absolute",
                                "left": "0px",
                                "top": "0px",
                                "width": "100px",
                                "height": "100px",
                                "zIndex": 1,
                                "background": "#0000ff"
                            }
                        }
                    ]
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(100, 100).unwrap();
        let frame = render_at(&resolved, 0.5, &mut ctx);

        // Center pixel (50, 50): index = (50 * 100 + 50) * 4
        let idx = (50 * 100 + 50) * 4;
        let r = frame[idx];
        let _g = frame[idx + 1];
        let b = frame[idx + 2];

        // Since zIndex 99 (red) is higher than zIndex 1 (blue), red must be on top!
        assert!(r > 200, "Expected red pixel on top due to zIndex 99, got r={}", r);
        assert!(b < 50, "Expected low blue value, got b={}", b);
    }

    #[test]
    fn test_animated_z_index_updates_stacking_order() {
        // Two overlapping boxes: blue sits at zIndex 10, red starts at 1 and
        // animates to 20. Early in the animation blue is on top; late in the
        // animation red must have overtaken it.
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "animated z-index", "width": 100, "height": 100, "fps": 30},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "2s",
                    "nodes": [
                        {
                            "tag": "div",
                            "style": {
                                "position": "absolute",
                                "left": "0px",
                                "top": "0px",
                                "width": "100px",
                                "height": "100px",
                                "zIndex": 10,
                                "background": "#0000ff"
                            }
                        },
                        {
                            "tag": "div",
                            "style": {
                                "position": "absolute",
                                "left": "0px",
                                "top": "0px",
                                "width": "100px",
                                "height": "100px",
                                "zIndex": 1,
                                "background": "#ff0000"
                            },
                            "animations": [{
                                "trigger": "0s",
                                "duration": "1s",
                                "easing": "linear",
                                "properties": {
                                    "zIndex": {"from": 1, "to": 20}
                                }
                            }]
                        }
                    ]
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(100, 100).unwrap();
        let idx = (50 * 100 + 50) * 4;

        let early = render_at(&resolved, 0.1, &mut ctx);
        assert!(
            early[idx + 2] > 200 && early[idx] < 50,
            "blue should be on top early, got r={} b={}",
            early[idx],
            early[idx + 2]
        );

        let late = render_at(&resolved, 0.9, &mut ctx);
        assert!(
            late[idx] > 200 && late[idx + 2] < 50,
            "red should be on top late, got r={} b={}",
            late[idx],
            late[idx + 2]
        );
    }

    #[test]
    fn test_transparent_background_keeps_alpha() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "alpha", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {"id": "a", "duration": "1s", "background": "transparent",
                 "nodes": [{"tag": "h1", "content": "AAA", "style": {"color": "#ffffff", "fontSize": "24px"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let frame = render_at(&resolved, 0.5, &mut ctx);

        // The empty top-left corner must be fully transparent, not black.
        assert_eq!(&frame[..4], &[0, 0, 0, 0], "background must stay transparent");
        // The heading itself must be opaque.
        assert!(
            frame.chunks_exact(4).any(|px| px[3] == 255),
            "drawn content must remain opaque"
        );
    }

    #[test]
    fn test_opacity_layer_does_not_clip_box_shadow() {
        // A node with opacity < 1 is drawn through a saveLayer. The layer
        // bounds must include the node's own shadow, otherwise the shadow is
        // cut off at the border box while the node animates/fades.
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "shadow", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {"id": "a", "duration": "1s", "background": "transparent",
                 "nodes": [{
                    "tag": "div",
                    "style": {
                        "position": "absolute",
                        "left": "40px",
                        "top": "20px",
                        "width": "40px",
                        "height": "40px",
                        "background": "#ffffff",
                        "opacity": 0.5,
                        "boxShadow": "0 0 10px rgba(0, 0, 0, 1)"
                    }
                 }]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let frame = render_at(&resolved, 0.5, &mut ctx);

        // 3 px to the right of the node's right edge (x = 80), on the shadow.
        let idx = (40 * 160 + 83) * 4;
        assert!(
            frame[idx + 3] > 0,
            "shadow outside the node must survive the opacity layer, got alpha {}",
            frame[idx + 3]
        );
        // Well away from the node there is still nothing.
        assert_eq!(frame[3], 0, "far corner must stay transparent");
    }

    #[test]
    fn test_percentage_translate_centers_element() {
        // `translateX(-50%)` must resolve against the element's own width.
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "pct", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {"id": "a", "duration": "1s", "background": "transparent",
                 "nodes": [{
                    "tag": "div",
                    "style": {
                        "position": "absolute",
                        "left": "50%",
                        "top": "20px",
                        "width": "40px",
                        "height": "40px",
                        "background": "#ffffff",
                        "transform": "translateX(-50%)"
                    }
                 }]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let frame = render_at(&resolved, 0.5, &mut ctx);

        // Centred: the box spans x = 60..100, so x = 59 is empty and x = 80
        // (the middle) is opaque.
        assert_eq!(frame[(40 * 160 + 59) * 4 + 3], 0, "left of centred box");
        assert_eq!(frame[(40 * 160 + 80) * 4 + 3], 255, "middle of centred box");
        assert_eq!(frame[(40 * 160 + 101) * 4 + 3], 0, "right of centred box");
    }

    #[test]
    fn test_layout_property_animations_resize_and_move_node() {
        // width/height/top are layout properties: the Taffy layout (and thus
        // the painted bounds) must be recomputed at the frame's local time.
        // Before the fix the layout came from the static scene tree, so every
        // frame painted the same 20x20 box at top=10.
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "layout anim", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {"id": "a", "duration": "2s", "background": "transparent",
                 "nodes": [{
                    "tag": "div",
                    "id": "box",
                    "style": {
                        "position": "absolute",
                        "left": "0px",
                        "top": "10px",
                        "width": "20px",
                        "height": "20px",
                        "background": "#ffffff"
                    },
                    "animations": [{
                        "trigger": "0s",
                        "duration": "1s",
                        "easing": "linear",
                        "properties": {
                            "width": {"from": "20px", "to": "80px"},
                            "height": {"from": "20px", "to": "40px"},
                            "top": {"from": "10px", "to": "60px"}
                        }
                    }]
                 }]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let early = render_at(&resolved, 0.1, &mut ctx);
        let late = render_at(&resolved, 0.9, &mut ctx);

        // Early: box spans x=0..22, y=10..32.
        assert_eq!(early[(20 * 160 + 10) * 4 + 3], 255, "early box is visible");
        assert_eq!(early[(55 * 160 + 60) * 4 + 3], 0, "early box is still small");

        // Late: box spans x=0..74, y=~58..94 (clipped at the canvas bottom).
        assert_eq!(late[(65 * 160 + 60) * 4 + 3], 255, "late box grew and moved down");
        assert_eq!(late[(20 * 160 + 10) * 4 + 3], 0, "late box moved away from the top");
    }

    #[test]
    fn test_transparent_project_background_during_entrance() {
        // Entrance blends the first scene with the project background; with
        // a transparent project background the corners must stay clear
        // instead of fading through opaque black.
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "alpha", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {"id": "a", "duration": "1s", "background": "#dc2626",
                 "transition": {"preset": "fade", "duration": "0.5s"},
                 "nodes": [{"tag": "h1", "content": "AAA", "style": {"color": "#ffffff", "fontSize": "24px"}}]}
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let entrance = render_at(&resolved, 0.05, &mut ctx);
        let corner_alpha = entrance[3];
        assert!(
            corner_alpha < 64,
            "corner should still be mostly transparent during entrance, got alpha {}",
            corner_alpha
        );
    }

    /// Baked frame dynamics (`={{ }}` / `onFrame`) render through layout +
    /// paint deterministically: same timestamp twice (fresh contexts) is
    /// byte-identical, reactive content differs across the node lifespan,
    /// and a stateful spring converges instead of freezing.
    #[test]
    fn test_baked_frame_dynamics_render_and_repeat() {
        let dir = tempfile::tempdir().unwrap();
        let raw = r##"{
            "version": "1.0",
            "meta": {"title": "t", "width": 160, "height": 90, "fps": 30, "background": "#000000"},
            "scenes": [
                {"id": "a", "duration": "2s", "background": "#101418",
                 "nodes": [
                    {"tag": "span",
                     "id": "count",
                     "attrs": {"target": 1000},
                     "content": "={{ format_number(lerp(0, props.target, ease_out_cubic(progress)), 0) }}",
                     "style": {"color": "#ffffff", "fontSize": "24px"}},
                    {"tag": "div",
                     "id": "pulse",
                     "start": "0.5s", "duration": "1s",
                     "onFrame": "if !state.contains(\"x\") { state.x = 0.0; } state.x += 1.0; #{ style: #{ transform: `translateX(${round(state.x, 1)}px)` } }",
                     "style": {"position": "absolute", "left": "10px", "top": "10px", "width": "20px", "height": "20px", "background": "#38bdf8"}}
                 ]}
            ]
        }"##;
        let (project, _) =
            j2v_template::parse_project_with_templates(raw, dir.path()).expect("template load");
        let mut resolved = j2v_timeline::resolve_project(&project).expect("resolve");
        j2v_template::bake_resolved_project(&mut resolved, &j2v_audio::AudioCache::new(), None)
            .expect("bake");

        // Content animates across the lifespan.
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let early = render_at(&resolved, 0.1, &mut ctx);
        let late = render_at(&resolved, 1.9, &mut ctx);
        assert_ne!(early, late, "baked counter text must change over time");

        // Determinism: fresh contexts, same timestamp -> identical pixels.
        let mut ctx2 = RenderContext::new(160, 90).unwrap();
        let again = render_at(&resolved, 1.9, &mut ctx2);
        assert_eq!(late, again, "baked frames must be deterministic");

        // The pulse div visibly moved by t=1.4s (state.x ~ 27px right).
        let mut ctx3 = RenderContext::new(160, 90).unwrap();
        let moved = render_at(&resolved, 1.4, &mut ctx3);
        assert_ne!(early, moved, "stateful spring motion must paint");
    }

    #[test]
    fn test_overlay_node_renders_persistently_across_scenes() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "Overlay Render Test", "width": 160, "height": 90, "fps": 30, "background": "#000000"},
            "overlays": [
                {
                    "tag": "div",
                    "id": "corner_badge",
                    "style": {
                        "position": "absolute",
                        "top": "0px",
                        "left": "0px",
                        "width": "20px",
                        "height": "20px",
                        "backgroundColor": "#00ff00"
                    }
                }
            ],
            "scenes": [
                {
                    "id": "s1",
                    "duration": "2s",
                    "background": "#ff0000",
                    "nodes": []
                },
                {
                    "id": "s2",
                    "duration": "2s",
                    "background": "#0000ff",
                    "transition": { "preset": "fade", "duration": "0.5s" },
                    "nodes": []
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");

        let mut ctx = RenderContext::new(160, 90).unwrap();

        // 1. In Scene 1 steady state (t=1.0s):
        // Top-left pixel (0, 0) should be overlay green (#00ff00), while center should be scene 1 red (#ff0000).
        let pixels_s1 = render_at(&resolved, 1.0, &mut ctx);
        assert_eq!((pixels_s1[0], pixels_s1[1], pixels_s1[2]), (0, 255, 0));
        let center_idx = (45 * 160 + 80) * 4;
        assert_eq!((pixels_s1[center_idx], pixels_s1[center_idx + 1], pixels_s1[center_idx + 2]), (255, 0, 0));

        // 2. During scene transition overlap (around t=1.8s, where cut is active):
        // Top-left pixel (0, 0) MUST STILL be overlay green (#00ff00)!
        let pixels_cut = render_at(&resolved, 1.8, &mut ctx);
        assert_eq!((pixels_cut[0], pixels_cut[1], pixels_cut[2]), (0, 255, 0));

        // 3. In Scene 2 steady state (t=3.0s):
        // Top-left pixel (0, 0) MUST STILL be overlay green (#00ff00), while center is scene 2 blue (#0000ff)!
        let pixels_s2 = render_at(&resolved, 3.0, &mut ctx);
        assert_eq!((pixels_s2[0], pixels_s2[1], pixels_s2[2]), (0, 255, 0));
        assert_eq!((pixels_s2[center_idx], pixels_s2[center_idx + 1], pixels_s2[center_idx + 2]), (0, 0, 255));
    }

    #[test]
    fn test_project_background_applied_when_scene_background_omitted() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "bg test", "width": 160, "height": 90, "fps": 30, "background": "#0b0f19"},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "1s",
                    "nodes": []
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let pixels = render_at(&resolved, 0.5, &mut ctx);
        // #0b0f19 is R:11, G:15, B:25, A:255
        assert_eq!((pixels[0], pixels[1], pixels[2], pixels[3]), (11, 15, 25, 255));
    }

    #[test]
    fn test_scene_background_overrides_project_background() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "bg test", "width": 160, "height": 90, "fps": 30, "background": "#0b0f19"},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "1s",
                    "background": "#ff0000",
                    "nodes": []
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let pixels = render_at(&resolved, 0.5, &mut ctx);
        assert_eq!((pixels[0], pixels[1], pixels[2], pixels[3]), (255, 0, 0, 255));
    }

    #[test]
    fn test_transparent_meta_background_keeps_alpha_when_omitted_in_scene() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "alpha test", "width": 160, "height": 90, "fps": 30, "background": "transparent"},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "1s",
                    "nodes": []
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        let pixels = render_at(&resolved, 0.5, &mut ctx);
        assert_eq!((pixels[0], pixels[1], pixels[2], pixels[3]), (0, 0, 0, 0));
    }

    #[test]
    fn test_morph_container_renders_children_during_transition() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "morph container", "width": 160, "height": 90, "fps": 30, "background": "#000000"},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "2s",
                    "background": "#000000",
                    "nodes": [
                        {
                            "tag": "div",
                            "id": "card_a",
                            "morphId": "card",
                            "style": {
                                "position": "absolute", "left": "0px", "top": "0px",
                                "width": "80px", "height": "80px", "backgroundColor": "#111111"
                            },
                            "children": [
                                {
                                    "tag": "div",
                                    "id": "badge_a",
                                    "style": {"width": "40px", "height": "40px", "backgroundColor": "#00ff00"}
                                }
                            ]
                        }
                    ]
                },
                {
                    "id": "s2",
                    "duration": "2s",
                    "background": "#000000",
                    "transition": {"preset": "morph", "duration": "1s"},
                    "nodes": [
                        {
                            "tag": "div",
                            "id": "card_b",
                            "morphId": "card",
                            "style": {
                                "position": "absolute", "left": "40px", "top": "0px",
                                "width": "80px", "height": "80px", "backgroundColor": "#111111"
                            },
                            "children": [
                                {
                                    "tag": "div",
                                    "id": "badge_b",
                                    "style": {"width": "40px", "height": "40px", "backgroundColor": "#00ff00"}
                                }
                            ]
                        }
                    ]
                }
            ]
        }"##;
        let proj = j2v_types::parse_project_json(json).expect("parse");
        let resolved = j2v_timeline::resolve_project(&proj).expect("resolve");
        let mut ctx = RenderContext::new(160, 90).unwrap();
        // Midpoint of the 1s morph cut (t = 1.5s) -> card is around x = 20..100,
        // so its top-left child badge spans x = 20..60, y = 0..40.
        let pixels = render_at(&resolved, 1.5, &mut ctx);
        let mut green_hits = 0usize;
        for y in 2..38 {
            for x in 20..60 {
                let i = (y * 160 + x) * 4;
                if pixels[i + 1] > 180 && pixels[i] < 40 && pixels[i + 2] < 40 {
                    green_hits += 1;
                }
            }
        }
        assert!(
            green_hits > 100,
            "morphed container must render its children during transition, green_hits={green_hits}"
        );
    }
}

