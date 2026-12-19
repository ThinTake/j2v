use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::Mat4;
use j2v_animation::{
    apply_transform_origin, create_perspective_matrix, evaluate_preset_in, evaluate_preset_out,
    is_backface, parse_transform_mat4_sized, parse_transform_origin, Easing,
};
use j2v_audio::AudioCache;
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use kurbo::Rect as KurboRect;
use skia_safe::{Canvas, Color4f, Point, Rect};

use crate::assets::ImageCache;
use crate::callout_node::render_callout_node;
use crate::captions_node::render_captions_node;
use crate::chart_node::{render_chart_node, render_kpi_node};
use crate::code_node::render_code_node;
use crate::compare_node::render_compare_chrome;
use crate::counter_node::render_counter_node;
use crate::cursor_node::render_cursor_node;
use crate::diagram_node::render_diagram_node;
use crate::presenter_node::render_presenter_node;
use crate::filters;
use crate::fonts::FontRegistry;
use crate::image_node::render_image;
use crate::lottie_node::{render_lottie_node, LottieCache};
use crate::form_controls::{
    attr_string_value, button_opacity_factor, input_type, is_open, paint_disclosure_triangle,
    render_input_node, render_meter_node, render_select_node, render_textarea_node,
};
use crate::progress_node::render_progress_node;
use crate::qrcode_node::{render_qr_node, QrMatrixCache};
use crate::shapes::{
    collect_background_layers, parse_box_shadows, render_box_decoration, render_shape_node,
    BoxStyle,
};
use crate::svg::{
    is_svg_source, parse_svg_anim, render_usvg_tree_in_box_anim, SvgCache,
};
use crate::text::{parse_text_stroke, TextRenderParams};
use crate::ticker_node::render_ticker_node;
use crate::video::VideoCache;
use crate::waveform_node::render_waveform_node;

/// Converts a 4x4 Glam matrix to a Skia M44 4x4 matrix.
pub fn mat4_to_m44(m: &Mat4) -> skia_safe::M44 {
    let cols = m.to_cols_array();
    let mut m44 = skia_safe::M44::default();
    for col in 0..4 {
        for row in 0..4 {
            m44.set_rc(row, col, cols[col * 4 + row]);
        }
    }
    m44
}

/// Shared-element Magic Move skip-list.
///
/// When the renderer composites a `morph` cut, matched `morphId` nodes are
/// skipped in the base scene A / scene B passes (so they aren't double-drawn)
/// and composited once as an interpolated element on top. The AST is never
/// mutated: callers pass `Some(&set)` of matched ids, `None` disables skipping.
pub fn morph_id_of(node: &j2v_types::Node) -> Option<&str> {
    node.morph_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// True when `node` carries a `morphId` contained in `skip`.
pub fn is_morph_skipped(
    node: &j2v_types::Node,
    skip: Option<&std::collections::HashSet<String>>,
) -> bool {
    match (morph_id_of(node), skip) {
        (Some(id), Some(set)) => set.contains(id),
        _ => false,
    }
}

/// Canonical property name used to detect a `zIndex` animation, accepting
/// `zIndex`, `z-index`, `z_index`, and their `style.`-prefixed variants.
fn is_z_index_property(prop: &str) -> bool {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop);
    stripped.eq_ignore_ascii_case("zindex")
        || stripped.eq_ignore_ascii_case("z-index")
        || stripped.eq_ignore_ascii_case("z_index")
}

fn animates_z_index(node: &j2v_types::Node) -> bool {
    node.animations
        .iter()
        .any(|anim| anim.properties.keys().any(|prop| is_z_index_property(prop)))
}

fn is_order_property(prop: &str) -> bool {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop);
    stripped.eq_ignore_ascii_case("order")
}

fn animates_order(node: &j2v_types::Node) -> bool {
    node.animations
        .iter()
        .any(|anim| anim.properties.keys().any(|prop| is_order_property(prop)))
}

/// Returns the z-index a node should stack with at the current frame. When the
/// node animates `zIndex`, its property animations are evaluated at the active
/// state's local time; otherwise the static style is used.
fn effective_z_index(
    resolved: &ResolvedNode,
    active_state: Option<&ActiveNodeState<'_>>,
) -> Option<i32> {
    let base = resolved.node.style.as_ref().and_then(|s| s.z_index);
    match active_state {
        Some(state) if animates_z_index(&resolved.node) => {
            let mut style = resolved.node.style.clone().unwrap_or_default();
            let mut attrs = resolved.node.attrs.clone();
            j2v_animation::interpolate::evaluate_property_animations(
                &mut style,
                &mut attrs,
                &resolved.node.animations,
                state.local_time,
                30,
            );
            style.z_index.or(base)
        }
        _ => base,
    }
}

fn effective_order(
    resolved: &ResolvedNode,
    active_state: Option<&ActiveNodeState<'_>>,
) -> Option<i32> {
    let base = resolved.node.style.as_ref().and_then(|s| s.order);
    match active_state {
        Some(state) if animates_order(&resolved.node) => {
            let mut style = resolved.node.style.clone().unwrap_or_default();
            let mut attrs = resolved.node.attrs.clone();
            j2v_animation::interpolate::evaluate_property_animations(
                &mut style,
                &mut attrs,
                &resolved.node.animations,
                state.local_time,
                30,
            );
            style.order.or(base)
        }
        _ => base,
    }
}

pub fn get_sorted_children<'a>(children: &'a [ResolvedNode]) -> Vec<&'a ResolvedNode> {
    get_sorted_children_at(children, None)
}

/// Sorts siblings by their effective z-index and order for the frame. Nodes whose
/// `zIndex` or `order` is animated are evaluated at `active_state.local_time` so the
/// visual stacking order follows the animation. Sorting stays stable, so
/// equal sorting keys keep document order.
pub fn get_sorted_children_at<'a>(
    children: &'a [ResolvedNode],
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
) -> Vec<&'a ResolvedNode> {
    let z_indexes: Vec<Option<i32>> = children
        .iter()
        .map(|child| {
            let state = active_nodes
                .and_then(|map| map.get(&crate::layout_bridge::get_node_key(child)).copied());
            effective_z_index(child, state)
        })
        .collect();
    let orders: Vec<Option<i32>> = children
        .iter()
        .map(|child| {
            let state = active_nodes
                .and_then(|map| map.get(&crate::layout_bridge::get_node_key(child)).copied());
            effective_order(child, state)
        })
        .collect();
    let has_custom_sort = z_indexes.iter().any(|z| z.is_some()) || orders.iter().any(|o| o.is_some());
    let mut list: Vec<&'a ResolvedNode> = children.iter().collect();
    if has_custom_sort {
        let mut paired: Vec<(&'a ResolvedNode, (i32, i32))> = list
            .into_iter()
            .zip(z_indexes.into_iter().zip(orders))
            .map(|(child, (z, o))| (child, (z.unwrap_or(0), o.unwrap_or(0))))
            .collect();
        paired.sort_by_key(|(_, (z, o))| (*z, *o));
        list = paired.into_iter().map(|(child, _)| child).collect();
    }
    list
}

/// Authored-style predicates for the Phase 9A boxless/viewport cases. The
/// `display: contents` fast path in `paint_node_with_keyframes` re-checks
/// the fully evaluated style; these only decide whether a parent pass
/// should recurse into a child that has no entry in `node_bounds`.
pub(crate) fn is_display_contents_node(node: &ResolvedNode) -> bool {
    node.node.style.as_ref().and_then(|s| s.display)
        == Some(j2v_types::style::Display::Contents)
}

fn is_position_fixed_node(node: &ResolvedNode) -> bool {
    node.node.style.as_ref().and_then(|s| s.position)
        == Some(j2v_types::style::Position::Fixed)
}

fn abs_origin(
    layout: &crate::layout_bridge::ComputedSceneLayout,
    key: &str,
) -> (f64, f64) {
    layout
        .abs_node_bounds
        .get(key)
        .map(|r| (r.x0, r.y0))
        .unwrap_or((0.0, 0.0))
}

/// Bounds for a viewport-anchored (`position: fixed`) node about to be
/// painted from a canvas sitting at `anchor` (the current node's absolute
/// origin): stored bounds are root-relative, so re-express them relative
/// to the anchor instead of the tree parent being translated by.
fn fixed_child_bounds(
    layout: &crate::layout_bridge::ComputedSceneLayout,
    child_key: &str,
    anchor: (f64, f64),
) -> Option<KurboRect> {
    layout.abs_node_bounds.get(child_key).map(|abs| {
        KurboRect::from_origin_size(
            kurbo::Point::new(abs.x0 - anchor.0, abs.y0 - anchor.1),
            kurbo::Size::new(abs.width(), abs.height()),
        )
    })
}

thread_local! {
    /// Per-render-thread cache of parsed CSS animation specs, keyed by the
    /// animation-related style fields plus fps. The key is content-based, so
    /// cache entries remain valid across projects and never go stale.
    static CSS_SPEC_CACHE: RefCell<HashMap<u64, Arc<Vec<j2v_animation::ParsedAnimationSpec>>>> =
        RefCell::new(HashMap::new());
}

