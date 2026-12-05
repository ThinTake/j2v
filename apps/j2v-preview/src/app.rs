use std::path::PathBuf;

use j2v_live_core::{
    EngineCommand, EngineCoordinator, EngineEvent, PreviewQuality, ProjectSummary,
};
use rune::{Key, KeyEvent, MediaKey, Pixels, Tx, Waker};
use rune::machine::{Attempt, Seq};

use crate::backend::PreviewService;
use crate::machine::{
    step_load, step_scrub, LoadEffect, LoadEvent, LoadState, ScrubEffect, ScrubEvent, ScrubState,
};

#[derive(Debug, Clone, Default)]
pub struct LaunchConfig {
    pub project_path: Option<PathBuf>,
    pub initial_time: Option<String>,
    pub initial_quality: PreviewQuality,
    pub initial_muted: bool,
}

pub struct PreviewApp {
    pub launch: LaunchConfig,
    pub service: PreviewService,
    pub pixels: Pixels,
    pub seq: Seq,
    pub active_load_attempt: Option<Attempt>,
    pub load_state: LoadState,
    pub scrub_state: ScrubState,
    pub playing: bool,
    pub current_time: f64,
    pub current_frame: u64,
    pub requested_quality: PreviewQuality,
    pub active_quality: PreviewQuality,
    pub last_render_ms: f32,
    pub frame_size: (u32, u32),
    pub volume: f32,
    pub muted: bool,
    pub warning: Option<String>,
}

impl PreviewApp {
    pub fn from_launch(launch: LaunchConfig) -> Self {
        let initial_quality = launch.initial_quality;
        let initial_muted = launch.initial_muted;
        let active_quality = match initial_quality {
            PreviewQuality::Auto => PreviewQuality::Q100,
            fixed => fixed,
        };
        Self {
            launch,
            service: PreviewService::Unbound,
            pixels: Pixels::new(),
            seq: Seq::default(),
            active_load_attempt: None,
            load_state: LoadState::Idle,
            scrub_state: ScrubState::Idle,
            playing: false,
            current_time: 0.0,
            current_frame: 0,
            requested_quality: initial_quality,
            active_quality,
            last_render_ms: 0.0,
            frame_size: (1920, 1080),
            volume: 1.0,
            muted: initial_muted,
            warning: None,
        }
    }

    pub fn summary(&self) -> Option<&ProjectSummary> {
        match &self.load_state {
            LoadState::Ready(s) => Some(s),
            _ => None,
        }
    }

    pub fn start_load(&mut self, path: PathBuf) {
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("project.json")
            .to_string();
        let effects = step_load(&mut self.seq, &mut self.load_state, LoadEvent::Start { label });
        for eff in effects {
            let LoadEffect::DispatchLoad { attempt } = eff;
            self.active_load_attempt = Some(attempt);
            self.service.send(EngineCommand::LoadProject {
                path: path.clone(),
                initial_time: self.launch.initial_time.clone(),
                initial_quality: Some(self.requested_quality),
            });
            self.service.send(EngineCommand::SetMuted(self.muted));
            self.service.send(EngineCommand::SetVolume(self.volume));
        }
    }

    pub fn toggle_play_pause(&mut self) {
        if self.summary().is_none() {
            return;
        }
        self.playing = !self.playing;
        self.service.send(EngineCommand::TogglePlayPause);
    }

    pub fn step_frames(&mut self, delta: i64) {
        let Some(summary) = self.summary().cloned() else {
            return;
        };
        self.playing = false;
        let max_idx = summary.total_frames.saturating_sub(1) as i64;
        let next = (self.current_frame as i64 + delta).clamp(0, max_idx) as u64;
        self.current_frame = next;
        self.current_time = next as f64 / summary.fps.max(1) as f64;
        self.service.send(EngineCommand::StepFrames(delta));
    }

    pub fn scrub_to(&mut self, time: f64, done: bool) {
        let Some(summary) = self.summary().cloned() else {
            return;
        };
        let clamped = time.clamp(0.0, summary.total_duration.max(0.0));
        let currently_playing = self.playing;
        let effects = step_scrub(
            &mut self.scrub_state,
            ScrubEvent::Update {
                time: clamped,
                done,
                currently_playing,
            },
        );
        for eff in effects {
            match eff {
                ScrubEffect::PauseForScrub => {
                    self.playing = false;
                    self.service.send(EngineCommand::SetPlaying(false));
                }
                ScrubEffect::SeekSeconds(t) => {
                    self.current_time = t;
                    self.current_frame = ((t * summary.fps.max(1) as f64).floor() as u64)
                        .min(summary.total_frames.saturating_sub(1));
                    self.service.send(EngineCommand::SeekSeconds(t));
                }
                ScrubEffect::ResumeAfterScrub => {
                    self.playing = true;
                    self.service.send(EngineCommand::SetPlaying(true));
                }
            }
        }
    }

