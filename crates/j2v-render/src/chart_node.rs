use std::collections::HashMap;

use j2v_animation::{parse_time_secs, Easing};
use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use skia_safe::{
    gradient::{self, Colors, Gradient, Interpolation},
    Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, RRect, Rect, TileMode,
};

use crate::fonts::FontRegistry;
use crate::text::{render_cached_paragraph_or_create, TextRenderParams};

#[derive(Debug, Clone)]
struct DataItem {
    label: String,
    value: f64,
    color: Option<Color4f>,
}

pub fn render_chart_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let chart_type = attrs
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("bar");

    match chart_type {
        "bar" => render_bar_chart(canvas, rect, attrs, active_state, font_registry, paragraph_cache),
        "line" | "area" => render_line_area_chart(canvas, rect, attrs, active_state, font_registry, paragraph_cache),
        "donut" | "pie" | "ring" => render_donut_chart(canvas, rect, attrs, active_state, font_registry, paragraph_cache),
        "kpi" => render_kpi_card(canvas, rect, attrs, active_state, font_registry, paragraph_cache),
        _ => render_bar_chart(canvas, rect, attrs, active_state, font_registry, paragraph_cache),
    }
}

pub fn render_kpi_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    render_kpi_card(canvas, rect, attrs, active_state, font_registry, paragraph_cache);
}

fn parse_color(val: Option<&serde_json::Value>, fallback: Color4f) -> Color4f {
    val.and_then(|v| v.as_str())
        .and_then(|s| {
            J2vColor::from_hex(s)
                .or_else(|| J2vColor::from_rgb_str(s))
                .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        })
        .unwrap_or(fallback)
}

fn parse_data_items(attrs: &HashMap<String, serde_json::Value>) -> Vec<DataItem> {
    attrs
        .get("data")
        .map(parse_data_array)
        .unwrap_or_default()
}

