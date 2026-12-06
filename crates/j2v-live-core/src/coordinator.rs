use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::audio_clock::AudioClock;
use crate::loader::{load_project_for_live, parse_preview_time_selector, LoadedEngineProject};
use crate::render_pool::RenderPool;
use crate::types::{EngineCommand, EngineEvent, FrameBuffer, PreviewQuality};

enum CoordinatorMsg {
    Command(EngineCommand),
    WorkerFrame(u64, FrameBuffer),
}

/// Cloneable handle used by any UI frontend to control `EngineCoordinator`.
#[derive(Clone)]
pub struct EngineHandle {
    msg_tx: Sender<CoordinatorMsg>,
    event_rx: Arc<Mutex<Receiver<EngineEvent>>>,
}

impl EngineHandle {
    pub fn send(&self, cmd: EngineCommand) {
        let _ = self.msg_tx.send(CoordinatorMsg::Command(cmd));
    }

    pub fn drain_events(&self) -> Vec<EngineEvent> {
        let mut out = Vec::new();
        if let Ok(rx) = self.event_rx.lock() {
            while let Ok(ev) = rx.try_recv() {
                out.push(ev);
            }
        }
        out
    }
}

/// Auto-quality governor tracking EMA render latency against frame budget.
struct AutoQualityGovernor {
    requested: PreviewQuality,
    active: PreviewQuality,
    ema_ms: f32,
    over_budget_streak: u32,
    under_budget_streak: u32,
}

impl AutoQualityGovernor {
    fn new(initial: PreviewQuality) -> Self {
        let active = match initial {
            PreviewQuality::Auto => PreviewQuality::Q100,
            fixed => fixed,
        };
        Self {
            requested: initial,
            active,
            ema_ms: 0.0,
            over_budget_streak: 0,
            under_budget_streak: 0,
        }
    }

    fn set_requested(&mut self, quality: PreviewQuality) {
        self.requested = quality;
        self.over_budget_streak = 0;
        self.under_budget_streak = 0;
        self.active = match quality {
            PreviewQuality::Auto => PreviewQuality::Q100,
            fixed => fixed,
        };
    }

    fn active_quality(&self) -> PreviewQuality {
        self.active
    }

    /// Updates latency EMA and returns `Some((new_active, reason))` if Auto stepped.
    fn record_sample(
        &mut self,
        render_ms: f32,
        fps: u32,
    ) -> Option<(PreviewQuality, &'static str)> {
        if self.requested != PreviewQuality::Auto {
            return None;
        }
        let budget_ms = 1000.0 / fps.max(1) as f32;
        self.ema_ms = if self.ema_ms <= 0.0 {
            render_ms
        } else {
            self.ema_ms * 0.65 + render_ms * 0.35
        };

        if self.ema_ms > budget_ms * 1.15 {
            self.over_budget_streak += 1;
            self.under_budget_streak = 0;
            if self.over_budget_streak >= 3 {
                self.over_budget_streak = 0;
                if let Some(lower) = self.active.step_down() {
                    self.active = lower;
                    self.ema_ms = 0.0;
                    return Some((lower, "Frame render exceeded real-time budget"));
                }
            }
        } else if self.ema_ms < budget_ms * 0.40 {
            self.under_budget_streak += 1;
            self.over_budget_streak = 0;
            if self.under_budget_streak >= 24 {
                self.under_budget_streak = 0;
                if let Some(higher) = self.active.step_up() {
                    self.active = higher;
                    self.ema_ms = 0.0;
                    return Some((higher, "Headroom available, stepping quality up"));
                }
            }
        } else {
            self.over_budget_streak = 0;
            self.under_budget_streak = 0;
        }
        None
    }
}

/// Owns the coordinator thread, render pool, and 48 kHz audio clock.
pub struct EngineCoordinator {
    handle: EngineHandle,
    thread: Option<JoinHandle<()>>,
}

impl EngineCoordinator {
    pub fn spawn(wake_ui: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (msg_tx, msg_rx) = mpsc::channel::<CoordinatorMsg>();
        let (event_tx, event_rx) = mpsc::channel::<EngineEvent>();
        let handle = EngineHandle {
            msg_tx: msg_tx.clone(),
            event_rx: Arc::new(Mutex::new(event_rx)),
        };

        let thread = thread::spawn(move || {
            run_coordinator(msg_tx, msg_rx, event_tx, wake_ui);
        });

        Self {
            handle,
            thread: Some(thread),
        }
    }

    pub fn handle(&self) -> EngineHandle {
        self.handle.clone()
    }
}

