use thiserror::Error;

/// Errors raised by the sandboxed agent Rhai runtime and workspace filesystem.
#[derive(Debug, Error)]
pub enum AgentScriptError {
    #[error("invalid workspace root: {0}")]
    InvalidWorkspace(String),

    #[error("path '{0}' escapes the workspace directory")]
    PathEscape(String),

    #[error("writing '{0}' is blocked by workspace extension policy")]
    ForbiddenExtension(String),

    #[error("path '{0}' is protected inside the workspace")]
    ProtectedPath(String),

    #[error("file size ({bytes} bytes) exceeds maximum allowed ({limit} bytes) at '{path}'")]
    FileTooLarge {
        path: String,
        bytes: usize,
        limit: usize,
    },

    #[error("workspace quota exceeded: {reason}")]
    QuotaExceeded { reason: String },

    #[error("filesystem error at '{path}': {reason}")]
    Io { path: String, reason: String },

    #[error("script compile error: {0}")]
    Compile(String),

    #[error("script execution timed out after {0}ms")]
    Timeout(u64),

    #[error("script execution error: {0}")]
    Runtime(String),

    #[error("argument conversion error: {0}")]
    Json(String),
}
