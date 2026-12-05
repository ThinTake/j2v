use j2v_live_core::PreviewQuality;
use rune::{Cx, El, SurfaceFit, col, el, row, rule, spacer, text};
use rune_kit::{Badge, BadgeVariant, ControlSize, IconButton, IconButtonVariant, SegmentedControl, Slider};

use crate::app::PreviewApp;
use crate::icons;
use crate::machine::LoadState;
use crate::theme::{METRICS, Paint};

const QUALITY_OPTIONS: [PreviewQuality; 5] = [
    PreviewQuality::Auto,
    PreviewQuality::Q25,
    PreviewQuality::Q50,
    PreviewQuality::Q75,
    PreviewQuality::Q100,
];

pub fn view(app: &PreviewApp, cx: &mut Cx<PreviewApp>) -> El {
    let p = Paint::resolve(cx.system_dark());

    col()
        .key("preview/root")
        .w_full()
        .h_full()
        .fill(p.canvas_bg)
        .child(header_bar(app, &p))
        .child(rule(1.0, p.border))
        .child(viewport(app, &p))
        .child(rule(1.0, p.border))
        .child(transport_dock(app, &p))
}

fn header_bar(app: &PreviewApp, p: &Paint<'_>) -> El {
    let title = match &app.load_state {
        LoadState::Ready(s) => s.title.clone(),
        LoadState::Loading { label, .. } => format!("Loading {label}…"),
        LoadState::Failed { .. } => "Load error".to_string(),
        LoadState::Idle => "J2V Preview".to_string(),
    };

    let meta_chip = match app.summary() {
        Some(s) => format!(
            "{}×{} · {} fps · {} ({} ms)",
            s.width,
            s.height,
            s.fps,
            app.active_quality.label(),
            format_ms(app.last_render_ms)
        ),
        None => "Waiting for project".to_string(),
    };

    let selected_idx = QUALITY_OPTIONS
        .iter()
        .position(|q| *q == app.requested_quality)
        .unwrap_or(0);
    let labels: [&str; 5] = ["Auto", "25%", "50%", "75%", "100%"];

    let quality_switch = SegmentedControl::new(&labels, Some(selected_idx))
        .label("Preview quality")
        .fit()
        .on_pick(|s: &mut PreviewApp, idx, _| {
            if let Some(q) = QUALITY_OPTIONS.get(idx).copied() {
                s.set_quality(q);
            }
        })
        .build(p.k)
        .key("header/quality");

    row()
        .key("header/bar")
        .w_full()
        .h(METRICS.header_h)
        .px(METRICS.dock_pad_x)
        .gap(METRICS.gap_md)
        .center_y()
        .fill(p.panel_bg)
        .child(
            el()
                .key("header/dot")
                .size(8.0, 8.0)
                .radius(3.2)
                .fill(p.accent),
        )
        .child(
            text(title)
                .key("header/title")
                .font(p.title)
                .color(p.ink_primary)
                .truncate(),
        )
        .child(
            Badge::new(meta_chip)
                .variant(BadgeVariant::Subtle)
                .build(p.k)
                .key("header/meta"),
        )
        .child(spacer())
        .child(quality_switch)
}

fn viewport(app: &PreviewApp, p: &Paint<'_>) -> El {
    let body = match &app.load_state {
        LoadState::Idle => status_card("No project loaded", "Pass a project JSON path to preview.", false, p),
        LoadState::Loading { label, .. } => {
            status_card(&format!("Loading {label}…"), "Resolving timeline and pre-baking frames", false, p)
        }
        LoadState::Failed { message } => status_card("Could not load project", message, true, p),
        LoadState::Ready(summary) => {
            let aspect = (summary.width.max(1) as f32) / (summary.height.max(1) as f32);
            let mut canvas = el()
                .key("viewport/canvas")
                .aspect_fit(aspect)
                .radius(METRICS.radius_sm)
                .border(1.0, p.border)
                .pixels_fit(&app.pixels, SurfaceFit::Fit);

            if summary.is_transparent {
                canvas = canvas.fill(p.checker_bg);
            }
            canvas
        }
    };

    col()
        .key("viewport/area")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(METRICS.viewport_pad)
        .center()
        .child(body)
}

fn status_card(heading: &str, detail: &str, is_error: bool, p: &Paint<'_>) -> El {
    col()
        .key("viewport/status")
        .max_w(460.0)
        .padding(METRICS.dock_pad_x)
        .gap(METRICS.gap_xs)
        .radius(METRICS.radius_md)
        .fill(p.panel_bg)
        .border(1.0, if is_error { p.danger } else { p.border })
        .child(
            text(heading)
                .font(p.title)
                .color(if is_error { p.danger } else { p.ink_primary }),
        )
        .child(text(detail).font(p.label).color(p.ink_muted))
}

