use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeUnit {
    Seconds,
    Minutes,
    Frames,
    Milliseconds,
}

impl TimeUnit {
    pub fn to_seconds(self, value: f64, fps: u32) -> f64 {
        match self {
            TimeUnit::Seconds => value,
            TimeUnit::Minutes => value * 60.0,
            TimeUnit::Frames => value / (fps as f64),
            TimeUnit::Milliseconds => value / 1000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeAnchor {
    Start,
    End,
    Percent(f64), // 0.0 to 1.0 (e.g. 0.5 for 50%)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeValue {
    Absolute {
        value: f64,
        unit: TimeUnit,
    },
    Relative {
        reference_id: String,
        anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DurationValue {
    Value(TimeValue),
    Until {
        target_id: String,
        target_anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
        min_duration: Option<TimeValue>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedNode {
    pub id: Option<String>,
    pub tag: String,
    pub resolved_start: f64, // In seconds relative to scene start
    pub resolved_end: f64,   // In seconds relative to scene start
    pub node: j2v_types::Node,
    pub children: Vec<ResolvedNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedScene {
    pub id: String,
    pub start_time: f64, // Global seconds from video start
    pub duration: f64,   // Scene duration in seconds
    pub background: Option<String>,
    pub transition_in: Option<j2v_types::TransitionPreset>,
    pub transition_out: Option<j2v_types::TransitionPreset>,
    pub nodes: Vec<ResolvedNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedProject {
    pub total_duration: f64, // Total video duration in seconds
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub scenes: Vec<ResolvedScene>,
}