fn parse_data_array(value: &serde_json::Value) -> Vec<DataItem> {
    let mut items = Vec::new();
    let Some(data_arr) = value.as_array() else {
        return items;
    };

    for (i, v) in data_arr.iter().enumerate() {
        let label = v
            .get("label")
            .and_then(|l| l.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Item {}", i + 1));

        let val = v.get("value").and_then(|val| val.as_f64()).unwrap_or(0.0);

        let color = v.get("color").and_then(|c| c.as_str()).and_then(|s| {
            J2vColor::from_hex(s)
                .or_else(|| J2vColor::from_rgb_str(s))
                .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        });

        items.push(DataItem {
            label,
            value: val,
            color,
        });
    }
    items
}

/// Resolves chart data at a node-local time, including keyframe morphing.
/// Mirrors `evaluateChartData` in the TS chart node: before the first
/// keyframe data is held, between keyframes values interpolate by label using
/// the arriving keyframe's easing, and after the last keyframe it is held.
fn evaluate_chart_data(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
) -> Vec<DataItem> {
    if let Some(keyframes) = attrs.get("keyframes").and_then(|v| v.as_array()) {
        if !keyframes.is_empty() {
            let mut sorted: Vec<(f64, Vec<DataItem>, Option<String>)> = keyframes
                .iter()
                .map(|key| {
                    let time = key
                        .get("time")
                        .and_then(|v| v.as_str())
                        .map(|s| parse_time_secs(s, 30.0) as f64)
                        .unwrap_or(0.0);
                    let data = key
                        .get("data")
                        .map(parse_data_array)
                        .unwrap_or_default();
                    let easing = key
                        .get("easing")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    (time, data, easing)
                })
                .collect();
            sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

            if local_time <= sorted[0].0 {
                return sorted[0].1.clone();
            }
            let last = sorted.last().expect("non-empty keyframes");
            if local_time >= last.0 {
                return last.1.clone();
            }

            for pair in sorted.windows(2) {
                let (t0, data0, _) = &pair[0];
                let (t1, data1, easing) = &pair[1];
                if local_time >= *t0 && local_time <= *t1 {
                    let span = *t1 - *t0;
                    let segment_t = if span > 0.0 {
                        ((local_time - *t0) / span) as f32
                    } else {
                        1.0
                    };
                    let ease_name = easing
                        .as_deref()
                        .or_else(|| attrs.get("easing").and_then(|v| v.as_str()))
                        .unwrap_or("easeInOutCubic");
                    let eased = Easing::parse(ease_name).evaluate(segment_t);

                    let mut labels: Vec<String> = Vec::new();
                    for item in data0.iter().chain(data1.iter()) {
                        if !labels.iter().any(|l| l == &item.label) {
                            labels.push(item.label.clone());
                        }
                    }

                    return labels
                        .into_iter()
                        .map(|label| {
                            let d0 = data0.iter().find(|d| d.label == label);
                            let d1 = data1.iter().find(|d| d.label == label);
                            let v0 = d0.map(|d| d.value).unwrap_or(0.0);
                            let v1 = d1.map(|d| d.value).unwrap_or(0.0);
                            let value = v0 + (v1 - v0) * eased as f64;
                            let color = d1.and_then(|d| d.color).or_else(|| d0.and_then(|d| d.color));
                            DataItem {
                                label,
                                value: (value * 100.0).round() / 100.0,
                                color,
                            }
                        })
                        .collect();
                }
            }

            return last.1.clone();
        }
    }

    let items = parse_data_items(attrs);
    if !items.is_empty() {
        return items;
    }

    ["A", "B", "C", "D"]
        .iter()
        .zip([30.0, 60.0, 45.0, 80.0])
        .map(|(label, value)| DataItem {
            label: label.to_string(),
            value,
            color: None,
        })
        .collect()
}

fn chart_seconds(attrs: &HashMap<String, serde_json::Value>, key: &str, default: f64) -> f64 {
    attrs
        .get(key)
        .and_then(|v| {
            v.as_str()
                .map(|s| parse_time_secs(s, 30.0) as f64)
                .or_else(|| v.as_f64())
        })
        .unwrap_or(default)
}

fn chart_easing(attrs: &HashMap<String, serde_json::Value>, default: &str) -> Easing {
    Easing::parse(
        attrs
            .get("easing")
            .and_then(|v| v.as_str())
            .unwrap_or(default),
    )
}

fn parse_gradient_colors(attrs: &HashMap<String, serde_json::Value>) -> Vec<Color4f> {
    attrs
        .get("gradient")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .filter_map(|s| {
                    J2vColor::from_hex(s)
                        .or_else(|| J2vColor::from_rgb_str(s))
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                })
                .collect()
        })
        .unwrap_or_default()
}