impl Drop for EngineCoordinator {
    fn drop(&mut self) {
        self.handle.send(EngineCommand::Shutdown);
        if let Some(jh) = self.thread.take() {
            let _ = jh.join();
        }
    }
}

fn run_coordinator(
    msg_tx: Sender<CoordinatorMsg>,
    msg_rx: Receiver<CoordinatorMsg>,
    event_tx: Sender<EngineEvent>,
    wake_ui: Arc<dyn Fn() + Send + Sync>,
) {
    let render_pool = RenderPool::new_with_gen(Arc::new(move |gen, buf, _is_urgent| {
        let _ = msg_tx.send(CoordinatorMsg::WorkerFrame(gen, buf));
    }));

    let mut loaded: Option<Arc<LoadedEngineProject>> = None;
    let mut project_gen: u64 = 0;
    let mut clock: Option<AudioClock> = None;
    let mut governor = AutoQualityGovernor::new(PreviewQuality::Auto);
    let mut current_frame: u64 = 0;
    let mut last_requested_frame: Option<(u64, u8)> = None;
    let mut last_displayed_frame: Option<(u64, u8)> = None;
    let mut last_playing = false;
    let mut volume: f32 = 1.0;
    let mut muted = false;

    let emit = |ev: EngineEvent| {
        let _ = event_tx.send(ev);
        wake_ui();
    };

    loop {
        let is_playing = clock.as_ref().is_some_and(|c| c.is_playing());
        let first_msg = if is_playing {
            match msg_rx.recv_timeout(Duration::from_millis(6)) {
                Ok(m) => Some(m),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match msg_rx.recv() {
                Ok(m) => Some(m),
                Err(_) => break,
            }
        };

        let mut pending_cmds = Vec::new();
        let mut should_shutdown = false;
        for msg in first_msg.into_iter().chain(msg_rx.try_iter()) {
            match msg {
                CoordinatorMsg::Command(EngineCommand::Shutdown) => {
                    should_shutdown = true;
                    break;
                }
                CoordinatorMsg::Command(cmd) => pending_cmds.push(cmd),
                CoordinatorMsg::WorkerFrame(msg_gen, buf) => {
                    if msg_gen != project_gen {
                        continue;
                    }
                    let buf_pct = buf.quality_used.pct();
                    if let Some(ref proj) = loaded {
                        if buf.quality_used == governor.active_quality() {
                            if let Some((new_q, reason)) =
                                governor.record_sample(buf.render_ms, proj.summary.fps)
                            {
                                render_pool.clear_prefetch();
                                emit(EngineEvent::QualityAdapted {
                                    requested: governor.requested,
                                    active: new_q,
                                    reason,
                                });
                            }
                        }
                    }

                    // Only emit frames that belong to the playhead (never future
                    // prefetch frames and never out-of-order older frames).
                    let should_display = if last_playing {
                        buf.frame_index <= current_frame
                            && last_displayed_frame.is_none_or(|(prev_f, prev_pct)| {
                                buf.frame_index > prev_f
                                    || (buf.frame_index == prev_f && buf_pct != prev_pct)
                            })
                    } else {
                        buf.frame_index == current_frame
                            && last_displayed_frame
                                .is_none_or(|(prev_f, prev_pct)| prev_f != buf.frame_index || prev_pct != buf_pct)
                    };

                    if should_display {
                        last_displayed_frame = Some((buf.frame_index, buf_pct));
                        emit(EngineEvent::FrameReady(buf));
                    }
                }
            }
        }
        if should_shutdown {
            break;
        }

        for command in pending_cmds {
            match command {
                EngineCommand::Shutdown => unreachable!(),
                EngineCommand::LoadProject {
                    path,
                    initial_time,
                    initial_quality,
                } => {
                    if let Some(q) = initial_quality {
                        governor.set_requested(q);
                    }
                    match load_project_for_live(&path) {
                        Ok(proj) => {
                            let proj = Arc::new(proj);
                            let start_secs = match initial_time.as_deref() {
                                Some(t) => parse_preview_time_selector(t, &proj.resolved)
                                    .unwrap_or(0.0),
                                None => 0.0,
                            };

                            let new_clock = AudioClock::new(
                                Arc::clone(&proj.audio_pcm),
                                proj.summary.total_duration,
                                muted,
                            );
                            new_clock.set_volume(volume);
                            new_clock.seek_seconds(start_secs);
                            if let Some(ref warn) = new_clock.device_warning {
                                emit(EngineEvent::AudioDeviceWarning(warn.clone()));
                            }

                            current_frame = time_to_frame(
                                start_secs,
                                proj.summary.fps,
                                proj.summary.total_frames,
                            );
                            last_requested_frame = None;
                            last_displayed_frame = None;
                            last_playing = false;

                            project_gen = render_pool.set_project_returning_gen(Arc::clone(&proj));
                            emit(EngineEvent::ProjectLoaded(proj.summary.clone()));
                            emit(EngineEvent::PlaybackStateChanged {
                                playing: false,
                                time: start_secs,
                                frame: current_frame,
                            });

                            request_current_frame(
                                &render_pool,
                                &proj,
                                current_frame,
                                governor.active_quality(),
                                &emit,
                                &mut last_requested_frame,
                                &mut last_displayed_frame,
                            );

                            clock = Some(new_clock);
                            loaded = Some(proj);
                        }
                        Err(err) => {
                            emit(EngineEvent::LoadFailed(err.to_string()));
                        }
                    }
                }
                EngineCommand::SeekSeconds(secs) => {
                    if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
                        let clamped = secs.clamp(0.0, proj.summary.total_duration.max(0.0));
                        clk.seek_seconds(clamped);
                        current_frame = time_to_frame(
                            clamped,
                            proj.summary.fps,
                            proj.summary.total_frames,
                        );
                        last_requested_frame = None;
                        last_displayed_frame = None;
                        render_pool.clear_prefetch();
                        emit(EngineEvent::PlaybackStateChanged {
                            playing: clk.is_playing(),
                            time: clamped,
                            frame: current_frame,
                        });
                        request_current_frame(
                            &render_pool,
                            proj,
                            current_frame,
                            governor.active_quality(),
                            &emit,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                        );
                    }
                }
                EngineCommand::SeekFrame(frame) => {
                    if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
                        let clamped_frame =
                            frame.min(proj.summary.total_frames.saturating_sub(1));
                        let secs = clamped_frame as f64 / proj.summary.fps.max(1) as f64;
                        clk.seek_seconds(secs);
                        current_frame = clamped_frame;
                        last_requested_frame = None;
                        last_displayed_frame = None;
                        render_pool.clear_prefetch();
                        emit(EngineEvent::PlaybackStateChanged {
                            playing: clk.is_playing(),
                            time: secs,
                            frame: current_frame,
                        });
                        request_current_frame(
                            &render_pool,
                            proj,
                            current_frame,
                            governor.active_quality(),
                            &emit,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                        );
                    }
                }
                EngineCommand::StepFrames(delta) => {
                    if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
                        clk.set_playing(false);
                        last_playing = false;
                        let max_idx = proj.summary.total_frames.saturating_sub(1) as i64;
                        let next = (current_frame as i64 + delta).clamp(0, max_idx) as u64;
                        let secs = next as f64 / proj.summary.fps.max(1) as f64;
                        clk.seek_seconds(secs);
                        current_frame = next;
                        last_requested_frame = None;
                        last_displayed_frame = None;
                        render_pool.clear_prefetch();
                        emit(EngineEvent::PlaybackStateChanged {
                            playing: false,
                            time: secs,
                            frame: current_frame,
                        });
                        request_current_frame(
                            &render_pool,
                            proj,
                            current_frame,
                            governor.active_quality(),
                            &emit,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                        );
                    }
                }
                EngineCommand::SetPlaying(playing) => {
                    if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
                        apply_playing_state(
                            playing,
                            proj,
                            clk,
                            &render_pool,
                            &governor,
                            &mut current_frame,
                            &mut last_playing,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                            &emit,
                        );
                    }
                }
                EngineCommand::TogglePlayPause => {
                    if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
                        let next = !clk.is_playing();
                        apply_playing_state(
                            next,
                            proj,
                            clk,
                            &render_pool,
                            &governor,
                            &mut current_frame,
                            &mut last_playing,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                            &emit,
                        );
                    }
                }
                EngineCommand::SetQuality(quality) => {
                    governor.set_requested(quality);
                    render_pool.clear_prefetch();
                    if let Some(ref proj) = loaded {
                        last_requested_frame = None;
                        last_displayed_frame = None;
                        request_current_frame(
                            &render_pool,
                            proj,
                            current_frame,
                            governor.active_quality(),
                            &emit,
                            &mut last_requested_frame,
                            &mut last_displayed_frame,
                        );
                    }
                }
                EngineCommand::SetVolume(v) => {
                    volume = v.clamp(0.0, 1.0);
                    if let Some(ref clk) = clock {
                        clk.set_volume(volume);
                    }
                }
                EngineCommand::SetMuted(m) => {
                    muted = m;
                    if let Some(ref clk) = clock {
                        clk.set_muted(muted);
                    }
                }
            }
        }

        // Advance video frames synchronized to the 48 kHz audio clock.
        if let (Some(ref proj), Some(ref clk)) = (&loaded, &clock) {
            let now_playing = clk.is_playing();
            let now_t = clk.current_time_secs();
            let target_frame =
                time_to_frame(now_t, proj.summary.fps, proj.summary.total_frames);
            let active_q = governor.active_quality();
            let active_pct = active_q.pct();

            if now_playing && last_requested_frame != Some((target_frame, active_pct)) {
                current_frame = target_frame;
                emit(EngineEvent::PlaybackStateChanged {
                    playing: true,
                    time: now_t,
                    frame: current_frame,
                });
                let cache_hit = request_current_frame(
                    &render_pool,
                    proj,
                    current_frame,
                    active_q,
                    &emit,
                    &mut last_requested_frame,
                    &mut last_displayed_frame,
                );
                // Keep lookahead tight when workers are catching up so urgent
                // current-frame work is never starved by future prefetch jobs.
                let lookahead = if cache_hit { 6 } else { 2 };
                render_pool.schedule_prefetch(
                    current_frame + 1,
                    proj.summary.total_frames,
                    proj.summary.fps,
                    active_q,
                    lookahead,
                );
            } else if last_playing && !now_playing {
                last_playing = false;
                render_pool.clear_prefetch();
                current_frame = target_frame;
                emit(EngineEvent::PlaybackStateChanged {
                    playing: false,
                    time: now_t,
                    frame: current_frame,
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_playing_state(
    playing: bool,
    proj: &LoadedEngineProject,
    clk: &AudioClock,
    render_pool: &RenderPool,
    governor: &AutoQualityGovernor,
    current_frame: &mut u64,
    last_playing: &mut bool,
    last_requested_frame: &mut Option<(u64, u8)>,
    last_displayed_frame: &mut Option<(u64, u8)>,
    emit: &impl Fn(EngineEvent),
) {
    if playing && *current_frame >= proj.summary.total_frames.saturating_sub(1) {
        clk.seek_seconds(0.0);
        *current_frame = 0;
        *last_requested_frame = None;
        *last_displayed_frame = None;
    }
    clk.set_playing(playing);
    *last_playing = playing;
    let secs = clk.current_time_secs();
    emit(EngineEvent::PlaybackStateChanged {
        playing,
        time: secs,
        frame: *current_frame,
    });
    if playing {
        let active_q = governor.active_quality();
        request_current_frame(
            render_pool,
            proj,
            *current_frame,
            active_q,
            emit,
            last_requested_frame,
            last_displayed_frame,
        );
        render_pool.schedule_prefetch(
            *current_frame + 1,
            proj.summary.total_frames,
            proj.summary.fps,
            active_q,
            6,
        );
    } else {
        render_pool.clear_prefetch();
    }
}

fn time_to_frame(seconds: f64, fps: u32, total_frames: u64) -> u64 {
    let f = (seconds.max(0.0) * fps.max(1) as f64).floor() as u64;
    f.min(total_frames.saturating_sub(1))
}

fn request_current_frame(
    render_pool: &RenderPool,
    proj: &LoadedEngineProject,
    frame_index: u64,
    quality: PreviewQuality,
    emit: &impl Fn(EngineEvent),
    last_requested_frame: &mut Option<(u64, u8)>,
    last_displayed_frame: &mut Option<(u64, u8)>,
) -> bool {
    let pct = quality.pct();
    *last_requested_frame = Some((frame_index, pct));
    let ts = frame_index as f64 / proj.summary.fps.max(1) as f64;
    if let Some(hit) = render_pool.request_frame(frame_index, ts, quality) {
        if *last_displayed_frame != Some((hit.frame_index, pct)) {
            *last_displayed_frame = Some((hit.frame_index, pct));
            emit(EngineEvent::FrameReady(hit));
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_quality_governor_steps_down_and_up() {
        let mut gov = AutoQualityGovernor::new(PreviewQuality::Auto);
        assert_eq!(gov.active_quality(), PreviewQuality::Q100);

        // 30fps budget is 33.3ms; 50ms exceeds 1.15x budget.
        assert!(gov.record_sample(50.0, 30).is_none());
        assert!(gov.record_sample(50.0, 30).is_none());
        let stepped = gov.record_sample(50.0, 30);
        assert_eq!(stepped.map(|(q, _)| q), Some(PreviewQuality::Q75));

        // 24 consecutive fast samples (5ms < 0.40 * 33.3ms) recover back to Q100.
        let mut recovered = None;
        for _ in 0..24 {
            if let Some((q, _)) = gov.record_sample(5.0, 30) {
                recovered = Some(q);
            }
        }
        assert_eq!(recovered, Some(PreviewQuality::Q100));
    }
}
