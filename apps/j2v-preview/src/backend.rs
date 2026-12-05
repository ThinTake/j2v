use j2v_live_core::{EngineCommand, EngineCoordinator, EngineEvent, EngineHandle};

/// Abstracts live engine execution vs. hermetic in-memory fixtures for headless `--snap` and tests.
pub enum PreviewService {
    Unbound,
    Live {
        _coordinator: EngineCoordinator,
        handle: EngineHandle,
    },
    Fixture {
        recorded: Vec<EngineCommand>,
        queued_events: Vec<EngineEvent>,
    },
}

impl PreviewService {
    pub fn send(&mut self, cmd: EngineCommand) {
        match self {
            PreviewService::Unbound => {}
            PreviewService::Live { handle, .. } => handle.send(cmd),
            PreviewService::Fixture { recorded, .. } => recorded.push(cmd),
        }
    }

    pub fn drain_events(&mut self) -> Vec<EngineEvent> {
        match self {
            PreviewService::Unbound => Vec::new(),
            PreviewService::Live { handle, .. } => handle.drain_events(),
            PreviewService::Fixture { queued_events, .. } => std::mem::take(queued_events),
        }
    }

    #[cfg(test)]
    pub fn recorded_commands(&self) -> &[EngineCommand] {
        match self {
            PreviewService::Fixture { recorded, .. } => recorded,
            _ => &[],
        }
    }
}