fn cached_css_specs(
    style: Option<&j2v_types::style::Style>,
    fps: f32,
) -> Option<Arc<Vec<j2v_animation::ParsedAnimationSpec>>> {
    let style = style?;
    if style.animation.is_none() && style.animation_name.is_none() {
        return None;
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    style.animation.hash(&mut hasher);
    style.animation_name.hash(&mut hasher);
    style.animation_duration.hash(&mut hasher);
    style.animation_timing_function.hash(&mut hasher);
    style.animation_delay.hash(&mut hasher);
    style.animation_iteration_count.hash(&mut hasher);
    style.animation_direction.hash(&mut hasher);
    style.animation_fill_mode.hash(&mut hasher);
    style.animation_play_state.hash(&mut hasher);
    style.animation_composition.hash(&mut hasher);
    fps.to_bits().hash(&mut hasher);
    let key = hasher.finish();

    CSS_SPEC_CACHE.with(|cache| {
        {
            let entries = cache.borrow();
            if let Some(specs) = entries.get(&key) {
                return Some(specs.clone());
            }
        }
        let specs = Arc::new(j2v_animation::parse_animation_specs(style, fps));
        let mut entries = cache.borrow_mut();
        // Bound memory in long-running processes with many generated styles.
        if entries.len() >= 4096 {
            entries.clear();
        }
        entries.insert(key, specs.clone());
        Some(specs)
    })
}

/// Opacity + transform for a node's `style`/animationIn/animationOut at the
/// current timestamp, relative to a `w × h` box. Shared by [`paint_node`] and
/// the table renderer (which paints cells itself so text can respect padding,
/// but still needs identical animation semantics).
pub fn eval_node_anim(
    node: &j2v_types::Node,
    style: Option<&j2v_types::style::Style>,
    active_state: &ActiveNodeState<'_>,
    w: f32,
    h: f32,
) -> (f32, Mat4) {
    eval_node_anim_full(node, style, active_state, w, h, None, 30.0, None)
}

pub fn eval_node_anim_with_keyframes(
    node: &j2v_types::Node,
    style: Option<&j2v_types::style::Style>,
    active_state: &ActiveNodeState<'_>,
    w: f32,
    h: f32,
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
) -> (f32, Mat4) {
    eval_node_anim_full(node, style, active_state, w, h, keyframes, fps, None)
}

/// Internal animation evaluator. `css_specs` lets the caller reuse animation
/// specs parsed earlier, avoiding a per-frame reparse.
fn eval_node_anim_full(
    node: &j2v_types::Node,
    style: Option<&j2v_types::style::Style>,
    active_state: &ActiveNodeState<'_>,
    w: f32,
    h: f32,
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    css_specs: Option<&[j2v_animation::ParsedAnimationSpec]>,
) -> (f32, Mat4) {
    let mut alpha = style.and_then(|s| s.opacity).unwrap_or(1.0);
    let mut transform = Mat4::IDENTITY;

    // CSS animations: fast-path evaluation for transform and opacity channels
    let mut css_transform_str = style.and_then(|s| s.transform.as_deref()).map(|s| s.to_string());
    let cached_specs = if css_specs.is_none() {
        cached_css_specs(style, fps)
    } else {
        None
    };
    let specs: &[j2v_animation::ParsedAnimationSpec] = css_specs
        .or_else(|| cached_specs.as_deref().map(Vec::as_slice))
        .unwrap_or(&[]);
    if let (Some(s), Some(kf_map)) = (style, keyframes) {
        if !specs.is_empty() {
            let (anim_opacity, anim_tf) =
                j2v_animation::evaluate_css_transform_opacity_with_base(
                    specs,
                    kf_map,
                    s,
                    active_state.local_time,
                );
            if let Some(op) = anim_opacity {
                alpha *= op;
            }
            if let Some(tf) = anim_tf {
                css_transform_str = match css_transform_str {
                    Some(mut base) => {
                        if !base.is_empty() {
                            base.push(' ');
                        }
                        base.push_str(&tf);
                        Some(base)
                    }
                    None => Some(tf),
                };
            }
        }
    }

    if let Some(ref anim_in) = node.animation_in {
        let enter_delay = anim_in
            .delay
            .as_deref()
            .map(|d| j2v_animation::interpolate::parse_time_secs(d, fps as f32))
            .unwrap_or(0.0) as f64;
        if active_state.local_time < enter_delay {
            alpha = 0.0;
        } else {
            let in_state = evaluate_preset_in(
                &anim_in.preset,
                active_state.enter_progress,
                anim_in.easing.as_deref(),
                anim_in.distance,
            );
            alpha *= in_state.opacity;
            transform = transform * in_state.transform;
        }
    }

    if let Some(ref anim_out) = node.animation_out {
        if active_state.exit_progress > 0.0 {
            let out_state = evaluate_preset_out(
                &anim_out.preset,
                active_state.exit_progress,
                anim_out.easing.as_deref(),
                anim_out.distance,
            );
            alpha *= out_state.opacity;
            transform = transform * out_state.transform;
        }
    }

    let css_transform = css_transform_str
        .as_deref()
        .map(|s| parse_transform_mat4_sized(s, w, h))
        .unwrap_or(Mat4::IDENTITY);

    // Transform origin resolves against the `transform-box` reference
    // rect (`content-box` insets by border+padding, etc.).
    let (ox, oy) = match style {
        Some(s) => {
            let reference = crate::motion_path::reference_rect(s, w, h, None);
            let (rel_x, rel_y) = s
                .transform_origin
                .as_deref()
                .map(|to| parse_transform_origin(to, reference.2, reference.3))
                .unwrap_or((reference.2 * 0.5, reference.3 * 0.5));
            (reference.0 + rel_x, reference.1 + rel_y)
        }
        None => (w * 0.5, h * 0.5),
    };

    // CSS Transforms 2 composition: `translate`, `rotate`, `scale`, then
    // the CSS Motion Path (`offset-*`) matrix, then `transform`. The
    // transform-origin pivot below wraps the whole product. Both
    // evaluators are identity (and allocation-free) when the authored
    // style carries none of the Phase-5 properties.
    let (individual, offset_m) = match style {
        Some(s) => (
            crate::motion_path::individual_transform_matrix(s, w, h),
            crate::motion_path::offset_matrix(s, w, h, (ox, oy)),
        ),
        None => (Mat4::IDENTITY, Mat4::IDENTITY),
    };
    let combined = individual * offset_m * css_transform * transform;
    let persp_dist = style.and_then(|s| s.perspective.as_ref()).and_then(|p| p.to_px());
    let (pox, poy) = style
        .and_then(|s| s.perspective_origin.as_deref())
        .map(|po| parse_transform_origin(po, w, h))
        .unwrap_or((w * 0.5, h * 0.5));
    let persp = persp_dist
        .map(|d| create_perspective_matrix(d, pox, poy))
        .unwrap_or(Mat4::IDENTITY);
    let final_transform = persp * apply_transform_origin(combined, ox, oy);

    if let Some(j2v_types::style::BackfaceVisibility::Hidden) =
        style.and_then(|s| s.backface_visibility)
    {
        if is_backface(&final_transform) {
            return (0.0, Mat4::IDENTITY);
        }
    }

    (alpha.clamp(0.0, 1.0), final_transform)
}

/// Extra pixels a node's painting can extend beyond its layout box: outset
/// shadows, outlines, and blur / drop-shadow filters.
fn node_overflow_margin(node: &ResolvedNode) -> f32 {
    let style = node.node.style.as_ref();
    let mut margin = 0.0f32;

    if let Some(shadows) = style.and_then(|s| s.box_shadow.as_deref()) {
        for shadow in crate::shapes::parse_box_shadows(shadows) {
            if shadow.inset {
                continue;
            }
            // Skia's blur sigma is half the CSS radius, and a Gaussian is
            // effectively zero beyond three sigma.
            let blur_extent = shadow.blur * 1.5 + shadow.spread.max(0.0);
            margin = margin
                .max(shadow.dx.abs() + blur_extent)
                .max(shadow.dy.abs() + blur_extent);
        }
    }
    if let Some(outline) = crate::borders::resolve_outline(style) {
        margin = margin.max(outline.width + outline.offset.abs());
    }
    if let Some(filter) = style.and_then(|s| s.filter.as_deref()) {
        margin = margin.max(crate::filters::filter_overflow_px(filter));
    }
    // CSS animations can grow shadows/filters (e.g. `.animate-glow`) or move
    // the node outside its layout box. Use a conservative margin so culling
    // and `saveLayer` bounds never clip an animated decoration.
    if has_css_animation_style(style) {
        margin = margin.max(64.0);
    }

    margin
}

fn has_css_animation_style(style: Option<&j2v_types::style::Style>) -> bool {
    style.is_some_and(|s| s.animation.is_some() || s.animation_name.is_some())
}

pub fn resolve_padding_px(style: Option<&j2v_types::style::Style>, width: f32, height: f32) -> [f32; 4] {
    let Some(s) = style else { return [0.0; 4]; };
    let p_all = s.padding.clone().unwrap_or_default();
    let resolve_side = |lp_opt: Option<j2v_types::values::LengthPercentage>, fallback: j2v_types::values::LengthPercentage, basis: f32| -> f32 {
        let lp = lp_opt.unwrap_or(fallback);
        match lp {
            j2v_types::values::LengthPercentage::Points(pts) => pts,
            j2v_types::values::LengthPercentage::Percent(pct) => pct * basis,
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(basis),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        }
    };
    let top = resolve_side(s.padding_top.clone(), p_all.top, height);
    let right = resolve_side(s.padding_right.clone(), p_all.right, width);
    let bottom = resolve_side(s.padding_bottom.clone(), p_all.bottom, height);
    let left = resolve_side(s.padding_left.clone(), p_all.left, width);
    [top, right, bottom, left]
}

/// Computes where a node's own `content` sits inside its border box.
///
/// The engine lays every node out as a flex container (Taffy's default), so a
/// node's own text behaves like a single anonymous flex item. Previously the
/// text was painted at `(0, 0)` of the border box, which ignored padding,
/// borders and `justifyContent` / `alignItems`.
fn own_text_placement(rect: skia_safe::Rect, style: Option<&j2v_types::style::Style>) -> crate::text::TextBoxPlacement {
    use j2v_types::style::{AlignItems, Display, FlexDirection, JustifyContent};

    let padding = resolve_padding_px(style, rect.width(), rect.height());
    let borders = crate::borders::resolve_borders(style);
    let border_inset = |side: crate::borders::BorderSide| {
        if side.is_visible() {
            side.width.max(0.0)
        } else {
            0.0
        }
    };

    let left = border_inset(borders.left) + padding[3];
    let top = border_inset(borders.top) + padding[0];
    let right = border_inset(borders.right) + padding[1];
    let bottom = border_inset(borders.bottom) + padding[2];
    let content = skia_safe::Rect::from_ltrb(
        rect.left() + left,
        rect.top() + top,
        (rect.right() - right).max(rect.left() + left),
        (rect.bottom() - bottom).max(rect.top() + top),
    );

    let display = style.and_then(|s| s.display);
    // Own content behaves like a block unless the author explicitly makes the
    // node a flex container. Treating an omitted `display` as flex would let
    // the anonymous item's flex-start alignment cancel `textAlign: center`.
    if !matches!(display, Some(Display::Flex)) {
        return crate::text::TextBoxPlacement::top_left(content);
    }

    let direction = style
        .and_then(|s| s.flex_direction)
        .unwrap_or(FlexDirection::Row);
    let justify = style
        .and_then(|s| s.justify_content)
        .unwrap_or(JustifyContent::FlexStart);
    let align = style
        .and_then(|s| s.align_items)
        .unwrap_or(AlignItems::Stretch);

    let main_start = justify_main_align(justify, matches!(direction, FlexDirection::RowReverse | FlexDirection::ColumnReverse));
    let cross = match align {
        AlignItems::FlexStart | AlignItems::Baseline => crate::text::BoxAlignX::Start,
        AlignItems::FlexEnd => crate::text::BoxAlignX::End,
        AlignItems::Center => crate::text::BoxAlignX::Center,
        AlignItems::Stretch => crate::text::BoxAlignX::Stretch,
    };
    let cross_y = match align {
        AlignItems::FlexStart | AlignItems::Baseline => crate::text::BoxAlignY::Start,
        AlignItems::FlexEnd => crate::text::BoxAlignY::End,
        AlignItems::Center => crate::text::BoxAlignY::Center,
        // A stretched anonymous text item fills the cross axis, but its line box
        // still starts at the top (row) / its text starts at the left (column).
        AlignItems::Stretch => crate::text::BoxAlignY::Start,
    };

    let (align_x, align_y) = match direction {
        FlexDirection::Row | FlexDirection::RowReverse => (main_start, cross_y),
        FlexDirection::Column | FlexDirection::ColumnReverse => (cross, main_start_y(justify, matches!(direction, FlexDirection::ColumnReverse))),
    };

    crate::text::TextBoxPlacement {
        rect: content,
        align_x,
        align_y,
    }
}

fn justify_main_align(
    justify: j2v_types::style::JustifyContent,
    reverse: bool,
) -> crate::text::BoxAlignX {
    use j2v_types::style::JustifyContent;
    match justify {
        JustifyContent::FlexStart => {
            if reverse { crate::text::BoxAlignX::End } else { crate::text::BoxAlignX::Start }
        }
        JustifyContent::FlexEnd => {
            if reverse { crate::text::BoxAlignX::Start } else { crate::text::BoxAlignX::End }
        }
        JustifyContent::Center | JustifyContent::SpaceAround | JustifyContent::SpaceEvenly => {
            crate::text::BoxAlignX::Center
        }
        JustifyContent::SpaceBetween => {
            if reverse { crate::text::BoxAlignX::End } else { crate::text::BoxAlignX::Start }
        }
    }
}

fn main_start_y(
    justify: j2v_types::style::JustifyContent,
    reverse: bool,
) -> crate::text::BoxAlignY {
    use crate::text::BoxAlignY;
    use j2v_types::style::JustifyContent;
    match justify {
        JustifyContent::FlexStart => {
            if reverse { BoxAlignY::End } else { BoxAlignY::Start }
        }
        JustifyContent::FlexEnd => {
            if reverse { BoxAlignY::Start } else { BoxAlignY::End }
        }
        JustifyContent::Center | JustifyContent::SpaceAround | JustifyContent::SpaceEvenly => {
            BoxAlignY::Center
        }
        JustifyContent::SpaceBetween => {
            if reverse { BoxAlignY::End } else { BoxAlignY::Start }
        }
    }
}

/// How far an entrance/exit animation can move a node away from its layout
/// box. Translating presets default to 40 px; spring presets overshoot.
fn node_animation_margin(node: &ResolvedNode) -> f32 {
    let mut margin = 0.0f32;
    if let Some(anim) = node.node.animation_in.as_ref() {
        margin = margin.max(anim.distance.unwrap_or(40.0).abs());
    }
    if let Some(anim) = node.node.animation_out.as_ref() {
        margin = margin.max(anim.distance.unwrap_or(40.0).abs());
    }
    if has_css_animation_style(node.node.style.as_ref()) {
        // `.animate-float` / `.animate-bounce` translate beyond the box.
        margin = margin.max(32.0);
    }
    margin
}

/// Extra space needed by spring presets, which scale past their target size.
fn node_scale_margin(node: &ResolvedNode, w: f32, h: f32) -> f32 {
    let overshoots = node
        .node
        .animation_in
        .as_ref()
        .map(|a| a.preset.as_str())
        .into_iter()
        .chain(node.node.animation_out.as_ref().map(|a| a.preset.as_str()))
        .any(|preset| {
            let preset = preset.to_lowercase();
            preset.contains("bounce") || preset.contains("pop")
        });
    let css_scale = has_css_animation_style(node.node.style.as_ref());
    if css_scale {
        // `.animate-ping` / `.animate-pulse` / `.animate-pop-in` scale up to 2x.
        w.max(h) * 0.5
    } else if overshoots {
        w.max(h) * 0.25
    } else {
        0.0
    }
}

/// Unions the layout boxes of every descendant (and the shadows/outlines they
/// paint) into `bounds`, in this node's local coordinate space.
fn accumulate_paint_bounds(
    node: &ResolvedNode,
    layout: &crate::layout_bridge::ComputedSceneLayout,
    offset: (f32, f32),
    bounds: &mut KurboRect,
) {
    for child in &node.children {
        let key = crate::layout_bridge::get_node_key(child);
        let Some(rect) = layout.node_bounds.get(&key) else {
            continue;
        };
        let rect = KurboRect::new(
            offset.0 as f64 + rect.x0,
            offset.1 as f64 + rect.y0,
            offset.0 as f64 + rect.x1,
            offset.1 as f64 + rect.y1,
        );
        let margin = node_overflow_margin(child)
            + node_animation_margin(child)
            + node_scale_margin(child, rect.width() as f32, rect.height() as f32);
        *bounds = bounds.union(rect.inflate(margin as f64, margin as f64));
        accumulate_paint_bounds(child, layout, (rect.x0 as f32, rect.y0 as f32), bounds);
    }
}

/// Bounds for a compositing layer.
///
/// Skia clips a `saveLayer` to its declared bounds, so passing the node's own
/// box clips its shadow and any overflowing descendants (the shadow vanishes
/// while a node fades in). Expand to everything the subtree can paint. Nodes
/// that clip their content (`overflow: hidden`) keep their children clipped
/// anyway, so only their own decoration needs the extra room.
fn layer_paint_bounds(
    resolved: &ResolvedNode,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    local_rect: Rect,
    style: Option<&j2v_types::style::Style>,
) -> Rect {
    let own_margin = node_overflow_margin(resolved) as f64;
    let mut bounds = KurboRect::new(
        local_rect.left as f64,
        local_rect.top as f64,
        local_rect.right as f64,
        local_rect.bottom as f64,
    )
    .inflate(own_margin, own_margin);

    let clips = matches!(
        style.and_then(|s| s.overflow_x.or(s.overflow_y).or(s.overflow)),
        Some(j2v_types::style::Overflow::Hidden) | Some(j2v_types::style::Overflow::Clip)
    );
    if !clips {
        if let Some(layout) = layout {
            accumulate_paint_bounds(resolved, layout, (0.0, 0.0), &mut bounds);
        }
    }
    Rect::from_ltrb(
        bounds.x0 as f32,
        bounds.y0 as f32,
        bounds.x1 as f32,
        bounds.y1 as f32,
    )
}

/// Apply an `animationIn`/`animationOut` easing curve (or the matching
/// preset default from `evaluate_preset_in`/`evaluate_preset_out`) to a raw
/// 0..1 lifecycle progress value. Wipe/circle reveals clip the canvas
/// directly, so without this the `easing` key would be silently ignored.
fn ease_anim_progress(easing: &Option<String>, default: Easing, p: f32) -> f32 {
    easing
        .as_deref()
        .map(Easing::parse)
        .unwrap_or(default)
        .evaluate(p.clamp(0.0, 1.0))
}

/// Clip for wipe/circle entrance presets at progress `e` (0 = hidden, 1 =
/// fully revealed). Coordinates are node-local; the canvas is already
/// translated to the node origin when this runs.
fn wipe_clip(canvas: &Canvas, preset: &str, e: f32, w: f32, h: f32) {
    let e = e.clamp(0.0, 1.0);
    match preset.to_ascii_lowercase().as_str() {
        "wipeinleft" | "wipeleft" | "wipein" | "wipe" => {
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w * e, h), skia_safe::ClipOp::Intersect, true);
        }
        "wipeinright" | "wiperight" => {
            canvas.clip_rect(
                Rect::from_xywh(w * (1.0 - e), 0.0, w * e, h),
                skia_safe::ClipOp::Intersect,
                true,
            );
        }
        "wipeinup" | "wipeup" => {
            canvas.clip_rect(
                Rect::from_xywh(0.0, h * (1.0 - e), w, h * e),
                skia_safe::ClipOp::Intersect,
                true,
            );
        }
        "wipeindown" | "wipedown" => {
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w, h * e), skia_safe::ClipOp::Intersect, true);
        }
        "circlein" | "circle" => {
            let cover = (w * w + h * h).sqrt() * 0.5;
            let mut builder = skia_safe::PathBuilder::new();
            builder.add_circle(Point::new(w * 0.5, h * 0.5), cover * e, None);
            canvas.clip_path(&builder.detach(), skia_safe::ClipOp::Intersect, true);
        }
        _ => {}
    }
}