fn transport_dock(app: &PreviewApp, p: &Paint<'_>) -> El {
    let (dur, total_frames, ready) = match app.summary() {
        Some(s) => (s.total_duration.max(0.01) as f32, s.total_frames.max(1), true),
        None => (1.0, 1, false),
    };

    let current_t = (app.current_time as f32).clamp(0.0, dur);
    let timecode = format!(
        "{} / {}  ·  f{}/{}",
        format_timecode(app.current_time),
        format_timecode(dur as f64),
        app.current_frame,
        total_frames.saturating_sub(1)
    );

    let scrubber = Slider::new("timeline/scrubber", current_t)
        .range(0.0..=dur)
        .label("Timeline scrubber")
        .hide_label()
        .value_text(timecode.clone())
        .control_size(ControlSize::Regular)
        .fill()
        .on_change(|s: &mut PreviewApp, val, done| s.scrub_to(val as f64, done))
        .on_cancel(|s: &mut PreviewApp| s.cancel_scrub())
        .build(p.k);

    let play_icon = if app.playing {
        &icons::PAUSE
    } else {
        &icons::PLAY
    };
    let play_label = if app.playing { "Pause" } else { "Play" };

    let prev_btn = IconButton::new(&icons::PREV_FRAME)
        .variant(IconButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .label("Previous frame")
        .help("Previous frame")
        .shortcut("Left")
        .on_press(|s: &mut PreviewApp| s.step_frames(-1))
        .build(p.k)
        .key("transport/prev-frame");

    let play_btn = IconButton::new(play_icon)
        .variant(IconButtonVariant::Submit)
        .control_size(ControlSize::Large)
        .label(play_label)
        .help(play_label)
        .shortcut("Space")
        .pressed(app.playing)
        .on_press(|s: &mut PreviewApp| s.toggle_play_pause())
        .build(p.k)
        .key("transport/play-pause");

    let next_btn = IconButton::new(&icons::NEXT_FRAME)
        .variant(IconButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .label("Next frame")
        .help("Next frame")
        .shortcut("Right")
        .on_press(|s: &mut PreviewApp| s.step_frames(1))
        .build(p.k)
        .key("transport/next-frame");

    let vol_pct = if app.muted {
        0
    } else {
        (app.volume * 100.0).round() as u32
    };
    let vol_icon = if app.muted || app.volume <= 0.001 {
        &icons::VOLUME_MUTED
    } else {
        &icons::VOLUME_ON
    };
    let mute_label = if app.muted { "Unmute audio" } else { "Mute audio" };

    let mute_btn = IconButton::new(vol_icon)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .label(mute_label)
        .help(mute_label)
        .shortcut("m")
        .pressed(app.muted)
        .on_press(|s: &mut PreviewApp| s.toggle_mute())
        .build(p.k)
        .key("audio/mute");

    let volume_slider = Slider::new("audio/volume", if app.muted { 0.0 } else { app.volume })
        .range(0.0..=1.0)
        .step(0.01)
        .label("Volume")
        .hide_label()
        .value_text(format!("{vol_pct}%"))
        .control_size(ControlSize::Small)
        .width(METRICS.volume_w)
        .on_change(|s: &mut PreviewApp, v, _done| s.set_volume(v))
        .build(p.k);

    let mut dock = col()
        .key("dock/root")
        .w_full()
        .px(METRICS.dock_pad_x)
        .py(METRICS.dock_pad_y)
        .gap(METRICS.gap_sm)
        .fill(p.panel_bg);

    if let Some(summary) = app.summary() {
        if !summary.scenes.is_empty() {
            dock = dock.child(scene_rail(summary, p));
        }
    }

    dock.child(
        row()
            .key("dock/scrubber-row")
            .w_full()
            .gap(METRICS.gap_md)
            .center_y()
            .child(el().grow(1.0).min_w(0.0).child(scrubber))
            .child(
                text(if ready { timecode } else { "--:--.-- / --:--.--".to_string() })
                    .key("dock/timecode")
                    .font(p.mono_num)
                    .color(p.ink_muted),
            ),
    )
    .child(
        row()
            .key("dock/controls-row")
            .w_full()
            .gap(METRICS.gap_sm)
            .center_y()
            .child(prev_btn)
            .child(play_btn)
            .child(next_btn)
            .child(spacer())
            .child(mute_btn)
            .child(volume_slider)
            .child(
                text(format!("{vol_pct:>3}%"))
                    .key("audio/percent")
                    .font(p.mono_num)
                    .color(p.ink_muted),
            ),
    )
}

fn scene_rail(summary: &j2v_live_core::ProjectSummary, p: &Paint<'_>) -> El {
    let total = summary.total_duration.max(0.001) as f32;
    let mut rail = row()
        .key("dock/scene-rail")
        .w_full()
        .h(6.0)
        .gap(2.0);
    for (idx, sc) in summary.scenes.iter().enumerate() {
        let weight = (sc.duration as f32 / total).max(0.02);
        let fill = if idx % 2 == 0 { p.surface_sub } else { p.border };
        rail = rail.child(
            el()
                .key(format!("scene-seg-{idx}"))
                .grow(weight)
                .h_full()
                .radius(2.0)
                .fill(fill),
        );
    }
    rail
}

fn format_timecode(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let mins = (clamped / 60.0).floor() as u64;
    let secs = clamped - (mins as f64 * 60.0);
    format!("{mins:02}:{secs:05.2}")
}

fn format_ms(ms: f32) -> String {
    if ms <= 0.0 {
        "—".to_string()
    } else {
        format!("{ms:.1}")
    }
}
