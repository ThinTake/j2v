use std::path::PathBuf;
use std::sync::Arc;

/// Preview rasterization quality level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PreviewQuality {
    Q25,
    Q50,
    Q75,
    Q100,
    #[default]
    Auto,
}

impl PreviewQuality {
    /// Fixed quality steps in descending order.
    pub const FIXED_STEPS: [PreviewQuality; 4] = [
        PreviewQuality::Q100,
        PreviewQuality::Q75,
        PreviewQuality::Q50,
        PreviewQuality::Q25,
    ];

    /// Parses CLI / UI strings such as `"25"`, `"25%"`, `"0.25"`, `"auto"`.
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim().trim_end_matches('%').to_ascii_lowercase();
        match s.as_str() {
            "25" | "0.25" => Some(Self::Q25),
            "50" | "0.5" | "0.50" => Some(Self::Q50),
            "75" | "0.75" => Some(Self::Q75),
            "100" | "1" | "1.0" | "1.00" => Some(Self::Q100),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }

    /// Concrete scale factor (`0.25..=1.0`), resolving `Auto` via `auto_resolved`.
    pub fn scale_factor(self, auto_resolved: PreviewQuality) -> f32 {
        match self {
            Self::Q25 => 0.25,
            Self::Q50 => 0.50,
            Self::Q75 => 0.75,
            Self::Q100 => 1.0,
            Self::Auto => match auto_resolved {
                Self::Auto => 1.0,
                fixed => fixed.scale_factor(Self::Q100),
            },
        }
    }

    /// Percentage integer (`25`, `50`, `75`, `100`) used for cache keys.
    pub fn pct(self) -> u8 {
        match self {
            Self::Q25 => 25,
            Self::Q50 => 50,
            Self::Q75 => 75,
            Self::Q100 | Self::Auto => 100,
        }
    }

    /// Short display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Q25 => "25%",
            Self::Q50 => "50%",
            Self::Q75 => "75%",
            Self::Q100 => "100%",
            Self::Auto => "Auto",
        }
    }

    /// Steps one tier lower (`Q100 -> Q75 -> Q50 -> Q25`).
    pub fn step_down(self) -> Option<Self> {
        match self {
            Self::Q100 | Self::Auto => Some(Self::Q75),
            Self::Q75 => Some(Self::Q50),
            Self::Q50 => Some(Self::Q25),
            Self::Q25 => None,
        }
    }

    /// Steps one tier higher (`Q25 -> Q50 -> Q75 -> Q100`).
    pub fn step_up(self) -> Option<Self> {
        match self {
            Self::Q25 => Some(Self::Q50),
            Self::Q50 => Some(Self::Q75),
            Self::Q75 => Some(Self::Q100),
            Self::Q100 | Self::Auto => None,
        }
    }
}

/// Scene marker metadata for timeline scrubber rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneMarker {
    pub id: String,
    pub start_time: f64,
    pub duration: f64,
}

/// Summary of a loaded project sent to the UI once after load.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSummary {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub total_duration: f64,
    pub total_frames: u64,
    pub is_transparent: bool,
    pub has_audio: bool,
    pub scenes: Vec<SceneMarker>,
}

/// Rendered straight-alpha RGBA8 frame ready for GPU texture upload.
#[derive(Debug, Clone)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub timestamp: f64,
    pub frame_index: u64,
    pub quality_used: PreviewQuality,
    pub render_ms: f32,
    pub rgba: Arc<[u8]>,
}

/// Commands sent from any GUI frontend to `EngineCoordinator`.
#[derive(Debug, Clone)]
pub enum EngineCommand {
    LoadProject {
        path: PathBuf,
        initial_time: Option<String>,
        initial_quality: Option<PreviewQuality>,
    },
    SeekSeconds(f64),
    SeekFrame(u64),
    StepFrames(i64),
    SetPlaying(bool),
    TogglePlayPause,
    SetQuality(PreviewQuality),
    SetVolume(f32),
    SetMuted(bool),
    Shutdown,
}

/// Events emitted by `EngineCoordinator` back to the GUI frontend.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    ProjectLoaded(ProjectSummary),
    LoadFailed(String),
    FrameReady(FrameBuffer),
    PlaybackStateChanged {
        playing: bool,
        time: f64,
        frame: u64,
    },
    QualityAdapted {
        requested: PreviewQuality,
        active: PreviewQuality,
        reason: &'static str,
    },
    AudioDeviceWarning(String),
}