/// Clip for wipe/circle exit presets at exit progress `e` (0 = fully shown,
/// 1 = gone).
fn wipe_clip_out(canvas: &Canvas, preset: &str, e: f32, w: f32, h: f32) {
    let r = (1.0 - e).clamp(0.0, 1.0);
    match preset.to_ascii_lowercase().as_str() {
        "wipeoutleft" | "wipeout" => {
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w * r, h), skia_safe::ClipOp::Intersect, true);
        }
        "wipeoutright" => {
            canvas.clip_rect(
                Rect::from_xywh(w * (1.0 - r), 0.0, w * r, h),
                skia_safe::ClipOp::Intersect,
                true,
            );
        }
        "wipeoutup" => {
            canvas.clip_rect(Rect::from_xywh(0.0, 0.0, w, h * r), skia_safe::ClipOp::Intersect, true);
        }
        "wipeoutdown" => {
            canvas.clip_rect(
                Rect::from_xywh(0.0, h * (1.0 - r), w, h * r),
                skia_safe::ClipOp::Intersect,
                true,
            );
        }
        "circleout" => {
            let cover = (w * w + h * h).sqrt() * 0.5;
            let mut builder = skia_safe::PathBuilder::new();
            builder.add_circle(Point::new(w * 0.5, h * 0.5), cover * r, None);
            canvas.clip_path(&builder.detach(), skia_safe::ClipOp::Intersect, true);
        }
        _ => {}
    }
}