// ==========================================
// 1. BAR CHART
// ==========================================
fn render_bar_chart(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let items = evaluate_chart_data(attrs, active_state.local_time);
    if items.is_empty() {
        return;
    }

    let show_grid = attrs.get("showGrid").and_then(|v| v.as_bool()).unwrap_or(true);
    let show_labels = attrs.get("showLabels").and_then(|v| v.as_bool()).unwrap_or(true);
    let show_values = attrs.get("showValues").and_then(|v| v.as_bool()).unwrap_or(true);
    let bar_radius = attrs.get("radius").and_then(|v| v.as_f64()).unwrap_or(6.0) as f32;
    let custom_gap = attrs.get("gap").and_then(|v| v.as_f64()).map(|g| g as f32);

    let delay = chart_seconds(attrs, "delay", 0.0);
    let anim_duration = chart_seconds(attrs, "drawDuration", 2.0).max(0.0001);
    let stagger = attrs
        .get("stagger")
        .map(|v| {
            v.as_str()
                .map(|s| parse_time_secs(s, 30.0) as f64)
                .or_else(|| v.as_f64())
                .unwrap_or(0.08)
        })
        .unwrap_or(0.08);
    let ease = chart_easing(attrs, "easeOutCubic");
    let gradient_colors = parse_gradient_colors(attrs);

    let text_color = parse_color(attrs.get("textColor"), Color4f::new(0.42, 0.47, 0.55, 1.0));
    let val_color = parse_color(attrs.get("valueColor"), text_color);
    let grid_color = parse_color(attrs.get("gridColor"), Color4f::new(0.50, 0.55, 0.62, 0.18));

    let max_val = items.iter().map(|it| it.value).fold(0.0f64, |a, b| a.max(b)).max(1.0);

    let bottom_margin = if show_labels { 40.0 } else { 10.0 };
    let top_margin = if show_values { 36.0 } else { 10.0 };
    let chart_h = (rect.height() - top_margin - bottom_margin).max(10.0);
    let chart_bottom = rect.bottom() - bottom_margin;
    let _chart_top = rect.top() + top_margin;

    // 1. Draw horizontal gridlines
    if show_grid {
        let grid_lines = 4;
        let mut grid_paint = Paint::default();
        grid_paint.set_color4f(grid_color, None);
        grid_paint.set_stroke_width(1.0);

        for step in 0..=grid_lines {
            let y = chart_bottom - (chart_h * (step as f32 / grid_lines as f32));
            canvas.draw_line(
                Point::new(rect.left(), y),
                Point::new(rect.right(), y),
                &grid_paint,
            );
        }
    }

    // 2. Compute bar layout
    let n = items.len() as f32;
    let gap = custom_gap.unwrap_or_else(|| (rect.width() * 0.04).clamp(12.0, 36.0));
    let total_gaps = (n - 1.0).max(0.0) * gap;
    let bar_w = ((rect.width() - total_gaps) / n).max(8.0);

    // Staggered build-up animation, driven by `delay` / `drawDuration` / `stagger`
    // and `easing` (defaults match the TS chart node).
    let mut cur_x = rect.left();
    for (i, item) in items.iter().enumerate() {
        let bar_start = delay + i as f64 * stagger;
        let item_prog = ((active_state.local_time - bar_start) / anim_duration).clamp(0.0, 1.0);
        let item_eased = ease.evaluate(item_prog as f32);

        let final_h = ((item.value / max_val) as f32) * chart_h;
        let current_h = (final_h * item_eased).max(0.0);

        let bar_top = chart_bottom - current_h;
        let bar_rect = Rect::from_xywh(cur_x, bar_top, bar_w, current_h);

        // Bar fill color
        let bar_color = item.color.unwrap_or_else(|| {
            let palette = [
                Color4f::new(0.22, 0.74, 0.97, 1.0), // Sky
                Color4f::new(0.06, 0.73, 0.51, 1.0), // Emerald
                Color4f::new(0.96, 0.62, 0.04, 1.0), // Amber
                Color4f::new(0.51, 0.55, 0.97, 1.0), // Indigo
                Color4f::new(0.75, 0.52, 0.99, 1.0), // Violet
            ];
            palette[i % palette.len()]
        });

        // Vertical gradient for bars for modern depth
        let mut bar_paint = Paint::default();
        bar_paint.set_style(PaintStyle::Fill);
        bar_paint.set_anti_alias(true);
        bar_paint.set_dither(true);

        let p0 = Point::new(cur_x, bar_top);
        let p1 = Point::new(cur_x, chart_bottom);
        let lighter = Color4f::new(
            (bar_color.r * 1.2).min(1.0),
            (bar_color.g * 1.2).min(1.0),
            (bar_color.b * 1.2).min(1.0),
            bar_color.a,
        );

        let gradient_stops: Vec<Color4f> = if gradient_colors.len() >= 2 {
            gradient_colors.clone()
        } else {
            vec![lighter, bar_color]
        };
        let colors_spec = Colors::new_evenly_spaced(
            &gradient_stops,
            TileMode::Clamp,
            Some(skia_safe::ColorSpace::new_srgb()),
        );
        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));

        if let Some(shader) = gradient::shaders::linear_gradient((p0, p1), &grad, None) {
            bar_paint.set_shader(shader);
        } else {
            bar_paint.set_color4f(bar_color, None);
        }

        if current_h > 0.01 {
            let rrect = RRect::new_rect_xy(bar_rect, bar_radius, bar_radius);
            canvas.draw_rrect(rrect, &bar_paint);
        }

        // 3. Draw value text above bar
        if show_values && item_prog > 0.3 {
            let shown_value = item.value * item_eased as f64;
            let val_text = if shown_value.fract().abs() < 0.01 {
                format!("{}", shown_value.round() as i64)
            } else {
                format!("{:.1}", shown_value)
            };

            let val_params = TextRenderParams {
                text: &val_text,
                font_family: "Google Sans",
                font_size: (bar_w * 0.28).clamp(15.0, 22.0),
                font_weight: 700,
                color: val_color,
                text_align: skia_safe::textlayout::TextAlign::Center,
                ..Default::default()
            };
            let val_origin = Point::new(cur_x - bar_w * 0.25, bar_top - 26.0);
            render_cached_paragraph_or_create(
                canvas,
                val_origin,
                &format!("bval_{}", i),
                &val_params,
                font_registry,
                bar_w * 1.5,
                paragraph_cache,
            );
        }

        // 4. Draw label below bar
        if show_labels {
            let label_params = TextRenderParams {
                text: &item.label,
                font_family: "Google Sans",
                font_size: (bar_w * 0.22).clamp(14.0, 18.0),
                font_weight: 600,
                color: text_color,
                text_align: skia_safe::textlayout::TextAlign::Center,
                ..Default::default()
            };
            let label_origin = Point::new(cur_x - bar_w * 0.2, chart_bottom + 10.0);
            render_cached_paragraph_or_create(
                canvas,
                label_origin,
                &format!("blbl_{}", i),
                &label_params,
                font_registry,
                bar_w * 1.4,
                paragraph_cache,
            );
        }

        cur_x += bar_w + gap;
    }
}

