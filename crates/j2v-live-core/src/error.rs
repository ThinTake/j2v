use thiserror::Error;

/// Structured errors returned by the headless live playback engine.
#[derive(Debug, Error)]
pub enum LiveCoreError {
    #[error("project file not found: {0}")]
    ProjectNotFound(String),

    #[error("template expansion failed: {0}")]
    Template(#[from] j2v_template::TemplateError),

    #[error("timeline resolution failed: {0}")]
    Timeline(String),

    #[error("word alignment failed: {0}")]
    Align(String),

    #[error("audio mixing failed: {0}")]
    Audio(String),

    #[error("render surface error: {0}")]
    Render(String),

    #[error("invalid time selector '{0}': {1}")]
    InvalidTimeSelector(String, String),
}
