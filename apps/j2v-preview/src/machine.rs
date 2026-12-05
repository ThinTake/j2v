use j2v_live_core::ProjectSummary;
use rune::machine::{Attempt, Effects, Seq};

/// Project loading lifecycle fenced with `Attempt` so stale loads never overwrite newer ones.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadState {
    Idle,
    Loading { attempt: Attempt, label: String },
    Ready(ProjectSummary),
    Failed { message: String },
}

#[derive(Debug, Clone)]
pub enum LoadEvent {
    Start { label: String },
    Succeeded { attempt: Attempt, summary: ProjectSummary },
    Failed { attempt: Attempt, message: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoadEffect {
    DispatchLoad { attempt: Attempt },
}

pub fn step_load(seq: &mut Seq, state: &mut LoadState, event: LoadEvent) -> Effects<LoadEffect> {
    match event {
        LoadEvent::Start { label } => {
            let attempt = seq.next();
            *state = LoadState::Loading { attempt, label };
            Effects::one(LoadEffect::DispatchLoad { attempt })
        }
        LoadEvent::Succeeded { attempt, summary } => {
            if matches!(state, LoadState::Loading { attempt: cur, .. } if *cur == attempt) {
                *state = LoadState::Ready(summary);
            }
            Effects::none()
        }
        LoadEvent::Failed { attempt, message } => {
            if matches!(state, LoadState::Loading { attempt: cur, .. } if *cur == attempt) {
                *state = LoadState::Failed { message };
            }
            Effects::none()
        }
    }
}

/// Scrubbing interaction state: remembers whether playback was active before drag began.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ScrubState {
    #[default]
    Idle,
    Dragging { was_playing: bool, target_time: f64 },
}

#[derive(Debug, Clone, Copy)]
pub enum ScrubEvent {
    Update {
        time: f64,
        done: bool,
        currently_playing: bool,
    },
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrubEffect {
    PauseForScrub,
    SeekSeconds(f64),
    ResumeAfterScrub,
}

pub fn step_scrub(state: &mut ScrubState, event: ScrubEvent) -> Effects<ScrubEffect> {
    match (*state, event) {
        (ScrubState::Idle, ScrubEvent::Update { time, done: false, currently_playing }) => {
            *state = ScrubState::Dragging {
                was_playing: currently_playing,
                target_time: time,
            };
            if currently_playing {
                Effects::two(ScrubEffect::PauseForScrub, ScrubEffect::SeekSeconds(time))
            } else {
                Effects::one(ScrubEffect::SeekSeconds(time))
            }
        }
        (ScrubState::Idle, ScrubEvent::Update { time, done: true, .. }) => {
            Effects::one(ScrubEffect::SeekSeconds(time))
        }
        (ScrubState::Dragging { was_playing, .. }, ScrubEvent::Update { time, done: false, .. }) => {
            *state = ScrubState::Dragging {
                was_playing,
                target_time: time,
            };
            Effects::one(ScrubEffect::SeekSeconds(time))
        }
        (ScrubState::Dragging { was_playing, .. }, ScrubEvent::Update { time, done: true, .. }) => {
            *state = ScrubState::Idle;
            if was_playing {
                Effects::two(ScrubEffect::SeekSeconds(time), ScrubEffect::ResumeAfterScrub)
            } else {
                Effects::one(ScrubEffect::SeekSeconds(time))
            }
        }
        (ScrubState::Dragging { was_playing, .. }, ScrubEvent::Cancel) => {
            *state = ScrubState::Idle;
            if was_playing {
                Effects::one(ScrubEffect::ResumeAfterScrub)
            } else {
                Effects::none()
            }
        }
        (ScrubState::Idle, ScrubEvent::Cancel) => Effects::none(),
    }
}