// ==========================================
// 2. LINE / AREA CHART
// ==========================================
fn render_line_area_chart(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let items = evaluate_chart_data(attrs, active_state.local_time);
    if items.len() < 2 {
        return;
    }

    let is_area = attrs.get("type").and_then(|v| v.as_str()).unwrap_or("area") == "area";
    let show_grid = attrs.get("showGrid").and_then(|v| v.as_bool()).unwrap_or(true);
    let show_labels = attrs.get("showLabels").and_then(|v| v.as_bool()).unwrap_or(true);
    let show_values = attrs.get("showValues").and_then(|v| v.as_bool()).unwrap_or(false);
    let smooth = attrs.get("smooth").and_then(|v| v.as_bool()).unwrap_or(true);
    let line_w = attrs.get("lineWidth").and_then(|v| v.as_f64()).unwrap_or(3.0) as f32;
    let dot_size = attrs.get("dotSize").and_then(|v| v.as_f64()).unwrap_or(5.0) as f32;

    let delay = chart_seconds(attrs, "delay", 0.0);
    let anim_duration = chart_seconds(attrs, "drawDuration", 2.0);
    let ease = chart_easing(attrs, "easeOutCubic");
    let progress = if anim_duration > 0.0 {
        ((active_state.local_time - delay) / anim_duration).clamp(0.0, 1.0)
    } else if active_state.local_time >= delay {
        1.0
    } else {
        0.0
    };
    let eased = ease.evaluate(progress as f32);
    let gradient_colors = parse_gradient_colors(attrs);

    let line_color = parse_color(attrs.get("color"), Color4f::new(0.22, 0.74, 0.97, 1.0));
    let text_color = parse_color(attrs.get("textColor"), Color4f::new(0.42, 0.47, 0.55, 1.0));
    let val_color = parse_color(attrs.get("valueColor"), text_color);
    let grid_color = parse_color(attrs.get("gridColor"), Color4f::new(0.50, 0.55, 0.62, 0.18));

    let max_val = items.iter().map(|it| it.value).fold(0.0f64, |a, b| a.max(b)).max(1.0);

    let bottom_margin = 36.0;
    let top_margin = 30.0;
    let left_margin = 20.0;
    let right_margin = 20.0;

    let chart_w = rect.width() - left_margin - right_margin;
    let chart_h = rect.height() - top_margin - bottom_margin;
    let chart_bottom = rect.bottom() - bottom_margin;
    let chart_left = rect.left() + left_margin;

    // Gridlines
    if show_grid {
        let mut grid_paint = Paint::default();
        grid_paint.set_color4f(grid_color, None);
        grid_paint.set_stroke_width(1.0);
        for step in 0..=3 {
            let y = chart_bottom - (chart_h * (step as f32 / 3.0));
            canvas.draw_line(
                Point::new(chart_left, y),
                Point::new(chart_left + chart_w, y),
                &grid_paint,
            );
        }
    }

    let n = items.len() as f32;
    let step_x = chart_w / (n - 1.0);

    // Compute point coordinates
    let points: Vec<Point> = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let x = chart_left + (i as f32 * step_x);
            let y = chart_bottom - ((it.value / max_val) as f32 * chart_h);
            Point::new(x, y)
        })
        .collect();

    // Build the curve (Catmull-Rom cubic spline) or a straight polyline.
    let mut line_builder = PathBuilder::new();
    line_builder.move_to(points[0]);

    if !smooth || points.len() <= 2 {
        for point in points.iter().skip(1) {
            line_builder.line_to(*point);
        }
    } else {
        for i in 0..points.len() - 1 {
            let p0 = points[i.saturating_sub(1)];
            let p1 = points[i];
            let p2 = points[i + 1];
            let p3 = points[(i + 2).min(points.len() - 1)];

            let cp1 = Point::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
            let cp2 = Point::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
            line_builder.cubic_to(cp1, cp2, p2);
        }
    }
    let line_path = line_builder.snapshot();

    // Clip curve progression
    canvas.save();
    let clip_w = chart_w * eased + left_margin + 5.0;
    let clip_rect = Rect::from_xywh(rect.left(), rect.top(), clip_w, rect.height());
    canvas.clip_rect(clip_rect, skia_safe::ClipOp::Intersect, false);

    // 1. Draw area gradient fill under curve
    if is_area {
        let mut area_builder = line_builder;
        area_builder.line_to(Point::new(points.last().unwrap().x, chart_bottom));
        area_builder.line_to(Point::new(points[0].x, chart_bottom));
        area_builder.close();
        let area_path = area_builder.detach();

        let mut area_paint = Paint::default();
        area_paint.set_style(PaintStyle::Fill);
        area_paint.set_anti_alias(true);

        let p_top = Point::new(chart_left, rect.top() + top_margin);
        let p_bot = Point::new(chart_left, chart_bottom);
        let top_color = Color4f::new(line_color.r, line_color.g, line_color.b, 0.35);
        let bot_color = Color4f::new(line_color.r, line_color.g, line_color.b, 0.0);

        let colors = [top_color, bot_color];
        let colors_spec = Colors::new_evenly_spaced(
            &colors,
            TileMode::Clamp,
            Some(skia_safe::ColorSpace::new_srgb()),
        );
        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));

        if let Some(shader) = gradient::shaders::linear_gradient((p_top, p_bot), &grad, None) {
            area_paint.set_shader(shader);
        }

        canvas.draw_path(&area_path, &area_paint);
    }

    // 2. Draw line stroke
    let mut stroke_paint = Paint::default();
    stroke_paint.set_style(PaintStyle::Stroke);
    stroke_paint.set_stroke_width(line_w);
    stroke_paint.set_color4f(line_color, None);
    stroke_paint.set_anti_alias(true);
    if gradient_colors.len() >= 2 {
        let colors_spec = Colors::new_evenly_spaced(
            &gradient_colors,
            TileMode::Clamp,
            Some(skia_safe::ColorSpace::new_srgb()),
        );
        let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
        let start = Point::new(chart_left, chart_bottom);
        let end = Point::new(chart_left + chart_w, chart_bottom);
        if let Some(shader) = gradient::shaders::linear_gradient((start, end), &grad, None) {
            stroke_paint.set_shader(shader);
        }
    }
    canvas.draw_path(&line_path, &stroke_paint);

    // 3. Draw dots and labels
    for (i, p) in points.iter().enumerate() {
        let pt_threshold = (i as f64 / (points.len().max(2) - 1) as f64) * 0.85;
        if progress >= pt_threshold && p.x <= clip_rect.right() {
            let mut dot_bg = Paint::default();
            dot_bg.set_style(PaintStyle::Fill);
            dot_bg.set_color4f(Color4f::new(0.08, 0.11, 0.18, 1.0), None);
            dot_bg.set_anti_alias(true);
            canvas.draw_circle(*p, dot_size + 2.0, &dot_bg);

            let mut dot_fg = Paint::default();
            dot_fg.set_style(PaintStyle::Fill);
            dot_fg.set_color4f(line_color, None);
            dot_fg.set_anti_alias(true);
            canvas.draw_circle(*p, dot_size, &dot_fg);

            if show_values {
                let value_text = format!("{}", items[i].value);
                let value_params = TextRenderParams {
                    text: &value_text,
                    font_family: "Google Sans",
                    font_size: 15.0,
                    font_weight: 700,
                    color: val_color,
                    text_align: skia_safe::textlayout::TextAlign::Center,
                    ..Default::default()
                };
                render_cached_paragraph_or_create(
                    canvas,
                    Point::new(p.x - 40.0, p.y - 28.0),
                    &format!("lval_{}", i),
                    &value_params,
                    font_registry,
                    80.0,
                    paragraph_cache,
                );
            }
        }
    }

    canvas.restore();

    // 4. X-axis category labels below
    if show_labels {
        for (i, p) in points.iter().enumerate() {
            let label_params = TextRenderParams {
                text: &items[i].label,
                font_family: "Google Sans",
                font_size: 15.0,
                font_weight: 600,
                color: text_color,
                text_align: skia_safe::textlayout::TextAlign::Center,
                ..Default::default()
            };
            let label_origin = Point::new(p.x - step_x * 0.75, chart_bottom + 10.0);
            render_cached_paragraph_or_create(
                canvas,
                label_origin,
                &format!("llbl_{}", i),
                &label_params,
                font_registry,
                step_x * 1.5,
                paragraph_cache,
            );
        }
    }
}