    pub fn cancel_scrub(&mut self) {
        let effects = step_scrub(&mut self.scrub_state, ScrubEvent::Cancel);
        for eff in effects {
            if let ScrubEffect::ResumeAfterScrub = eff {
                self.playing = true;
                self.service.send(EngineCommand::SetPlaying(true));
            }
        }
    }

    pub fn set_quality(&mut self, quality: PreviewQuality) {
        self.requested_quality = quality;
        self.active_quality = match quality {
            PreviewQuality::Auto => PreviewQuality::Q100,
            fixed => fixed,
        };
        self.service.send(EngineCommand::SetQuality(quality));
    }

    pub fn set_volume(&mut self, vol: f32) {
        let clamped = vol.clamp(0.0, 1.0);
        self.volume = clamped;
        if clamped > 0.0 && self.muted {
            self.muted = false;
            self.service.send(EngineCommand::SetMuted(false));
        }
        self.service.send(EngineCommand::SetVolume(clamped));
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.service.send(EngineCommand::SetMuted(self.muted));
    }

    pub fn apply_engine_event(&mut self, ev: EngineEvent) -> bool {
        match ev {
            EngineEvent::ProjectLoaded(summary) => {
                if let Some(attempt) = self.active_load_attempt {
                    let _ = step_load(
                        &mut self.seq,
                        &mut self.load_state,
                        LoadEvent::Succeeded {
                            attempt,
                            summary: summary.clone(),
                        },
                    );
                } else {
                    self.load_state = LoadState::Ready(summary.clone());
                }
                self.frame_size = (summary.width.max(2), summary.height.max(2));
                true
            }
            EngineEvent::LoadFailed(message) => {
                if let Some(attempt) = self.active_load_attempt {
                    let _ = step_load(
                        &mut self.seq,
                        &mut self.load_state,
                        LoadEvent::Failed { attempt, message },
                    );
                } else {
                    self.load_state = LoadState::Failed { message };
                }
                self.playing = false;
                true
            }
            EngineEvent::FrameReady(fb) => {
                self.frame_size = (fb.width.max(2), fb.height.max(2));
                self.active_quality = fb.quality_used;
                self.last_render_ms = fb.render_ms;
                self.pixels.set_shared(fb.width, fb.height, fb.rgba);
                true
            }
            EngineEvent::PlaybackStateChanged {
                playing,
                time,
                frame,
            } => {
                let changed = self.playing != playing
                    || self.current_frame != frame
                    || (self.current_time - time).abs() > 1e-4;
                self.playing = playing;
                if matches!(self.scrub_state, ScrubState::Idle) {
                    self.current_time = time;
                    self.current_frame = frame;
                }
                changed
            }
            EngineEvent::QualityAdapted { active, .. } => {
                let changed = self.active_quality != active;
                self.active_quality = active;
                changed
            }
            EngineEvent::AudioDeviceWarning(w) => {
                self.warning = Some(w);
                true
            }
        }
    }
}

pub fn setup(app: &mut PreviewApp, waker: Waker) {
    if !matches!(app.service, PreviewService::Unbound) {
        return;
    }
    let coordinator = EngineCoordinator::spawn(waker);
    let handle = coordinator.handle();
    app.service = PreviewService::Live {
        _coordinator: coordinator,
        handle,
    };
    let path = app
        .launch
        .project_path
        .clone()
        .unwrap_or_else(|| PathBuf::from("project.json"));
    app.start_load(path);
}

pub fn poll(app: &mut PreviewApp, _now: f64, _tx: &mut Tx) -> bool {
    let events = app.service.drain_events();
    let mut changed = false;
    for ev in events {
        if app.apply_engine_event(ev) {
            changed = true;
        }
    }
    changed
}

pub fn on_key(app: &mut PreviewApp, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let step = if event.mods.shift { 10 } else { 1 };
    match &event.key {
        Key::Text(t) if t == " " => app.toggle_play_pause(),
        Key::Media(MediaKey::PlayPause) => app.toggle_play_pause(),
        Key::Media(MediaKey::Play) => {
            if !app.playing {
                app.toggle_play_pause();
            }
        }
        Key::Media(MediaKey::Pause | MediaKey::Stop) => {
            if app.playing {
                app.toggle_play_pause();
            }
        }
        Key::Left => app.step_frames(-step),
        Key::Right => app.step_frames(step),
        Key::Text(t) if t.eq_ignore_ascii_case("m") => app.toggle_mute(),
        Key::Text(t) if t == "0" => app.set_quality(PreviewQuality::Auto),
        Key::Text(t) if t == "1" => app.set_quality(PreviewQuality::Q25),
        Key::Text(t) if t == "2" => app.set_quality(PreviewQuality::Q50),
        Key::Text(t) if t == "3" => app.set_quality(PreviewQuality::Q75),
        Key::Text(t) if t == "4" => app.set_quality(PreviewQuality::Q100),
        _ => return false,
    }
    true
}