fn has_styling_css_animation(
    specs: &[j2v_animation::ParsedAnimationSpec],
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
) -> bool {
    let Some(kfs) = keyframes else {
        return false;
    };
    for spec in specs {
        if let Some(rule) = kfs.get(&spec.name) {
            for stop in &rule.stops {
                if j2v_animation::style_has_animatable_paint_props(&stop.style) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn paint_node(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    active_state: &ActiveNodeState<'_>,
    bounds: KurboRect,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &AudioCache,
    math_cache: &crate::math_node::MathCache,
) {
    paint_node_with_keyframes_and_errors(
        canvas,
        resolved,
        active_state,
        bounds,
        layout,
        active_nodes,
        font_registry,
        image_cache,
        video_cache,
        lottie_cache,
        svg_cache,
        qr_cache,
        paragraph_cache,
        audio_cache,
        math_cache,
        None,
        30.0,
        None,
        None,
        0.0,
    )
}

/// Variant of [`paint_node`] that records runtime shader errors into `shader_errors`.
pub fn paint_node_with_shader_errors(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    active_state: &ActiveNodeState<'_>,
    bounds: KurboRect,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &AudioCache,
    math_cache: &crate::math_node::MathCache,
    shader_errors: Option<&crate::shader_node::ShaderErrorCollector>,
) {
    paint_node_with_keyframes_and_errors(
        canvas,
        resolved,
        active_state,
        bounds,
        layout,
        active_nodes,
        font_registry,
        image_cache,
        video_cache,
        lottie_cache,
        svg_cache,
        qr_cache,
        paragraph_cache,
        audio_cache,
        math_cache,
        None,
        30.0,
        None,
        shader_errors,
        0.0,
    )
}

/// Skip-aware entry point for Magic Move base passes. `skip_morph_ids`
/// contains matched `morphId`s that must not be double-drawn; `None`
/// disables skipping. The AST is never mutated.
pub fn paint_node_with_skip(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    active_state: &ActiveNodeState<'_>,
    bounds: KurboRect,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &AudioCache,
    math_cache: &crate::math_node::MathCache,
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    skip_morph_ids: Option<&std::collections::HashSet<String>>,
) {
    paint_node_with_keyframes_and_errors(
        canvas,
        resolved,
        active_state,
        bounds,
        layout,
        active_nodes,
        font_registry,
        image_cache,
        video_cache,
        lottie_cache,
        svg_cache,
        qr_cache,
        paragraph_cache,
        audio_cache,
        math_cache,
        keyframes,
        fps,
        skip_morph_ids,
        None,
        0.0,
    )
}

pub fn paint_node_with_keyframes(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    active_state: &ActiveNodeState<'_>,
    bounds: KurboRect,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &AudioCache,
    math_cache: &crate::math_node::MathCache,
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    skip_morph_ids: Option<&std::collections::HashSet<String>>,
) {
    paint_node_with_keyframes_and_errors(
        canvas,
        resolved,
        active_state,
        bounds,
        layout,
        active_nodes,
        font_registry,
        image_cache,
        video_cache,
        lottie_cache,
        svg_cache,
        qr_cache,
        paragraph_cache,
        audio_cache,
        math_cache,
        keyframes,
        fps,
        skip_morph_ids,
        None,
        0.0,
    )
}

pub fn paint_node_with_keyframes_and_errors(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    active_state: &ActiveNodeState<'_>,
    bounds: KurboRect,
    layout: Option<&crate::layout_bridge::ComputedSceneLayout>,
    active_nodes: Option<&std::collections::HashMap<String, &ActiveNodeState<'_>>>,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &AudioCache,
    math_cache: &crate::math_node::MathCache,
    keyframes: Option<&std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    skip_morph_ids: Option<&std::collections::HashSet<String>>,
    shader_errors: Option<&crate::shader_node::ShaderErrorCollector>,
    scene_start: f64,
) {
    // Magic Move base passes skip matched morphId nodes so they aren't
    // double-drawn beneath the interpolated element.
    if is_morph_skipped(&resolved.node, skip_morph_ids) {
        return;
    }
    let fps = fps.max(1.0);
    let fps_u32 = fps.round() as u32;
    let node = &resolved.node;

    // Resolve cached CSS animation specs once per node/frame and reuse them
    // for the styling decision, styling evaluator, and transform/opacity path.
    // Nodes without animation declarations allocate nothing here.
    let css_specs_cached = if keyframes.is_some() {
        cached_css_specs(node.style.as_ref(), fps)
    } else {
        None
    };
    let css_specs: &[j2v_animation::ParsedAnimationSpec] = css_specs_cached
        .as_deref()
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    // Zero-clone fast path: when a node has no property animations or styling CSS animations,
    // borrow style and attrs directly without heap allocating or cloning options/strings/hashmaps.
    let has_css_style = has_styling_css_animation(css_specs, keyframes);
    let mut animated_style_storage: Option<j2v_types::style::Style> = None;
    let mut animated_attrs_storage: Option<
        std::collections::HashMap<String, serde_json::Value>,
    > = None;
    let mut animated_content: Option<String> = None;
    if !node.animations.is_empty() || has_css_style {
        let mut animated_style = node.style.clone().unwrap_or_default();
        // Only property animations can change attrs/content; CSS animations
        // never do, so CSS-only nodes avoid cloning the attrs map each frame.
        if !node.animations.is_empty() {
            let mut animated_attrs = node.attrs.clone();
            animated_content = j2v_animation::interpolate::evaluate_property_animations(
                &mut animated_style,
                &mut animated_attrs,
                &node.animations,
                active_state.local_time,
                fps_u32,
            );
            animated_attrs_storage = Some(animated_attrs);
        }
        if has_css_style {
            if let Some(kf_map) = keyframes {
                j2v_animation::evaluate_css_animation(
                    css_specs,
                    kf_map,
                    &mut animated_style,
                    active_state.local_time,
                );
            }
        }
        animated_style_storage = Some(animated_style);
    }
    let style: Option<&j2v_types::style::Style> =
        animated_style_storage.as_ref().or(node.style.as_ref());
    let attrs: &std::collections::HashMap<String, serde_json::Value> =
        animated_attrs_storage.as_ref().unwrap_or(&node.attrs);

    // Pre-baked frame scripts (`={{ ... }}` / `onFrame`): O(1) lookup by
    // node progress — zero scripting in the paint path. Materializes owned
    // style/attrs only for dynamic nodes (the fast path above is untouched).
    let mut baked_style_storage: Option<j2v_types::style::Style> = None;
    let mut baked_attrs_storage: Option<std::collections::HashMap<String, serde_json::Value>> = None;
    let mut baked_content_storage: Option<String> = None;
    if let Some(baked) = node.baked_frames.as_ref() {
        if let Some(ov) = baked.for_progress(active_state.progress as f64) {
            if ov.content.is_some()
                || !ov.style_patches.is_empty()
                || !ov.attr_patches.is_empty()
            {
                let mut s = style.cloned().unwrap_or_default();
                let mut a = attrs.clone();
                let mut c = animated_content.clone().or_else(|| node.content.clone());
                j2v_types::apply_frame_override(&mut s, &mut a, &mut c, ov);
                baked_style_storage = Some(s);
                baked_attrs_storage = Some(a);
                baked_content_storage = c;
            }
        }
    }
    let style: Option<&j2v_types::style::Style> =
        baked_style_storage.as_ref().or(style);
    let attrs: &std::collections::HashMap<String, serde_json::Value> =
        baked_attrs_storage.as_ref().unwrap_or(attrs);
    let animated_content: Option<String> = baked_content_storage.or(animated_content);

    if let Some(s) = style {
        if s.display == Some(j2v_types::style::Display::None) {
            return;
        }
        if s.visibility == Some(j2v_types::style::Visibility::Hidden)
            || s.visibility == Some(j2v_types::style::Visibility::Collapse)
        {
            return;
        }
    }

    // HTML Phase 3: closed `<dialog>` behaves like `display: none`
    // (layout already drops it; this guards direct paint calls).
    if node.tag.eq_ignore_ascii_case("dialog") && !is_open(attrs) {
        return;
    }

    // HTML Phase 4: standalone `<option>`/`<optgroup>` are data carriers
    // for `<select>` and never paint; `<input type="hidden">` renders
    // nothing. (Layout already drops all three.)
    if node.tag.eq_ignore_ascii_case("option") || node.tag.eq_ignore_ascii_case("optgroup") {
        return;
    }
    if node.tag.eq_ignore_ascii_case("input") && input_type(attrs) == "hidden" {
        return;
    }

    // `display: contents` (9A): no box of our own — skip decoration/clip/
    // layer and paint children only. Spliced children carry bounds relative
    // to the nearest boxed ancestor, which is exactly the current canvas
    // origin, so nothing is translated here. `bounds` x0/y0 carry that
    // ancestor's absolute origin (set by the parent pass) purely so fixed
    // grandchildren can be re-anchored to the viewport.
    if matches!(
        style.and_then(|s| s.display),
        Some(j2v_types::style::Display::Contents)
    ) {
        if let (Some(layout_ref), Some(active_map_ref)) = (layout, active_nodes) {
            for child in get_sorted_children_at(&resolved.children, active_nodes) {
                let child_key = crate::layout_bridge::get_node_key(child);
                if let Some(child_active) = active_map_ref.get(&child_key) {
                    let child_bounds = if is_position_fixed_node(child) {
                        fixed_child_bounds(layout_ref, &child_key, (bounds.x0, bounds.y0))
                    } else if is_display_contents_node(child) {
                        Some(bounds)
                    } else {
                        layout_ref.node_bounds.get(&child_key).copied()
                    };
                    if let Some(child_bounds) = child_bounds {
                        paint_node_with_keyframes_and_errors(
                            canvas,
                            child,
                            child_active,
                            child_bounds,
                            Some(layout_ref),
                            Some(active_map_ref),
                            font_registry,
                            image_cache,
                            video_cache,
                            lottie_cache,
                            svg_cache,
                            qr_cache,
                            paragraph_cache,
                            audio_cache,
                            math_cache,
                            keyframes,
                            fps,
                            skip_morph_ids,
                            shader_errors,
                            scene_start,
                        );
                    }
                }
            }
        }
        return;
    }

    canvas.save();

    // 1. Position node at its layout origin
    canvas.translate((bounds.x0 as f32, bounds.y0 as f32));

    let w = bounds.width() as f32;
    let h = bounds.height() as f32;
    let local_rect = Rect::from_wh(w, h);

    // 2. Evaluate animations (shared with the table renderer so cells/rows
    // animate exactly like any other node).
    let (mut alpha, final_transform) = eval_node_anim_full(
        node,
        style,
        active_state,
        w,
        h,
        keyframes,
        fps,
        Some(css_specs),
    );

    // HTML Phase 3/4: disabled `<button>`/form controls dim to 0.5 opacity.
    if node.tag.eq_ignore_ascii_case("button")
        || node.tag.eq_ignore_ascii_case("input")
        || node.tag.eq_ignore_ascii_case("textarea")
        || node.tag.eq_ignore_ascii_case("select")
    {
        alpha *= button_opacity_factor(attrs);
    }

    // If completely transparent, skip rendering
    if alpha <= 0.001 {
        canvas.restore();
        return;
    }

    if final_transform != Mat4::IDENTITY {
        let m44 = mat4_to_m44(&final_transform);
        canvas.concat_44(&m44);
    }

    // Phase 6: Vector Clipping (clipPath)
    if let Some(clip_str) = style.and_then(|s| s.clip_path.as_deref()) {
        if let Some(path) = crate::clip_path::parse_clip_path(clip_str, local_rect) {
            canvas.clip_path(&path, skia_safe::ClipOp::Intersect, true);
        }
    }

    // Typewriter preset reveal clipping for non-text container/shape nodes.
    // Text nodes format their reveal character-by-character via typing_progress,
    // which completes line 1 before revealing line 2 on multi-line paragraphs.
    let is_text_content = matches!(
        node.tag.as_str(),
        "p" | "span" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "text" | "label"
            | "a" | "abbr" | "b" | "bdi" | "bdo" | "br" | "cite" | "code" | "data" | "dfn" | "i"
            | "kbd" | "mark" | "q" | "s" | "samp" | "small" | "sub" | "sup" | "time" | "u" | "var"
            | "wbr" | "del" | "ins" | "output"
    ) || ((animated_content.is_some() || node.content.is_some())
        && !matches!(
            node.tag.as_str(),
            "chart" | "rich-code" | "lottie" | "skottie" | "kpi" | "qrcode"
                | "video" | "img" | "image" | "svg" | "shape" | "camera" | "narrator"
                | "progress" | "counter" | "ticker" | "meter"
                | "callout" | "cursor" | "compare" | "presenter"
                | "waveform" | "captions" | "table"
                | "math" | "typst"
                | "3d"
                | "particles" | "terminal" | "icon" | "shader" | "diagram" | "flow"
                | "input" | "textarea" | "select" | "option" | "optgroup"
        ));

    if !is_text_content {
        if let Some(ref anim_in) = node.animation_in {
            if anim_in.preset.eq_ignore_ascii_case("typewriter") && active_state.enter_progress < 0.999 {
                let clip_w = w * active_state.enter_progress.max(0.0);
                canvas.clip_rect(Rect::from_xywh(0.0, 0.0, clip_w, h), skia_safe::ClipOp::Intersect, true);
            }
        }
        if let Some(ref anim_out) = node.animation_out {
            if anim_out.preset.eq_ignore_ascii_case("typewriter") && active_state.exit_progress > 0.001 {
                let clip_w = w * (1.0 - active_state.exit_progress).max(0.0);
                canvas.clip_rect(Rect::from_xywh(0.0, 0.0, clip_w, h), skia_safe::ClipOp::Intersect, true);
            }
        }
    }

    // Wipe preset reveal clipping (edge + circle reveals). The matching
    // `animationIn`/`animationOut` arms in `j2v-animation::presets` keep
    // opacity at 1 and the transform settled; all motion happens here, eased
    // by the animation's own `easing` curve (defaults mirror the presets).
    if let Some(ref anim_in) = node.animation_in {
        if active_state.enter_progress < 0.999 {
            wipe_clip(
                canvas,
                &anim_in.preset,
                ease_anim_progress(&anim_in.easing, Easing::EaseOut, active_state.enter_progress),
                w,
                h,
            );
        }
    }
    if let Some(ref anim_out) = node.animation_out {
        if active_state.exit_progress > 0.001 {
            wipe_clip_out(
                canvas,
                &anim_out.preset,
                ease_anim_progress(&anim_out.easing, Easing::EaseIn, active_state.exit_progress),
                w,
                h,
            );
        }
    }

    // 3. Apply opacity, element filter, mix-blend-mode, and mask compositing layer
    let mut filter_opt = style
        .and_then(|s| s.filter.as_deref())
        .and_then(filters::parse_filter_chain);

    // Blur preset dynamic filter
    if let Some(ref anim_in) = node.animation_in {
        if anim_in.preset.eq_ignore_ascii_case("blur") || anim_in.preset.eq_ignore_ascii_case("blurin") {
            let d = anim_in.distance.unwrap_or(20.0);
            let px = d * (1.0 - active_state.enter_progress).max(0.0);
            if px > 0.05 {
                let sigma = px * 0.5;
                filter_opt = skia_safe::image_filters::blur((sigma, sigma), None, filter_opt.take(), None);
            }
        }
    }
    if let Some(ref anim_out) = node.animation_out {
        if anim_out.preset.eq_ignore_ascii_case("blur") || anim_out.preset.eq_ignore_ascii_case("blurout") {
            let d = anim_out.distance.unwrap_or(20.0);
            let px = d * active_state.exit_progress.max(0.0);
            if px > 0.05 {
                let sigma = px * 0.5;
                filter_opt = skia_safe::image_filters::blur((sigma, sigma), None, filter_opt.take(), None);
            }
        }
    }
    let blend_mode = style
        .and_then(|s| s.mix_blend_mode)
        .map(filters::to_skia_blend_mode);

    let has_mask = style.and_then(|s| s.mask_image.as_deref().or(s.mask.as_deref())).is_some();
    let is_isolated = matches!(style.and_then(|s| s.isolation), Some(j2v_types::style::Isolation::Isolate));
    let has_layer = alpha < 0.999 || filter_opt.is_some() || blend_mode.is_some() || has_mask || is_isolated;
    if has_layer {
        let mut layer_paint = skia_safe::Paint::default();
        layer_paint.set_alpha_f(alpha);
        if let Some(ref f) = filter_opt {
            layer_paint.set_image_filter(f.clone());
        }
        if let Some(bm) = blend_mode {
            layer_paint.set_blend_mode(bm);
        }
        let layer_bounds = layer_paint_bounds(resolved, layout, local_rect, style);
        let mut rec = skia_safe::canvas::SaveLayerRec::default();
        rec = rec.bounds(&layer_bounds).paint(&layer_paint);
        canvas.save_layer(&rec);
    }

    // 4. Box styling (background, border, shadow, radius, backdrop-filter)
    let border_radius = style
        .and_then(|s| s.border_radius.clone())
        .map(|r| crate::borders::resolve_radius(r, w, h))
        .unwrap_or(0.0);

    // 4a. Backdrop Filter (Frosted Glassmorphism)
    if let Some(bf_str) = style.and_then(|s| s.backdrop_filter.as_deref()) {
        if let Some(bf) = filters::parse_filter_chain(bf_str) {
            canvas.save();
            if border_radius > 0.0 {
                let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
            }
            let mut rec = skia_safe::canvas::SaveLayerRec::default();
            rec = rec.bounds(&local_rect).backdrop(&bf);
            canvas.save_layer(&rec);
            canvas.restore();
            canvas.restore();
        }
    }

    // Multi-layer backgrounds + fallback color via shared collector.
    let (bg_layers, bg_color) = collect_background_layers(style, Some(image_cache));
    // Legacy single-layer views (first gradient/image layer) for clip-text
    // foreground shaders and existing BoxStyle consumers.
    let bg_gradient = bg_layers.iter().find_map(|l| l.gradient.clone());
    let bg_image = bg_layers.iter().find_map(|l| l.image.clone());

    let border_width = style.and_then(|s| s.border_width_px()).unwrap_or(0.0);
    let border_color = style
        .and_then(|s| s.border_color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a));

    let shadows = style
        .and_then(|s| s.box_shadow.as_deref())
        .map(parse_box_shadows)
        .unwrap_or_default();

    let is_bg_clip_text = style
        .and_then(|s| s.background_clip.as_deref())
        .is_some_and(|css| {
            css.split(',')
                .any(|layer| layer.split_whitespace().any(|t| t.eq_ignore_ascii_case("text")))
        });

    let bg_repeat = style.map(|s| {
        crate::background::resolve_background_repeat(
            s.background_repeat.as_deref(),
            s.background.as_deref(),
        )
    });

    let border_radii = crate::borders::resolve_corner_radii_for_size(style, w, h);
    let borders = crate::borders::resolve_borders(style);
    let outline = crate::borders::resolve_outline(style);

    // Phase 7: resolve `border-image` (skipped entirely when unset).
    let border_image = style.and_then(|s| s.border_image_source.as_deref()).and_then(|src| {
        if src.trim().eq_ignore_ascii_case("none") {
            return None;
        }
        let mut spec = crate::borders::BorderImageSpec {
            slice: style.and_then(|s| s.border_image_slice.clone()),
            width: style.and_then(|s| s.border_image_width.clone()),
            outset: style.and_then(|s| s.border_image_outset.clone()),
            repeat: style.and_then(|s| s.border_image_repeat.clone()),
            fill: style
                .and_then(|s| s.border_image_slice.as_deref())
                .is_some_and(|slice| {
                    slice.split_whitespace().any(|t| t.eq_ignore_ascii_case("fill"))
                }),
            ..Default::default()
        };
        if let Some(grad) = crate::gradient::parse_gradient(src) {
            spec.gradient = Some(grad);
            return Some(spec);
        }
        let url = crate::background::extract_image_url(Some(src), None)
            .filter(|u| !u.is_empty());
        if let Some(url) = url {
            spec.image = crate::background::create_procedural_texture(&url)
                .or_else(|| image_cache.get_or_load(&url).ok());
            if spec.image.is_some() {
                return Some(spec);
            }
        }
        None
    });

    let padding = resolve_padding_px(style, local_rect.width(), local_rect.height());

    // HTML Phase 3 `<fieldset>`/`<legend>`: clip the top border stroke behind
    // the first-child legend via `ClipOp::Difference` so the scene and
    // fieldset backgrounds remain intact.
    // shortcut: without layout bounds a fixed-width fallback rect is used.
    let top_border_cutout = if node.tag.eq_ignore_ascii_case("fieldset")
        && borders.top.is_visible()
        && resolved
            .children
            .first()
            .is_some_and(|c| c.tag.eq_ignore_ascii_case("legend"))
    {
        let legend_rect = layout
            .and_then(|l| {
                let first = &resolved.children[0];
                let key = crate::layout_bridge::get_node_key(first);
                l.node_bounds.get(&key).map(|b| {
                    Rect::from_xywh(b.x0 as f32, b.y0 as f32, b.width() as f32, b.height() as f32)
                })
            })
            .unwrap_or_else(|| {
                let left = (if borders.left.is_visible() { borders.left.width } else { 0.0 })
                    + padding[3];
                Rect::from_xywh(left, -6.0, 90.0, 18.0)
            });
        crate::borders::legend_top_border_cutout_rect(
            local_rect,
            legend_rect,
            borders.top.width,
            4.0,
        )
    } else {
        None
    };

    let box_style = BoxStyle {
        bg_color: if is_bg_clip_text { None } else { bg_color },
        bg_gradient: if is_bg_clip_text { None } else { bg_gradient.clone() },
        bg_layers: if is_bg_clip_text {
            bg_layers.into_iter().filter(|l| l.gradient.is_none()).collect()
        } else {
            bg_layers
        },
        border_radius,
        border_radii,
        border_width,
        border_color,
        borders,
        outline,
        shadows,
        bg_image,
        bg_size: style.and_then(|s| s.background_size.clone()),
        bg_position: style.and_then(|s| s.background_position.clone()),
        bg_origin: style.and_then(|s| s.background_origin.clone()),
        bg_position_x: style.and_then(|s| s.background_position_x.clone()),
        bg_position_y: style.and_then(|s| s.background_position_y.clone()),
        border_image,
        bg_repeat,
        bg_blend_mode: style
            .and_then(|s| s.background_blend_mode.as_deref())
            .and_then(crate::background::first_blend_mode),
        bg_clip: style
            .and_then(|s| s.background_clip.as_deref())
            .map(crate::background::first_background_clip),
        padding,
        image_rendering: style.and_then(|s| s.image_rendering),
        top_border_cutout,
    };

    // `<table>` paints its own box in the "table" arm: the grid height depends
    // on which rows are active at this timestamp, so the box has to hug them.
    let table_draws_own_box = node.tag.eq_ignore_ascii_case("table");
    if !table_draws_own_box
        && (box_style.bg_color.is_some()
            || box_style.bg_gradient.is_some()
            || !box_style.bg_layers.is_empty()
            || box_style.bg_image.is_some()
            || box_style.borders.has_border()
            || box_style.border_image.is_some()
            || box_style.outline.is_some()
            || border_width > 0.0
            || !box_style.shadows.is_empty())
    {
        render_box_decoration(canvas, local_rect, &box_style);
    }

    // HTML Phase 1 `<hr>` UA rule: with no explicit height/border/background
    // box painted above, draw the crisp 1px rule (style.color, else the
    // `#888888` @ 50% fallback inside the helper).
    if node.tag.eq_ignore_ascii_case("hr")
        && !style.is_some_and(|s| s.height.is_some())
        && !(box_style.bg_color.is_some()
            || box_style.bg_gradient.is_some()
            || !box_style.bg_layers.is_empty()
            || box_style.bg_image.is_some()
            || box_style.borders.has_border()
            || box_style.border_image.is_some()
            || border_width > 0.0)
    {
        let hr_color = style
            .and_then(|s| s.color)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a));
        crate::borders::paint_hr_ua_rule(canvas, local_rect, hr_color);
    }

    // Phase 8: multi-column rules paint inside the content box (border +
    // padding already accounted for by layout), centered in column gaps.
    if style.is_some_and(|s| s.column_count.is_some() || s.column_width.is_some()) {
        let bw = |side: crate::borders::BorderSide| {
            if side.is_visible() { side.width.max(0.0) } else { 0.0 }
        };
        let pad = box_style.padding;
        let content_rect = skia_safe::Rect::from_ltrb(
            local_rect.left() + bw(borders.left) + pad[3],
            local_rect.top() + bw(borders.top) + pad[0],
            (local_rect.right() - bw(borders.right) - pad[1])
                .max(local_rect.left() + bw(borders.left) + pad[3]),
            (local_rect.bottom() - bw(borders.bottom) - pad[2])
                .max(local_rect.top() + bw(borders.top) + pad[0]),
        );
        // HTML Phase 1: clip rule segments around direct
        // `column-span: all` children (their layout rects are relative to
        // this node's origin, matching `content_rect` space).
        let mut spanner_rects: Vec<skia_safe::Rect> = Vec::new();
        if let Some(layout_ref) = layout {
            for child in &resolved.children {
                let is_spanner = child
                    .node
                    .style
                    .as_ref()
                    .and_then(|s| s.column_span)
                    == Some(j2v_types::style::ColumnSpan::All);
                if is_spanner {
                    let key = crate::layout_bridge::get_node_key(child);
                    if let Some(b) = layout_ref.node_bounds.get(&key) {
                        spanner_rects.push(skia_safe::Rect::from_ltrb(
                            b.x0 as f32,
                            b.y0 as f32,
                            b.x1 as f32,
                            b.y1 as f32,
                        ));
                    }
                }
            }
        }
        crate::borders::paint_column_rules_excluding(
            canvas,
            content_rect,
            style,
            &spanner_rects,
        );
    }

    // 5. Overflow hidden clipping
    let eff_ox = style.and_then(|s| s.overflow_x.or(s.overflow));
    let eff_oy = style.and_then(|s| s.overflow_y.or(s.overflow));
    let clip_x = matches!(
        eff_ox,
        Some(j2v_types::style::Overflow::Hidden) | Some(j2v_types::style::Overflow::Clip)
    );
    let clip_y = matches!(
        eff_oy,
        Some(j2v_types::style::Overflow::Hidden) | Some(j2v_types::style::Overflow::Clip)
    );

    if clip_x && clip_y {
        let clip_rrect = if borders.has_border() {
            let widths = crate::borders::clamp_widths(local_rect, [
                borders.top.width,
                borders.right.width,
                borders.bottom.width,
                borders.left.width,
            ]);
            crate::borders::inset_rrect(local_rect, border_radii, widths)
        } else if border_width > 0.0 {
            let widths = crate::borders::clamp_widths(local_rect, [border_width; 4]);
            crate::borders::inset_rrect(local_rect, border_radii, widths)
        } else {
            None
        };

        let rrect = clip_rrect.unwrap_or_else(|| {
            let [tl, tr, br, bl] = border_radii;
            if tl == tr && tr == br && br == bl {
                skia_safe::RRect::new_rect_xy(local_rect, tl, tl)
            } else {
                skia_safe::RRect::new_rect_radii(
                    local_rect,
                    &[
                        skia_safe::Point::new(tl, tl),
                        skia_safe::Point::new(tr, tr),
                        skia_safe::Point::new(br, br),
                        skia_safe::Point::new(bl, bl),
                    ],
                )
            }
        });
        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
    } else if clip_x {
        let left = if borders.has_border() {
            local_rect.left + borders.left.width
        } else {
            local_rect.left + border_width
        };
        let right = if borders.has_border() {
            local_rect.right - borders.right.width
        } else {
            local_rect.right - border_width
        };
        let clip_rect = skia_safe::Rect::from_ltrb(left, -1e6, right, 1e6);
        canvas.clip_rect(clip_rect, skia_safe::ClipOp::Intersect, true);
    } else if clip_y {
        let top = if borders.has_border() {
            local_rect.top + borders.top.width
        } else {
            local_rect.top + border_width
        };
        let bottom = if borders.has_border() {
            local_rect.bottom - borders.bottom.width
        } else {
            local_rect.bottom - border_width
        };
        let clip_rect = skia_safe::Rect::from_ltrb(-1e6, top, 1e6, bottom);
        canvas.clip_rect(clip_rect, skia_safe::ClipOp::Intersect, true);
    }

    // 5b. Phase 9B Inline Formatting Context: paint the shared paragraph
    // for the inline run (box decoration above already drew). Inline-block
    // children paint via the generic children pass below at their
    // placeholder rects (mirrored into `node_bounds`); text-span children
    // have no bounds and are skipped there, so they only paint inside this
    // paragraph. Non-IFC nodes pay only the cheap structural check.
    let own_text_empty = animated_content.as_ref().map_or(true, |c| c.is_empty())
        && node.content.as_ref().map_or(true, |c| c.is_empty())
        && attrs
            .get("text")
            .and_then(|v| v.as_str())
            .map_or(true, |t| t.is_empty());
    if own_text_empty && crate::layout_bridge::is_inline_formatting_container(resolved, style) {
        let container_key = crate::layout_bridge::get_node_key(resolved);
        let placement = own_text_placement(local_rect, style);
        let text_width = placement.rect.width().max(1.0);
        let default_style = j2v_types::style::Style::default();
        let container_style = style.unwrap_or(&default_style);
        let items: std::borrow::Cow<'_, [crate::text::InlineRunItem]> = match layout
            .and_then(|l| l.inline_runs.get(&container_key))
        {
            Some(stored) => std::borrow::Cow::Borrowed(stored.as_slice()),
            None => std::borrow::Cow::Owned(crate::layout_bridge::build_inline_run_items(
                resolved,
                container_style,
                font_registry,
                text_width,
            )),
        };
        if !items.is_empty() {
            crate::text::render_cached_inline_paragraph(
                canvas,
                Point::new(placement.rect.left(), placement.rect.top()),
                &container_key,
                &items,
                font_registry,
                text_width,
                crate::layout_bridge::text_align_of(container_style),
                container_style.direction,
            );
        }
    }

    // 6. Content rendering based on tag
    let tag_lower = node.tag.to_lowercase();
    match tag_lower.as_str() {
        t if matches!(
            t,
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "label"
                | "a" | "abbr" | "b" | "bdi" | "bdo" | "br" | "cite" | "code" | "data" | "dfn"
                | "i" | "kbd" | "mark" | "q" | "s" | "samp" | "small" | "sub" | "sup" | "time"
                | "u" | "var" | "wbr" | "del" | "ins" | "output"
        ) || ((animated_content.is_some() || node.content.is_some())
                && !matches!(
                    t,
                    "chart" | "rich-code" | "lottie" | "skottie" | "kpi" | "qrcode"
                        | "video" | "img" | "image" | "svg" | "shape" | "camera" | "narrator"
                        | "progress" | "counter" | "ticker" | "meter"
                        | "callout" | "cursor" | "compare" | "presenter"
                        | "waveform" | "captions" | "table"
                        | "math" | "typst"
                        | "3d"
                        | "particles" | "terminal" | "shader" | "diagram" | "flow"
                        | "input" | "textarea" | "select" | "option" | "optgroup"
                )) =>
        {
            // `content` is canonical; `attrs.text` is accepted as a fallback for
            // authoring parity with the docs and server examples (h1/p/span/label/text).
            // HTML Phase 4: standalone `<output>` falls back to `attrs.value`.
            let output_value = if t == "output" {
                attr_string_value(attrs, "value")
            } else {
                None
            };
            let text_opt = animated_content
                .as_deref()
                .or(node.content.as_deref())
                .or(output_value.as_deref())
                .or_else(|| node.attrs.get("text").and_then(|v| v.as_str()));
            if let Some(text) = text_opt {
                // HTML Phase 2 standalone wrappers, mirroring the IFC run
                // lowering in `layout_bridge::push_inline_items`.
                let wrapped_text: Option<String> = if text.is_empty() {
                    None
                } else {
                    match t {
                        "q" => {
                            let (open, close) =
                                crate::layout_bridge::q_quotes_for_depth(0);
                            Some(format!("{open}{text}{close}"))
                        }
                        "bdo" => {
                            let open = if crate::layout_bridge::bdo_is_rtl(resolved, style) {
                                "\u{202E}"
                            } else {
                                "\u{202D}"
                            };
                            Some(format!("{open}{text}\u{202C}"))
                        }
                        "bdi" => Some(format!("\u{2068}{text}\u{2069}")),
                        _ => None,
                    }
                };
                let text = wrapped_text.as_deref().unwrap_or(text);
                let default_size = j2v_types::style::default_font_size_for_tag(t);

                let font_size = style
                    .and_then(|s| s.font_size.clone())
                    .map(|s| match s {
                        j2v_types::values::LengthPercentage::Points(p) => p,
                        _ => default_size,
                    })
                    .unwrap_or(default_size);

                let default_weight = j2v_types::style::default_font_weight_for_tag(t);

                let font_weight = style
                    .and_then(|s| s.font_weight)
                    .map(|w| w.to_u16())
                    .unwrap_or(default_weight);

                let font_family = style
                    .and_then(|s| s.font_family.as_deref())
                    .unwrap_or("Google Sans");

                let text_align = match style.and_then(|s| s.text_align) {
                    Some(j2v_types::style::TextAlign::Center) => {
                        skia_safe::textlayout::TextAlign::Center
                    }
                    Some(j2v_types::style::TextAlign::Right) => {
                        skia_safe::textlayout::TextAlign::Right
                    }
                    Some(j2v_types::style::TextAlign::Justify) => {
                        skia_safe::textlayout::TextAlign::Justify
                    }
                    _ => skia_safe::textlayout::TextAlign::Left,
                };

                let color = style
                    .and_then(|s| s.color)
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                    .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));

                let is_typing_preset = node
                    .animation_in
                    .as_ref()
                    .map(|a| a.preset.eq_ignore_ascii_case("typing") || a.preset.eq_ignore_ascii_case("typewriter"))
                    .unwrap_or(false);
                let typing_progress = if is_typing_preset {
                    Some(active_state.enter_progress)
                } else if node.animation_out.as_ref().map(|a| a.preset.eq_ignore_ascii_case("typing") || a.preset.eq_ignore_ascii_case("typewriter")).unwrap_or(false) && active_state.exit_progress > 0.001 {
                    Some(1.0 - active_state.exit_progress)
                } else if attrs.get("typing") == Some(&serde_json::Value::Bool(true)) {
                    Some(active_state.progress)
                } else {
                    None
                };

                let is_word_highlight = attrs
                    .get("wordHighlight")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                    || node
                        .animation_in
                        .as_ref()
                        .map(|a| a.preset.eq_ignore_ascii_case("wordHighlight") || a.preset.eq_ignore_ascii_case("karaoke"))
                        .unwrap_or(false);

                let word_highlight = if is_word_highlight {
                    let progress = if node
                        .animation_in
                        .as_ref()
                        .map(|a| a.preset.eq_ignore_ascii_case("wordHighlight") || a.preset.eq_ignore_ascii_case("karaoke"))
                        .unwrap_or(false)
                    {
                        active_state.enter_progress
                    } else if let Some(prog) = attrs.get("progress").and_then(|v| v.as_f64()).map(|f| f as f32) {
                        prog
                    } else {
                        active_state.progress
                    };

                    let hl_color = attrs
                        .get("highlightColor")
                        .and_then(|v| v.as_str())
                        .and_then(|s| j2v_types::values::Color::parse(s))
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                        .unwrap_or_else(|| Color4f::new(0.96, 0.62, 0.04, 1.0));

                    let dim_color = attrs
                        .get("dimColor")
                        .and_then(|v| v.as_str())
                        .and_then(|s| j2v_types::values::Color::parse(s))
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                        .unwrap_or_else(|| Color4f::new(color.r, color.g, color.b, color.a * 0.35));

                    let cumulative = attrs
                        .get("cumulative")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);

                    Some(crate::text::WordHighlightParams {
                        progress: progress.clamp(0.0, 1.0),
                        highlight_color: hl_color,
                        dim_color,
                        cumulative,
                    })
                } else {
                    None
                };

                let foreground_shader = if is_bg_clip_text {
                    if let Some(ref grad) = bg_gradient {
                        crate::gradient::create_gradient_shader(grad, local_rect)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let text_stroke_info = style.and_then(|s| {
                    // Merge the `textStroke` shorthand with its longhands so a
                    // `textStrokeColor` animation still wins when the width
                    // comes from the shorthand (and vice versa).
                    let shorthand = s
                        .text_stroke
                        .as_deref()
                        .and_then(parse_text_stroke)
                        .map(|(w, c)| (Some(w), Some(c)))
                        .unwrap_or((None, None));
                    let width = s.text_stroke_width_px().or(shorthand.0);
                    let color = s.text_stroke_color.or(shorthand.1);
                    match (width, color) {
                        (None, None) => None,
                        (width, color) => {
                            // A lone width or color is still a valid outline:
                            // fill the missing half with the CSS defaults.
                            let width = width.unwrap_or(1.0);
                            let color = color
                                .or(s.color)
                                .unwrap_or(j2v_types::values::Color::WHITE);
                            Some((width, Color4f::new(color.r, color.g, color.b, color.a)))
                        }
                    }
                });

                let params = TextRenderParams {
                    text,
                    font_family,
                    font_size,
                    font_weight,
                    font_style: style.and_then(|s| s.font_style),
                    color,
                    text_align,
                    line_height: style.and_then(|s| s.line_height_val()),
                    letter_spacing: style.and_then(|s| s.letter_spacing_px()),
                    word_spacing: style.and_then(|s| s.word_spacing_px()),
                    typing_progress,
                    direction: style.and_then(|s| s.direction),
                    text_decoration: style.and_then(|s| s.text_decoration),
                    text_decoration_style: style.and_then(|s| s.text_decoration_style),
                    text_decoration_color: style.and_then(|s| s.text_decoration_color).map(|c| Color4f::new(c.r, c.g, c.b, c.a)),
                    text_decoration_thickness: style.and_then(|s| s.text_decoration_thickness_px()),
                    foreground_shader,
                    stroke_paint: None,
                    text_shadow: style.and_then(|s| s.text_shadow.as_deref()),
                    font_variant_numeric: style.and_then(|s| s.font_variant_numeric),
                    font_stretch: style
                        .and_then(|s| s.font_stretch.as_ref())
                        .and_then(|f| f.percent_value()),
                    font_kerning: style.and_then(|s| s.font_kerning),
                    font_variant_caps: style.and_then(|s| s.font_variant_caps),
                    font_variant_ligatures: style.and_then(|s| s.font_variant_ligatures),
                    font_variation_settings: style
                        .and_then(|s| s.font_variation_settings.as_deref()),
                    text_indent_px: style.and_then(|s| s.text_indent.as_ref()).map(|ti| {
                        ti.length.to_points(local_rect.width().max(0.0))
                    }),
                    text_indent_hanging: style
                        .and_then(|s| s.text_indent.as_ref())
                        .is_some_and(|ti| ti.hanging),
                    text_indent_each_line: style
                        .and_then(|s| s.text_indent.as_ref())
                        .is_some_and(|ti| ti.each_line),
                    text_align_last: style.and_then(|s| s.text_align_last),
                    tab_size: style.and_then(|s| s.tab_size.as_ref()).map(|t| match t {
                        j2v_types::style::TabSize::Number(n) => (false, *n),
                        j2v_types::style::TabSize::Length(lp) => {
                            (true, lp.to_points(font_size))
                        }
                    }),
                    text_decoration_line: style.and_then(|s| s.text_decoration_line),
                    text_underline_offset: style
                        .and_then(|s| s.text_underline_offset_px(font_size)),
                    text_underline_position: style.and_then(|s| s.text_underline_position),
                    text_decoration_skip_ink: style.and_then(|s| s.text_decoration_skip_ink),
                    webkit_text_fill_color: style
                        .and_then(|s| s.webkit_text_fill_color)
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a)),
                    font_feature_settings: style.and_then(|s| s.font_feature_settings.as_deref()),
                    text_transform: style.and_then(|s| s.text_transform),
                    white_space: style.and_then(|s| s.white_space),
                    text_wrap: style.and_then(|s| s.text_wrap),
                    text_overflow: style.and_then(|s| s.text_overflow),
                    line_clamp: style.and_then(|s| s.line_clamp.or(s.max_lines)),
                    baseline_shift: style.and_then(|s| s.baseline_shift_px()),
                    word_break: style.and_then(|s| s.word_break),
                    overflow_wrap: style.and_then(|s| s.overflow_wrap),
                    word_highlight,
                    // Animated annotations: node-level `triggerBy` positions
                    // the text node on the timeline; the node-local clock
                    // drives each `<mark annotate>` reveal window (`at` /
                    // `duration` offsets within the node, svelte `at`/`span`
                    // semantics). Node-level `annotate="…"` attrs apply to
                    // marks without their own `annotate` attrs.
                    annotation_clock: Some(active_state.local_time as f32),
                    annotation_default: crate::annotate::parse_node_annotation(attrs),
                };

                let node_key = crate::layout_bridge::get_node_key(resolved);
                let placement = own_text_placement(local_rect, style);
                let text_width = placement.rect.width().max(1.0);

                // Dual-pass text rendering: if stroke is configured, draw outline pass first
                if let Some((stroke_w, stroke_col)) = text_stroke_info {
                    let mut stroke_paint = skia_safe::Paint::default();
                    stroke_paint.set_style(skia_safe::PaintStyle::Stroke);
                    stroke_paint.set_stroke_width(stroke_w * 2.0);
                    stroke_paint.set_stroke_join(skia_safe::PaintJoin::Round);
                    stroke_paint.set_stroke_cap(skia_safe::PaintCap::Round);
                    stroke_paint.set_color(stroke_col.to_color());
                    stroke_paint.set_anti_alias(true);

                    let mut stroke_params = params.clone();
                    stroke_params.foreground_shader = None;
                    stroke_params.stroke_paint = Some(stroke_paint);
                    let stroke_key = format!("{}_stroke", node_key);
                    crate::text::render_cached_paragraph_in_box(
                        canvas,
                        &stroke_key,
                        &stroke_params,
                        font_registry,
                        text_width,
                        placement,
                        paragraph_cache,
                    );
                }

                crate::text::render_cached_paragraph_in_box(
                    canvas,
                    &node_key,
                    &params,
                    font_registry,
                    text_width,
                    placement,
                    paragraph_cache,
                );
            }
        }
        "img" | "image" => {
            // Baked frame scripts may rewrite `src` (via attrs) or inline
            // markup (via content) per frame — both must be honored here.
            let animated_src = animated_content.clone();
            let src_owned: Option<String> = attrs
                .get("src")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or(animated_src)
                .or_else(|| node.content.clone());
            let src = src_owned.as_deref();

            if let Some(src) = src.map(str::trim).filter(|s| !s.is_empty()) {
                if is_svg_source(src) {
                    let smil_time = crate::svg::resolve_smil_time(attrs, active_state.local_time);
                    if let Ok((tree, smil_overrides)) = svg_cache
                        .get_or_load_compiled(src)
                        .and_then(|c| c.resolve_render(smil_time, false))
                    {
                        canvas.save();
                        if border_radius > 0.0 {
                            let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                            canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
                        }
                        let fit = style
                            .and_then(|s| s.object_fit)
                            .unwrap_or(j2v_types::style::ObjectFit::Contain);
                        let pos = style.and_then(|s| s.object_position.as_deref());
                        let anim = parse_svg_anim(attrs);
                        render_usvg_tree_in_box_anim(
                            canvas,
                            &tree,
                            local_rect,
                            fit,
                            pos,
                            anim.as_ref(),
                            smil_overrides.as_ref(),
                        );
                        canvas.restore();
                    }
                } else if let Ok(img) = image_cache.get_or_load(src) {
                    canvas.save();
                    if border_radius > 0.0 {
                        let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
                    }
                    let fit = style
                        .and_then(|s| s.object_fit)
                        .unwrap_or(j2v_types::style::ObjectFit::Contain);
                    let pos = style.and_then(|s| s.object_position.as_deref());
                    let rendering = style.and_then(|s| s.image_rendering);
                    render_image(canvas, &img, local_rect, fit, pos, rendering);
                    canvas.restore();
                }
            }
        }
        "svg" => {
            // Baked `content` overrides (onFrame `#{content: ...}` / `={{ }}`)
            // must win over the static node content; otherwise per-frame SVG
            // rewrites silently render the first frame forever. Also check attrs.content.
            let effective_content = animated_content
                .as_deref()
                .or(node.content.as_deref())
                .or_else(|| attrs.get("content").and_then(|v| v.as_str()));
            let src = attrs
                .get("src")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let css_color_str = style.and_then(|s| s.color).map(|c| c.to_string());
            let compiled_res = if let Some(src) = src {
                if let Some(ref color) = css_color_str {
                    if src.contains("currentColor") {
                        let injected = crate::svg::inject_current_color(src, color);
                        svg_cache.get_or_load_compiled(&injected)
                    } else {
                        svg_cache.get_or_load_compiled(src)
                    }
                } else {
                    svg_cache.get_or_load_compiled(src)
                }
            } else if let Some(content) = effective_content {
                let final_content = if let Some(ref color) = css_color_str {
                    crate::svg::inject_current_color(content, color)
                } else {
                    content.to_string()
                };
                let key = node.id.as_deref().unwrap_or(content);
                svg_cache.get_or_parse_str_compiled(key, &final_content)
            } else {
                Err("No SVG content or src provided".to_string())
            };

            let smil_time = crate::svg::resolve_smil_time(attrs, active_state.local_time);
            if let Ok((tree, smil_overrides)) =
                compiled_res.and_then(|c| c.resolve_render(smil_time, false))
            {
                canvas.save();
                if border_radius > 0.0 {
                    let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                    canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
                }
                let fit = style
                    .and_then(|s| s.object_fit)
                    .unwrap_or(j2v_types::style::ObjectFit::Contain);
                let pos = style.and_then(|s| s.object_position.as_deref());
                let anim = parse_svg_anim(attrs);
                render_usvg_tree_in_box_anim(
                    canvas,
                    &tree,
                    local_rect,
                    fit,
                    pos,
                    anim.as_ref(),
                    smil_overrides.as_ref(),
                );
                canvas.restore();
            }
        }
        "icon" => {
            // Baked `attrs` (onFrame `#{attrs: …}` / `={{ }}`) already won
            // above; resolve set/name/variant/color from the effective maps.
            canvas.save();
            if border_radius > 0.0 {
                let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
            }
            if let Err(err) = crate::icon_node::render_icon(canvas, attrs, style, local_rect, svg_cache) {
                crate::icon_node::note_render_issue(node.id.as_deref(), &err);
            }
            canvas.restore();
        }
        "shape" => {
            let kind = attrs
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("rect");

            let css_color = style.and_then(|s| s.color).map(|c| Color4f::new(c.r, c.g, c.b, c.a));

            let fill = attrs.get("fill").and_then(|v| v.as_str()).and_then(|f| {
                if f.eq_ignore_ascii_case("currentColor") {
                    css_color
                } else {
                    j2v_types::values::Color::parse(f)
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                }
            });

            let stroke = attrs.get("stroke").and_then(|v| v.as_str()).and_then(|s| {
                if s.eq_ignore_ascii_case("currentColor") {
                    css_color
                } else {
                    j2v_types::values::Color::parse(s)
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                }
            });

            let stroke_width = attrs
                .get("strokeWidth")
                .and_then(|v| v.as_f64())
                .map(|w| w as f32)
                .unwrap_or(0.0);

            let path_d = attrs.get("d").and_then(|v| v.as_str());

            render_shape_node(canvas, local_rect, kind, fill, stroke, stroke_width, path_d);
        }
        "video" => {
            let src = attrs
                .get("src")
                .and_then(|v| v.as_str())
                .or(node.content.as_deref());

            let mut rendered_video_frame = false;

            if let Some(src) = src {
                let speed = attrs
                    .get("speed")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0);

                let trim_start = attrs
                    .get("trimStart")
                    .and_then(|v| {
                        if let Some(s) = v.as_str() {
                            j2v_timeline::parse_time_value(s)
                                .ok()
                                .map(|tv| match tv {
                                    j2v_timeline::TimeValue::Absolute { value, unit } => unit.to_seconds(value, 30),
                                    _ => 0.0,
                                })
                        } else {
                            v.as_f64()
                        }
                    })
                    .unwrap_or(0.0);

                let loop_video = attrs
                    .get("loop")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                let duration = video_cache
                    .get_metadata(src)
                    .map(|m| m.duration)
                    .unwrap_or(0.0);

                let elapsed = active_state.local_time * speed;
                let raw_media_time = trim_start + elapsed;

                let media_time = if loop_video && duration > 0.0 {
                    trim_start + (elapsed % duration)
                } else if duration > 0.0 {
                    raw_media_time.min(duration)
                } else {
                    raw_media_time
                };

                if let Ok(frame_img) = video_cache.get_frame(src, media_time) {
                    canvas.save();
                    if border_radius > 0.0 {
                        let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
                    }
                    let fit = style
                        .and_then(|s| s.object_fit)
                        .unwrap_or(j2v_types::style::ObjectFit::Cover);
                    let pos = style.and_then(|s| s.object_position.as_deref());
                    let rendering = style.and_then(|s| s.image_rendering);

                    render_image(canvas, &frame_img, local_rect, fit, pos, rendering);
                    canvas.restore();
                    rendered_video_frame = true;
                }
            }

            if !rendered_video_frame {
                // Fallback placeholder card if video fails to load or has no src
                let mut bg_paint = skia_safe::Paint::default();
                bg_paint.set_style(skia_safe::PaintStyle::Fill);
                bg_paint.set_color4f(Color4f::new(0.05, 0.08, 0.14, 1.0), None);
                let rrect = skia_safe::RRect::new_rect_xy(local_rect, 16.0, 16.0);
                canvas.draw_rrect(rrect, &bg_paint);

                let pcx = local_rect.left() + local_rect.width() / 2.0;
                let pcy = local_rect.top() + local_rect.height() / 2.0;
                let mut play_circle_paint = skia_safe::Paint::default();
                play_circle_paint.set_style(skia_safe::PaintStyle::Fill);
                play_circle_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.9), None);
                play_circle_paint.set_anti_alias(true);
                canvas.draw_circle(Point::new(pcx, pcy), 36.0, &play_circle_paint);

                let mut play_builder = skia_safe::PathBuilder::new();
                play_builder.move_to(Point::new(pcx - 10.0, pcy - 14.0));
                play_builder.line_to(Point::new(pcx - 10.0, pcy + 14.0));
                play_builder.line_to(Point::new(pcx + 16.0, pcy));
                play_builder.close();
                let play_path = play_builder.detach();
                let mut tri_paint = skia_safe::Paint::default();
                tri_paint.set_style(skia_safe::PaintStyle::Fill);
                tri_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
                tri_paint.set_anti_alias(true);
                canvas.draw_path(&play_path, &tri_paint);

                let track_h = 6.0;
                let track_y = local_rect.bottom() - 14.0;
                let track_w = local_rect.width() - 40.0;
                let track_rect = Rect::from_xywh(local_rect.left() + 20.0, track_y, track_w, track_h);
                let mut track_paint = skia_safe::Paint::default();
                track_paint.set_color4f(Color4f::new(0.3, 0.35, 0.45, 0.6), None);
                canvas.draw_round_rect(track_rect, 3.0, 3.0, &track_paint);

                let played_w = track_w * active_state.progress;
                let played_rect = Rect::from_xywh(local_rect.left() + 20.0, track_y, played_w, track_h);
                let mut played_paint = skia_safe::Paint::default();
                played_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 1.0), None);
                canvas.draw_round_rect(played_rect, 3.0, 3.0, &played_paint);
            }
        }

        "rich-code" => {
            let code_content = animated_content
                .as_deref()
                .or(node.content.as_deref())
                .or_else(|| attrs.get("code").and_then(|v| v.as_str()))
                .unwrap_or("");
            let is_typing_preset = node
                .animation_in
                .as_ref()
                .map(|a| a.preset.eq_ignore_ascii_case("typing"))
                .unwrap_or(false);
            let mut attrs_with_typing;
            let effective_attrs = if is_typing_preset && !attrs.contains_key("typing") {
                attrs_with_typing = attrs.clone();
                attrs_with_typing.insert("typing".to_string(), serde_json::Value::Bool(true));
                if let Some(ref anim_in) = node.animation_in {
                    attrs_with_typing.insert("typingDuration".to_string(), serde_json::json!(&anim_in.duration));
                    if let Some(speed) = anim_in.speed {
                        attrs_with_typing.insert("typingSpeed".to_string(), serde_json::json!(speed));
                    }
                    if let Some(caret) = anim_in.caret {
                        attrs_with_typing.insert("caret".to_string(), serde_json::json!(caret));
                    }
                }
                &attrs_with_typing
            } else {
                attrs
            };
            render_code_node(
                canvas,
                local_rect,
                code_content,
                effective_attrs,
                style,
                font_registry,
                Some(active_state),
                paragraph_cache,
            );
        }

        "chart" => {
            render_chart_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
            );
        }

        "kpi" => {
            render_kpi_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
            );
        }

        "lottie" | "skottie" => {
            render_lottie_node(
                canvas,
                local_rect,
                attrs,
                animated_content.as_deref().or(node.content.as_deref()),
                style,
                active_state,
                lottie_cache,
            );
        }

        "qrcode" => {
            render_qr_node(
                canvas,
                local_rect,
                attrs,
                animated_content.as_deref().or(node.content.as_deref()),
                image_cache,
                qr_cache,
            );
        }

        "math" | "typst" => {
            crate::math_node::render_math_node(
                canvas,
                resolved,
                animated_content.as_deref().or(node.content.as_deref()),
                attrs,
                style,
                local_rect,
                border_radius,
                math_cache,
            );
        }

        "3d" => {
            crate::three_d_node::render_three_d_node(
                canvas,
                resolved,
                local_rect,
                active_state.local_time,
                border_radius,
                image_cache.base_dir(),
            );
        }

        "particles" => {
            crate::particles_node::render_particles_node(
                canvas,
                local_rect,
                attrs,
                active_state.local_time as f32,
            );
        }

        "terminal" => {
            crate::terminal_node::render_terminal_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state.local_time as f32,
                border_radius,
                image_cache.base_dir(),
            );
        }

        "shader" => {
            let global_time = scene_start + resolved.resolved_start + active_state.local_time;
            crate::shader_node::render_shader_node(
                canvas,
                resolved,
                local_rect,
                active_state,
                attrs,
                style,
                border_radius,
                None,
                image_cache,
                shader_errors,
                fps,
                global_time,
            );
        }

        "meter" => {
            render_meter_node(canvas, local_rect, attrs, style);
        }

        "input" => {
            let node_key = crate::layout_bridge::get_node_key(resolved);
            render_input_node(
                canvas,
                local_rect,
                attrs,
                style,
                font_registry,
                paragraph_cache,
                &format!("{node_key}_input"),
            );
        }

        "textarea" => {
            let node_key = crate::layout_bridge::get_node_key(resolved);
            render_textarea_node(
                canvas,
                local_rect,
                attrs,
                animated_content.as_deref().or(node.content.as_deref()),
                style,
                font_registry,
                paragraph_cache,
                &format!("{node_key}_textarea"),
            );
        }

        "select" => {
            let node_key = crate::layout_bridge::get_node_key(resolved);
            render_select_node(
                canvas,
                local_rect,
                attrs,
                style,
                &resolved.children,
                font_registry,
                paragraph_cache,
                &format!("{node_key}_select"),
            );
        }

        // HTML Phase 4: standalone `<option>`/`<optgroup>` never paint
        // (also guarded at paint_node entry); `<select>` consumes them.
        "option" | "optgroup" => {}

        "details" => {
            // HTML Phase 3 disclosure: ▸ closed / ▾ open on the summary.
            let open = is_open(attrs);
            let triangle_color = style
                .and_then(|s| s.color)
                .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
            let summary_child = resolved
                .children
                .iter()
                .find(|c| c.tag.eq_ignore_ascii_case("summary"));
            if let Some(summary) = summary_child {
                let (cx, cy) = layout
                    .and_then(|l| {
                        let key = crate::layout_bridge::get_node_key(summary);
                        l.node_bounds.get(&key).map(|b| {
                            (
                                b.x0 as f32 + 9.0,
                                ((b.y0 + b.y1) * 0.5) as f32,
                            )
                        })
                    })
                    .unwrap_or_else(|| {
                        (
                            box_style.padding[3] + 9.0,
                            box_style.padding[0] + 9.0,
                        )
                    });
                paint_disclosure_triangle(canvas, cx, cy, 11.0, open, triangle_color);
            } else if !open || resolved.children.is_empty() {
                // Synthesized default label (layout measures the same text).
                let text = if open { "\u{25BE} Details" } else { "\u{25B8} Details" };
                let font_size = style
                    .and_then(|s| s.font_size.clone())
                    .map(|lp| match lp {
                        j2v_types::values::LengthPercentage::Points(p) => p,
                        _ => 16.0,
                    })
                    .unwrap_or(16.0);
                let params = TextRenderParams {
                    text,
                    font_family: style
                        .and_then(|s| s.font_family.as_deref())
                        .unwrap_or("Google Sans"),
                    font_size,
                    font_weight: style
                        .and_then(|s| s.font_weight)
                        .map(|w| w.to_u16())
                        .unwrap_or(400),
                    font_style: style.and_then(|s| s.font_style),
                    color: triangle_color,
                    ..Default::default()
                };
                let node_key = crate::layout_bridge::get_node_key(resolved);
                let placement = own_text_placement(local_rect, style);
                crate::text::render_cached_paragraph_in_box(
                    canvas,
                    &format!("{node_key}_details_label"),
                    &params,
                    font_registry,
                    placement.rect.width().max(1.0),
                    placement,
                    paragraph_cache,
                );
            }
        }

        "progress" => {
            render_progress_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
            );
        }

        "counter" => {
            render_counter_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
            );
        }

        "ticker" => {
            render_ticker_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
            );
        }

        "callout" => {
            // Scene-px mapping: like the TS node (which subtracts its own
            // offsetLeft/offsetTop), convert attrs x/y via the node's
            // scene-absolute origin. Falls back to local coords when the
            // layout has no abs bounds for this node.
            let scene_origin = layout.and_then(|l| {
                let key = crate::layout_bridge::get_node_key(resolved);
                l.abs_node_bounds
                    .get(&key)
                    .map(|b| (b.x0 as f32, b.y0 as f32))
            });
            let node_bounds = layout.map(|l| &l.abs_node_bounds);
            render_callout_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                scene_origin,
                node_bounds,
                font_registry,
                paragraph_cache,
            );
        }

        "cursor" => {
            let scene_origin = layout.and_then(|l| {
                let key = crate::layout_bridge::get_node_key(resolved);
                l.abs_node_bounds
                    .get(&key)
                    .map(|b| (b.x0 as f32, b.y0 as f32))
            });
            let node_bounds = layout.map(|l| &l.abs_node_bounds);
            render_cursor_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                scene_origin,
                node_bounds,
                font_registry,
                svg_cache,
                paragraph_cache,
            );
        }

        "presenter" => {
            // Scene overlay: never clipped to a 0x0 box — like cursor/callout
            // the node draws in scene space rebased by its own origin.
            let scene_origin = layout.and_then(|l| {
                let key = crate::layout_bridge::get_node_key(resolved);
                l.abs_node_bounds
                    .get(&key)
                    .map(|b| (b.x0 as f32, b.y0 as f32))
            });
            let node_bounds = layout.map(|l| &l.abs_node_bounds);
            let canvas_size: (f32, f32) = layout
                .map(|l| (l.root_bounds.width() as f32, l.root_bounds.height() as f32))
                .filter(|(cw, ch)| *cw > 0.0 && *ch > 0.0)
                .unwrap_or((1920.0, 1080.0));
            // Collect active scene nodes for `#id:subtarget` resolution plus
            // per-node local times for scrolled code targets.
            let (scene_refs_vec, times_map_opt): (
                Vec<&ResolvedNode>,
                Option<HashMap<String, f64>>,
            ) = match (layout, active_nodes) {
                (Some(_), Some(map)) => {
                    let refs: Vec<&ResolvedNode> = map.values().map(|st| st.node).collect();
                    let mut lt = HashMap::new();
                    for (k, st) in map.iter() {
                        if let Some(id) = st.node.id.as_deref() {
                            lt.insert(id.to_string(), st.local_time);
                        }
                        lt.entry(k.clone()).or_insert(st.local_time);
                    }
                    (refs, Some(lt))
                }
                _ => (Vec::new(), None),
            };
            render_presenter_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                scene_origin,
                node_bounds,
                Some(scene_refs_vec.as_slice()),
                font_registry,
                svg_cache,
                paragraph_cache,
                canvas_size,
                times_map_opt.as_ref(),
                fps,
            );
        }

        "diagram" | "flow" => {
            render_diagram_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                svg_cache,
                paragraph_cache,
            );
        }

        "compare" => {
            // Before/after overlay: after fills the box, before fills the
            // same box clipped to its side of the divider (JS: absolute
            // inset:0 layers + clip-path). Children render full-bleed;
            // size inner content explicitly.
            let pos = crate::compare_node::compare_position(attrs);
            let vertical = crate::compare_node::compare_vertical(attrs);
            // Seam gutter: inset each layer from the divider so glyphs are
            // never sliced mid-stroke at rest frames. The gutter collapses
            // at the edges so pos 0/1 stay full-bleed single-layer frames.
            let gutter = crate::compare_node::compare_gutter(attrs);
            canvas.save();
            canvas.clip_rect(local_rect, skia_safe::ClipOp::Intersect, true);
            let full_bleed = KurboRect::new(0.0, 0.0, w as f64, h as f64);
            if let (Some(layout_ref), Some(active_map_ref)) = (layout, active_nodes) {
                if let Some(after) = resolved.children.get(1) {
                    let key = crate::layout_bridge::get_node_key(after);
                    if let Some(st) = active_map_ref.get(&key) {
                        canvas.save();
                        let after_region = if vertical {
                            let y = h * pos;
                            let g = gutter.clamp(0.0, y.min(h - y).max(0.0));
                            Rect::from_xywh(0.0, y + g, w, (h - y - g).max(0.0))
                        } else {
                            let x = w * pos;
                            let g = gutter.clamp(0.0, x.min(w - x).max(0.0));
                            Rect::from_xywh(x + g, 0.0, (w - x - g).max(0.0), h)
                        };
                        canvas.clip_rect(after_region, skia_safe::ClipOp::Intersect, true);
                        paint_node_with_keyframes_and_errors(
                            canvas,
                            after,
                            st,
                            full_bleed,
                            Some(layout_ref),
                            Some(active_map_ref),
                            font_registry,
                            image_cache,
                            video_cache,
                            lottie_cache,
                            svg_cache,
                            qr_cache,
                            paragraph_cache,
                            audio_cache,
                            math_cache,
                            keyframes,
                            fps,
                            skip_morph_ids,
                            shader_errors,
                            scene_start,
                        );
                        canvas.restore();
                    }
                }
                if let Some(before) = resolved.children.get(0) {
                    let key = crate::layout_bridge::get_node_key(before);
                    if let Some(st) = active_map_ref.get(&key) {
                        canvas.save();
                        let region = if vertical {
                            let y = h * pos;
                            let g = gutter.clamp(0.0, y.min(h - y).max(0.0));
                            Rect::from_xywh(0.0, 0.0, w, (y - g).max(0.0))
                        } else {
                            let x = w * pos;
                            let g = gutter.clamp(0.0, x.min(w - x).max(0.0));
                            Rect::from_xywh(0.0, 0.0, (x - g).max(0.0), h)
                        };
                        canvas.clip_rect(region, skia_safe::ClipOp::Intersect, true);
                        paint_node_with_keyframes_and_errors(
                            canvas,
                            before,
                            st,
                            full_bleed,
                            Some(layout_ref),
                            Some(active_map_ref),
                            font_registry,
                            image_cache,
                            video_cache,
                            lottie_cache,
                            svg_cache,
                            qr_cache,
                            paragraph_cache,
                            audio_cache,
                            math_cache,
                            keyframes,
                            fps,
                            skip_morph_ids,
                            shader_errors,
                            scene_start,
                        );
                        canvas.restore();
                    }
                }
            }
            render_compare_chrome(canvas, local_rect, attrs, font_registry, paragraph_cache);
            canvas.restore();
            // Balance the outer compositing saves and return early so the
            // generic children pass below does not repaint the layers.
            if has_mask {
                crate::mask::render_mask(canvas, local_rect, style, image_cache);
            }
            if has_layer {
                canvas.restore();
            }
            canvas.restore();
            return;
        }

        "narrator" => {
            // Invisible anchor node: no pixels drawn
        }

        "table" => {
            // Real HTML table layout: the node positions its own rows/cells
            // (CSS table algorithm), so skip the generic children pass below.
            crate::table_node::render_table_node(
                canvas,
                local_rect,
                resolved,
                style,
                active_state,
                active_nodes,
                font_registry,
                image_cache,
                video_cache,
                lottie_cache,
                svg_cache,
                qr_cache,
                paragraph_cache,
                audio_cache,
                math_cache,
                keyframes,
                fps,
                scene_start,
            );
            if has_mask {
                crate::mask::render_mask(canvas, local_rect, style, image_cache);
            }
            if has_layer {
                canvas.restore();
            }
            canvas.restore();
            return;
        }

        "waveform" => {
            render_waveform_node(canvas, local_rect, attrs, style, active_state, active_nodes, audio_cache);
        }

        "captions" => {
            render_captions_node(
                canvas,
                local_rect,
                attrs,
                style,
                active_state,
                font_registry,
                paragraph_cache,
                image_cache.base_dir(),
                &resolved.node.words,
            );
        }

        "camera" => {
            let mut cam_attrs = crate::camera_node::CameraAttrs::from_attrs(attrs);

            // 1. Clip to camera viewport if clip is enabled
            if cam_attrs.clip {
                canvas.clip_rect(local_rect, skia_safe::ClipOp::Intersect, true);
            }

            // 2. Resolve target tracking if trackId is set
            if let Some(ref track_id) = cam_attrs.track_id {
                if let Some(layout_ref) = layout {
                    let target_clean = track_id.strip_prefix('#').unwrap_or(track_id);
                    let target_bounds = layout_ref
                        .abs_node_bounds
                        .get(target_clean)
                        .or_else(|| layout_ref.abs_node_bounds.get(track_id.as_str()));

                    if let Some(target_b) = target_bounds {
                        let cam_key = crate::layout_bridge::get_node_key(resolved);
                        let cam_abs = layout_ref.abs_node_bounds.get(&cam_key);
                        let (cam_ox, cam_oy) = cam_abs
                            .map(|b| (b.x0 as f32, b.y0 as f32))
                            .unwrap_or((bounds.x0 as f32, bounds.y0 as f32));

                        let mut target_anim_tx = 0.0f32;
                        let mut target_anim_ty = 0.0f32;

                        if let Some(active_map_ref) = active_nodes {
                            let target_active = active_map_ref
                                .get(target_clean)
                                .or_else(|| active_map_ref.get(track_id.as_str()));

                            if let Some(t_active) = target_active {
                                let t_node = &t_active.node.node;
                                let tf_str = if !t_node.animations.is_empty() {
                                    let mut t_style = t_node.style.clone().unwrap_or_default();
                                    let mut t_attrs = t_node.attrs.clone();
                                    j2v_animation::interpolate::evaluate_property_animations(
                                        &mut t_style,
                                        &mut t_attrs,
                                        &t_node.animations,
                                        t_active.local_time,
                                        fps_u32,
                                    );
                                    t_style.transform
                                } else {
                                    t_node.style.as_ref().and_then(|s| s.transform.clone())
                                };

                                if let Some(ref tf) = tf_str {
                                    let m = j2v_animation::parse_transform_mat4(tf);
                                    let cols = m.to_cols_array();
                                    target_anim_tx += cols[12];
                                    target_anim_ty += cols[13];
                                }

                                if let Some(ref anim_in) = t_node.animation_in {
                                    let enter_delay = anim_in
                                        .delay
                                        .as_deref()
                                        .map(|d| j2v_animation::interpolate::parse_time_secs(d, fps as f32))
                                        .unwrap_or(0.0) as f64;
                                    if t_active.local_time >= enter_delay {
                                        let in_state = evaluate_preset_in(
                                            &anim_in.preset,
                                            t_active.enter_progress,
                                            anim_in.easing.as_deref(),
                                            anim_in.distance,
                                        );
                                        let in_cols = in_state.transform.to_cols_array();
                                        target_anim_tx += in_cols[12];
                                        target_anim_ty += in_cols[13];
                                    }
                                }

                                if let Some(ref anim_out) = t_node.animation_out {
                                    if t_active.exit_progress > 0.0 {
                                        let out_state = evaluate_preset_out(
                                            &anim_out.preset,
                                            t_active.exit_progress,
                                            anim_out.easing.as_deref(),
                                            anim_out.distance,
                                        );
                                        let out_cols = out_state.transform.to_cols_array();
                                        target_anim_tx += out_cols[12];
                                        target_anim_ty += out_cols[13];
                                    }
                                }
                            }
                        }

                        let target_cx = (target_b.x0 as f32 - cam_ox) + (target_b.width() as f32 * 0.5) + target_anim_tx;
                        let target_cy = (target_b.y0 as f32 - cam_oy) + (target_b.height() as f32 * 0.5) + target_anim_ty;

                        let cx = w * cam_attrs.origin_x;
                        let cy = h * cam_attrs.origin_y;
                        let zoom = cam_attrs.zoom.max(0.001);

                        let track_pan_x = zoom * (target_cx - cx) - cam_attrs.track_offset_x;
                        let track_pan_y = zoom * (target_cy - cy) - cam_attrs.track_offset_y;
                        cam_attrs.pan_x += track_pan_x;
                        cam_attrs.pan_y += track_pan_y;
                    }
                }
            }

            // 3. Compute deterministic procedural shake
            let (shake_dx, shake_dy, shake_drot) = crate::camera_node::compute_camera_shake(
                &cam_attrs,
                active_state.local_time,
            );

            // 4. Compute camera 2D + 3D matrix
            let cam_mat = crate::camera_node::compute_camera_matrix(
                &cam_attrs,
                w,
                h,
                shake_dx,
                shake_dy,
                shake_drot,
            );

            // 5. Apply camera transform & optional optical blur
            canvas.save();
            let has_blur = cam_attrs.blur > 0.001;
            if has_blur {
                let blur_sigma = cam_attrs.blur * 0.5;
                if let Some(blur_filter) = skia_safe::image_filters::blur((blur_sigma, blur_sigma), None, None, None) {
                    let mut blur_paint = skia_safe::Paint::default();
                    blur_paint.set_image_filter(blur_filter);
                    let mut rec = skia_safe::canvas::SaveLayerRec::default();
                    rec = rec.bounds(&local_rect).paint(&blur_paint);
                    canvas.save_layer(&rec);
                }
            }
            canvas.concat_44(&mat4_to_m44(&cam_mat));

            // 6. Paint child nodes hierarchically inside camera space
            if let (Some(layout_ref), Some(active_map_ref)) = (layout, active_nodes) {
                for child in get_sorted_children_at(&resolved.children, active_nodes) {
                    let child_key = crate::layout_bridge::get_node_key(child);
                    if let Some(child_active) = active_map_ref.get(&child_key) {
                        // 9A fixed/contents handling, as in the generic pass
                        // below (anchor is this camera node's absolute origin).
                        let child_bounds = if is_position_fixed_node(child) {
                            let anchor = abs_origin(
                                layout_ref,
                                &crate::layout_bridge::get_node_key(resolved),
                            );
                            fixed_child_bounds(layout_ref, &child_key, anchor)
                                .or_else(|| layout_ref.node_bounds.get(&child_key).copied())
                        } else if let Some(b) = layout_ref.node_bounds.get(&child_key) {
                            Some(*b)
                        } else if is_display_contents_node(child) {
                            let (ax, ay) = abs_origin(
                                layout_ref,
                                &crate::layout_bridge::get_node_key(resolved),
                            );
                            Some(KurboRect::new(ax, ay, ax, ay))
                        } else {
                            None
                        };
                        if let Some(child_bounds) = child_bounds {
                            paint_node_with_keyframes_and_errors(
                                canvas,
                                child,
                                child_active,
                                child_bounds,
                                Some(layout_ref),
                                Some(active_map_ref),
                                font_registry,
                                image_cache,
                                video_cache,
                                lottie_cache,
                                svg_cache,
                                qr_cache,
                                paragraph_cache,
                                audio_cache,
                                math_cache,
                                keyframes,
                                fps,
                                skip_morph_ids,
                                shader_errors,
                                scene_start,
                            );
                        }
                    }
                }
            }

            // 7. Restore camera space & blur
            if has_blur {
                canvas.restore();
            }
            canvas.restore();

            // 8. Render optical post-processing overlays (Vignette, CinemaScope bars, Flash, Viewfinder HUD)
            crate::camera_node::render_camera_overlays(canvas, w, h, &cam_attrs);

            // 9. Balance outer layer/save and return early to prevent double painting children
            if has_mask {
                crate::mask::render_mask(canvas, local_rect, style, image_cache);
            }
            if has_layer {
                canvas.restore();
            }
            canvas.restore();
            return;
        }

        _ => {
            // General container: background/border already drawn above
        }
    }

    // 7. Paint child nodes hierarchically inside parent's coordinate space & compositing layer
    if let (Some(layout_ref), Some(active_map_ref)) = (layout, active_nodes) {
        for child in get_sorted_children_at(&resolved.children, active_nodes) {
            // HTML Phase 3: closed `<details>` paints only `<summary>`.
            if node.tag.eq_ignore_ascii_case("details")
                && !is_open(attrs)
                && !child.tag.eq_ignore_ascii_case("summary")
            {
                continue;
            }
            // HTML Phase 4: `<select>` consumes its `<option>`/`<optgroup>`
            // children as data — never paint them as boxes on top.
            if node.tag.eq_ignore_ascii_case("select") {
                continue;
            }
            if child.tag.eq_ignore_ascii_case("option") || child.tag.eq_ignore_ascii_case("optgroup") {
                continue;
            }
            let child_key = crate::layout_bridge::get_node_key(child);
            if let Some(child_active) = active_map_ref.get(&child_key) {
                // 9A: fixed children are viewport-anchored (bounds are
                // root-relative, re-anchor to this node); contents children
                // have no box/bounds and paint via their own fast path with
                // this node's absolute origin as the fixed anchor.
                let child_bounds = if is_position_fixed_node(child) {
                    let anchor = abs_origin(
                        layout_ref,
                        &crate::layout_bridge::get_node_key(resolved),
                    );
                    fixed_child_bounds(layout_ref, &child_key, anchor)
                        .or_else(|| layout_ref.node_bounds.get(&child_key).copied())
                } else if let Some(b) = layout_ref.node_bounds.get(&child_key) {
                    Some(*b)
                } else if is_display_contents_node(child) {
                    let (ax, ay) = abs_origin(
                        layout_ref,
                        &crate::layout_bridge::get_node_key(resolved),
                    );
                    Some(KurboRect::new(ax, ay, ax, ay))
                } else {
                    None
                };
                if let Some(child_bounds) = child_bounds {
                    paint_node_with_keyframes_and_errors(
                        canvas,
                        child,
                        child_active,
                        child_bounds,
                        Some(layout_ref),
                        Some(active_map_ref),
                        font_registry,
                        image_cache,
                        video_cache,
                        lottie_cache,
                        svg_cache,
                        qr_cache,
                        paragraph_cache,
                        audio_cache,
                        math_cache,
                        keyframes,
                        fps,
                        skip_morph_ids,
                        shader_errors,
                        scene_start,
                    );
                }
            }
        }
    }

    if has_mask {
        crate::mask::render_mask(canvas, local_rect, style, image_cache);
    }
    if has_layer {
        canvas.restore();
    }

    canvas.restore();
}