// ==========================================
// 3. DONUT / PIE CHART
// ==========================================
fn render_donut_chart(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let items = evaluate_chart_data(attrs, active_state.local_time);
    if items.is_empty() {
        return;
    }

    let total: f64 = items.iter().map(|it| it.value).sum();
    if total <= 0.0 {
        return;
    }

    let delay = chart_seconds(attrs, "delay", 0.0);
    let anim_duration = chart_seconds(attrs, "drawDuration", 2.0);
    let ease = chart_easing(attrs, "easeOutCubic");
    let anim_progress = if anim_duration > 0.0 {
        ((active_state.local_time - delay) / anim_duration).clamp(0.0, 1.0)
    } else if active_state.local_time >= delay {
        1.0
    } else {
        0.0
    };
    let eased = ease.evaluate(anim_progress as f32);

    let cx = rect.left() + rect.width() * 0.5;
    let cy = rect.top() + rect.height() * 0.5;
    let outer_r = (rect.width().min(rect.height()) * 0.42).max(20.0);
    let inner_r = attrs
        .get("innerRadius")
        .and_then(|v| v.as_f64())
        .map(|r| r as f32)
        .unwrap_or(outer_r * 0.65);

    let stroke_thickness = (outer_r - inner_r).max(4.0);
    let mid_r = inner_r + stroke_thickness * 0.5;

    let max_sweep = 360.0 * eased;
    let mut start_angle = -90.0f32; // 12 o'clock

    let palette = [
        Color4f::new(0.22, 0.74, 0.97, 1.0),
        Color4f::new(0.51, 0.55, 0.97, 1.0),
        Color4f::new(0.75, 0.52, 0.99, 1.0),
        Color4f::new(0.96, 0.45, 0.71, 1.0),
        Color4f::new(0.06, 0.73, 0.51, 1.0),
    ];

    let oval = Rect::from_xywh(cx - mid_r, cy - mid_r, mid_r * 2.0, mid_r * 2.0);

    for (i, item) in items.iter().enumerate() {
        let slice_sweep = ((item.value / total) as f32) * 360.0;
        let visible_sweep = (slice_sweep * eased).min(max_sweep - (start_angle + 90.0)).max(0.0);

        if visible_sweep > 0.0 {
            let slice_color = item.color.unwrap_or(palette[i % palette.len()]);

            let mut slice_paint = Paint::default();
            slice_paint.set_style(PaintStyle::Stroke);
            slice_paint.set_stroke_width(stroke_thickness - 2.0);
            slice_paint.set_color4f(slice_color, None);
            slice_paint.set_anti_alias(true);

            let mut arc_builder = PathBuilder::new();
            arc_builder.add_arc(oval, start_angle + 1.0, (visible_sweep - 2.0).max(0.1));
            let arc_path = arc_builder.detach();
            canvas.draw_path(&arc_path, &slice_paint);
        }

        start_angle += slice_sweep;
    }

    // Center metric (e.g. 100% or total)
    let center_val = format!("{}", total as i64);
    let center_params = TextRenderParams {
        text: &center_val,
        font_family: "Google Sans",
        font_size: (inner_r * 0.42).clamp(18.0, 32.0),
        font_weight: 800,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Center,
        ..Default::default()
    };
    let center_origin = Point::new(cx - inner_r, cy - inner_r * 0.3);
    render_cached_paragraph_or_create(
        canvas,
        center_origin,
        "donut_center",
        &center_params,
        font_registry,
        inner_r * 2.0,
        paragraph_cache,
    );
}