#[cfg(test)]
mod phase3_paint_tests {
    use super::*;
    use crate::context::RenderContext;
    use j2v_types::style::Style;
    use j2v_types::values::Color as JColor;
    use std::collections::HashMap;

    fn rn(
        tag: &str,
        id: &str,
        attrs: &[(&str, serde_json::Value)],
        content: Option<&str>,
        style: Option<Style>,
        children: Vec<ResolvedNode>,
    ) -> ResolvedNode {
        ResolvedNode {
            id: Some(id.to_string()),
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: tag.to_string(),
                id: Some(id.to_string()),
                attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
                content: content.map(str::to_string),
                style,
                ..Default::default()
            },
            children,
            resolved_attr_times: Default::default(),
        }
    }

    /// Paints `resolved` into a 300x160 surface cleared to `bg` and returns pixels.
    fn paint_pixels_on(
        resolved: &ResolvedNode,
        bounds: KurboRect,
        bg: skia_safe::Color,
    ) -> Vec<u8> {
        let mut ctx = RenderContext::new(300, 160).unwrap();
        let canvas = ctx.surface.canvas();
        canvas.clear(bg);
        let active = ActiveNodeState {
            node: resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        paint_node(
            canvas,
            resolved,
            &active,
            bounds,
            None,
            None,
            &FontRegistry::new(),
            &ImageCache::new(),
            &VideoCache::new(),
            &LottieCache::new(),
            &SvgCache::new(),
            &QrMatrixCache::new(),
            None,
            &AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
        let mut buf = vec![0u8; 300 * 160 * 4];
        ctx.extract_pixels(&mut buf).unwrap();
        buf
    }

    /// Paints `resolved` into a 300x160 transparent surface at (0,0) and returns pixels.
    fn paint_pixels(resolved: &ResolvedNode, bounds: KurboRect) -> Vec<u8> {
        paint_pixels_on(resolved, bounds, skia_safe::Color::TRANSPARENT)
    }

    fn alpha_at(buf: &[u8], x: usize, y: usize) -> u8 {
        buf[(y * 300 + x) * 4 + 3]
    }

    #[test]
    fn phase3_button_disabled_dims_to_half_opacity() {
        let style = Style {
            background_color: Some(JColor::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        let enabled = rn("button", "b", &[], Some("Go"), Some(style.clone()), vec![]);
        let px = paint_pixels(&enabled, KurboRect::new(0.0, 0.0, 150.0, 60.0));
        assert_eq!(alpha_at(&px, 5, 5), 255, "enabled button bg must be opaque");

        let disabled = rn(
            "button",
            "b",
            &[("disabled", serde_json::json!(true))],
            Some("Go"),
            Some(style),
            vec![],
        );
        let px = paint_pixels(&disabled, KurboRect::new(0.0, 0.0, 150.0, 60.0));
        let a = alpha_at(&px, 5, 5);
        assert!(a > 100 && a < 180, "disabled button bg must be ~0.5 alpha, got {a}");

        let not_disabled = rn(
            "button",
            "b",
            &[("disabled", serde_json::json!("false"))],
            Some("Go"),
            None,
            vec![],
        );
        let _ = not_disabled; // truthiness covered in form_controls tests
        let _ = HashMap::<String, serde_json::Value>::new();
    }

    #[test]
    fn phase3_dialog_closed_paints_nothing_open_paints_box() {
        let style = Style {
            background_color: Some(JColor::WHITE),
            ..Default::default()
        };
        let closed = rn("dialog", "d", &[], Some("Modal"), Some(style.clone()), vec![]);
        let px = paint_pixels(&closed, KurboRect::new(0.0, 0.0, 200.0, 100.0));
        assert!(px.iter().all(|&v| v == 0), "closed dialog must paint nothing");

        let open = rn(
            "dialog",
            "d",
            &[("open", serde_json::json!(true))],
            Some("Modal"),
            Some(style),
            vec![],
        );
        let px = paint_pixels(&open, KurboRect::new(0.0, 0.0, 200.0, 100.0));
        assert!(alpha_at(&px, 100, 50) > 200, "open dialog must paint its box");
    }

    #[test]
    fn phase3_fieldset_top_border_cut_behind_legend() {
        let mut fs = Style::default();
        fs.border = Some("2px solid #c0c0c0".to_string());
        fs.padding_left = Some(j2v_types::values::LengthPercentage::Points(12.0));
        let legend = rn("legend", "leg", &[], Some("Legend"), None, vec![]);
        let root = rn("fieldset", "fs", &[], None, Some(fs), vec![legend]);
        let px = paint_pixels(&root, KurboRect::new(0.0, 0.0, 260.0, 120.0));
        // Fallback legend rect starts at border+padding (x=14, w=90):
        // top border inside it is cut, outside it survives.
        assert_eq!(alpha_at(&px, 50, 1), 0, "top border behind legend must be cut");
        assert!(alpha_at(&px, 200, 1) > 128, "top border outside legend must survive");
        assert!(alpha_at(&px, 1, 60) > 128, "left border must survive");

        // Regression: over an opaque blue scene background, the legend cutout
        // must clip only the top border and preserve the blue scene background
        // (never punch a transparent BlendMode::Clear hole).
        let px_bg = paint_pixels_on(
            &root,
            KurboRect::new(0.0, 0.0, 260.0, 120.0),
            skia_safe::Color::from_rgb(20, 40, 200),
        );
        let cut_i = (1 * 300 + 50) * 4;
        assert_eq!(px_bg[cut_i + 3], 255, "cutout pixel must stay opaque");
        assert!(
            px_bg[cut_i + 2] > 180 && px_bg[cut_i] < 40,
            "cutout pixel must preserve blue scene background, got {:?}",
            &px_bg[cut_i..cut_i + 4]
        );
        let border_i = (1 * 300 + 200) * 4;
        assert!(
            px_bg[border_i] > 150 && px_bg[border_i + 1] > 150,
            "top border outside legend must remain gray, got {:?}",
            &px_bg[border_i..border_i + 4]
        );
    }

    #[test]
    fn phase3_details_triangle_paints_on_summary() {
        let style = Style {
            color: Some(JColor::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        let summary = rn("summary", "sum", &[], Some("More"), None, vec![]);
        let closed = rn("details", "det", &[], None, Some(style.clone()), vec![summary]);
        let px = paint_pixels(&closed, KurboRect::new(0.0, 0.0, 200.0, 80.0));
        // Closed triangle at fallback center (9, 9): point (7, 9) is inside.
        let i = (9 * 300 + 7) * 4;
        assert!(
            px[i] > 150 && px[i + 3] > 150,
            "closed triangle must paint red at (7,9), got {:?}",
            &px[i..i + 4]
        );

        let open = rn(
            "details",
            "det",
            &[("open", serde_json::json!(true))],
            None,
            Some(style),
            vec![rn("summary", "sum", &[], Some("More"), None, vec![])],
        );
        let px = paint_pixels(&open, KurboRect::new(0.0, 0.0, 200.0, 80.0));
        // Open triangle points down: (9, 11) inside, (7, 9) near edge may miss.
        let i = (11 * 300 + 9) * 4;
        assert!(
            px[i] > 150 && px[i + 3] > 150,
            "open triangle must paint red at (9,11), got {:?}",
            &px[i..i + 4]
        );
    }

    #[test]
    fn phase4_input_box_hidden_and_disabled() {
        let text_input = rn(
            "input",
            "i",
            &[("type", serde_json::json!("text")), ("value", serde_json::json!("hi"))],
            None,
            None,
            vec![],
        );
        let px = paint_pixels(&text_input, KurboRect::new(0.0, 0.0, 180.0, 32.0));
        assert_eq!(alpha_at(&px, 90, 16), 255, "text input box must paint opaque");
        let i = (16 * 300 + 90) * 4;
        assert!(px[i] > 200, "default input bg is white, got {:?}", &px[i..i + 4]);

        // Disabled dims the whole control to ~0.5 opacity.
        let disabled = rn(
            "input",
            "i",
            &[
                ("type", serde_json::json!("text")),
                ("value", serde_json::json!("hi")),
                ("disabled", serde_json::json!(true)),
            ],
            None,
            None,
            vec![],
        );
        let px = paint_pixels(&disabled, KurboRect::new(0.0, 0.0, 180.0, 32.0));
        let a = alpha_at(&px, 90, 16);
        assert!(a > 100 && a < 180, "disabled input must dim to ~0.5, got alpha {a}");

        // Hidden paints nothing even with an authored background.
        let style = Style {
            background_color: Some(JColor::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        let hidden = rn(
            "input",
            "i",
            &[("type", serde_json::json!("hidden"))],
            None,
            Some(style),
            vec![],
        );
        let px = paint_pixels(&hidden, KurboRect::new(0.0, 0.0, 180.0, 32.0));
        assert!(px.iter().all(|&v| v == 0), "hidden input must paint nothing");

        // Author border wins over the default: the painter's red border ring
        // survives under the control fill (edge pixel red, center white).
        let mut bordered_style = Style::default();
        bordered_style.border = Some("3px solid #ff0000".to_string());
        let bordered = rn(
            "input",
            "i",
            &[("type", serde_json::json!("text")), ("value", serde_json::json!("hi"))],
            None,
            Some(bordered_style),
            vec![],
        );
        let px = paint_pixels(&bordered, KurboRect::new(0.0, 0.0, 180.0, 32.0));
        let i = (16 * 300 + 1) * 4;
        assert!(
            px[i] > 180 && px[i + 1] < 100,
            "author red border at (1,16), got {:?}",
            &px[i..i + 4]
        );
        let i = (16 * 300 + 90) * 4;
        assert!(px[i] > 200, "bordered input interior stays white, got {:?}", &px[i..i + 4]);
    }

    #[test]
    fn phase4_checkbox_textarea_select_and_output_paint() {
        // Checked checkbox fills accent.
        let checkbox = rn(
            "input",
            "c",
            &[("type", serde_json::json!("checkbox")), ("checked", serde_json::json!(true))],
            None,
            None,
            vec![],
        );
        let px = paint_pixels(&checkbox, KurboRect::new(0.0, 0.0, 40.0, 40.0));
        let i = (5 * 300 + 5) * 4;
        assert!(
            px[i + 2] > 180 && px[i] < 120,
            "checked checkbox accent at (5,5), got {:?}",
            &px[i..i + 4]
        );

        // Textarea paints its default white box.
        let textarea = rn(
            "textarea",
            "t",
            &[("placeholder", serde_json::json!("Write"))],
            None,
            None,
            vec![],
        );
        let px = paint_pixels(&textarea, KurboRect::new(0.0, 0.0, 220.0, 80.0));
        assert_eq!(alpha_at(&px, 110, 40), 255, "textarea box must paint opaque");

        // Select paints a box + chevron in the author color.
        let style = Style {
            color: Some(JColor::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        let option = rn("option", "o", &[("selected", serde_json::json!(true))], Some("Pear"), None, vec![]);
        let select = rn("select", "s", &[], None, Some(style), vec![option]);
        let px = paint_pixels(&select, KurboRect::new(0.0, 0.0, 180.0, 32.0));
        assert_eq!(alpha_at(&px, 90, 4), 255, "select box must paint opaque");
        let i = (16 * 300 + 166) * 4;
        assert!(
            px[i] > 150 && px[i + 3] > 150,
            "red chevron at (166,16), got {:?}",
            &px[i..i + 4]
        );

        // Standalone <output> paints its content (and attrs.value fallback) as text.
        let out_style = Style {
            color: Some(JColor::new(1.0, 0.0, 0.0, 1.0)),
            font_size: Some(j2v_types::values::LengthPercentage::Points(32.0)),
            ..Default::default()
        };
        let count_red = |px: &[u8]| {
            px.chunks_exact(4)
                .filter(|p| p[0] > 150 && p[1] < 100 && p[2] < 100 && p[3] > 150)
                .count()
        };
        let output = rn("output", "out", &[], Some("42"), Some(out_style.clone()), vec![]);
        let px = paint_pixels(&output, KurboRect::new(0.0, 0.0, 200.0, 60.0));
        assert!(count_red(&px) > 10, "output content must paint red text");
        let output_value = rn(
            "output",
            "out",
            &[("value", serde_json::json!("99"))],
            None,
            Some(out_style),
            vec![],
        );
        let px = paint_pixels(&output_value, KurboRect::new(0.0, 0.0, 200.0, 60.0));
        assert!(count_red(&px) > 10, "output attrs.value must paint red text");
    }
}