// ==========================================
// 4. KPI METRIC CARD
// ==========================================
fn render_kpi_card(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let value_str = attrs
        .get("value")
        .and_then(|v| v.as_str())
        .or_else(|| attrs.get("content").and_then(|v| v.as_str()))
        .unwrap_or("$248.5K");

    let label_str = attrs
        .get("label")
        .or_else(|| attrs.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("ANNUAL RECURRING REVENUE");

    let trend_str = attrs.get("trend").and_then(|v| v.as_str()).unwrap_or("+24.8%");
    let is_up = attrs.get("trendDirection").and_then(|v| v.as_str()).unwrap_or("up") == "up";

    let delay = chart_seconds(attrs, "delay", 0.0);
    let anim_duration = chart_seconds(attrs, "drawDuration", 1.2);
    let ease = chart_easing(attrs, "easeOutCubic");
    let anim_prog = if anim_duration > 0.0 {
        ((active_state.local_time - delay) / anim_duration).clamp(0.0, 1.0)
    } else if active_state.local_time >= delay {
        1.0
    } else {
        0.0
    };
    let eased = ease.evaluate(anim_prog as f32);

    let start_y = rect.top() + rect.height() * 0.15;

    // 1. Upper Label
    let label_params = TextRenderParams {
        text: label_str,
        font_family: "Google Sans",
        font_size: 14.0,
        font_weight: 700,
        color: Color4f::new(0.58, 0.64, 0.72, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    let label_origin = Point::new(rect.left() + 20.0, start_y);
    render_cached_paragraph_or_create(
        canvas,
        label_origin,
        "kpi_label",
        &label_params,
        font_registry,
        rect.width(),
        paragraph_cache,
    );

    // 2. Big Highlight Value
    let val_font_size = (rect.height() * 0.35).clamp(36.0, 72.0);
    let val_params = TextRenderParams {
        text: value_str,
        font_family: "Google Sans",
        font_size: val_font_size,
        font_weight: 900,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        typing_progress: Some(eased),
        ..Default::default()
    };
    let val_origin = Point::new(rect.left() + 20.0, start_y + 26.0);
    render_cached_paragraph_or_create(
        canvas,
        val_origin,
        "kpi_value",
        &val_params,
        font_registry,
        rect.width(),
        paragraph_cache,
    );

    // 3. Trend Pill Badge (e.g. +24.8% with arrow)
    let badge_y = start_y + 26.0 + val_font_size + 14.0;
    let badge_rect = Rect::from_xywh(rect.left() + 20.0, badge_y, 110.0, 32.0);

    let (badge_bg, badge_fg, arrow_str) = if is_up {
        (
            Color4f::new(0.06, 0.73, 0.51, 0.2),
            Color4f::new(0.2, 0.83, 0.6, 1.0),
            "▲ ",
        )
    } else {
        (
            Color4f::new(0.94, 0.27, 0.27, 0.2),
            Color4f::new(0.97, 0.44, 0.44, 1.0),
            "▼ ",
        )
    };

    let mut pill_paint = Paint::default();
    pill_paint.set_style(PaintStyle::Fill);
    pill_paint.set_color4f(badge_bg, None);
    pill_paint.set_anti_alias(true);
    let rrect = RRect::new_rect_xy(badge_rect, 16.0, 16.0);
    canvas.draw_rrect(rrect, &pill_paint);

    let badge_text = format!("{}{}", arrow_str, trend_str);
    let badge_params = TextRenderParams {
        text: &badge_text,
        font_family: "Google Sans",
        font_size: 13.0,
        font_weight: 700,
        color: badge_fg,
        text_align: skia_safe::textlayout::TextAlign::Center,
        ..Default::default()
    };
    let badge_origin = Point::new(rect.left() + 20.0, badge_y + 6.0);
    render_cached_paragraph_or_create(
        canvas,
        badge_origin,
        "kpi_badge",
        &badge_params,
        font_registry,
        110.0,
        paragraph_cache,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn attrs(value: serde_json::Value) -> HashMap<String, serde_json::Value> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn chart_keyframes_interpolate_by_label() {
        let attrs = attrs(json!({
            "easing": "linear",
            "keyframes": [
                {
                    "time": "0s",
                    "data": [
                        { "label": "A", "value": 0 },
                        { "label": "B", "value": 10 }
                    ]
                },
                {
                    "time": "10s",
                    "data": [
                        { "label": "A", "value": 20 },
                        { "label": "B", "value": 30 }
                    ]
                }
            ]
        }));

        let start = evaluate_chart_data(&attrs, 0.0);
        assert_eq!(start[0].value, 0.0);
        let middle = evaluate_chart_data(&attrs, 5.0);
        assert_eq!(middle[0].value, 10.0);
        assert_eq!(middle[1].value, 20.0);
        let end = evaluate_chart_data(&attrs, 99.0);
        assert_eq!(end[0].value, 20.0);
    }

    #[test]
    fn chart_timing_gradient_and_smooth_attrs_are_read() {
        let attrs = attrs(json!({
            "drawDuration": "1.25s",
            "delay": "250ms",
            "stagger": "0.05s",
            "smooth": false,
            "gradient": ["#38bdf8", "#a78bfa"]
        }));
        assert!((chart_seconds(&attrs, "drawDuration", 2.0) - 1.25).abs() < 1e-5);
        assert!((chart_seconds(&attrs, "delay", 0.0) - 0.25).abs() < 1e-5);
        assert!((chart_seconds(&attrs, "stagger", 0.08) - 0.05).abs() < 1e-5);
        assert_eq!(attrs.get("smooth").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(parse_gradient_colors(&attrs).len(), 2);
    }
}
