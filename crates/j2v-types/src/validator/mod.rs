pub mod choreography;
pub mod fuzzy;
pub mod issue;
pub mod nodes;
pub mod pointer;
pub mod structural;
pub mod style;
pub mod timeline_refs;

pub use issue::{format_node_label, ValidationError, ValidationReport, ValidationSeverity, ValidationSummary};
pub use pointer::JsonPointer;
pub use structural::validate_project_structure;
pub use fuzzy::{
    KNOWN_ANIMATION_PRESETS, KNOWN_CSS_PROPERTIES, KNOWN_EASINGS, KNOWN_TAGS,
    KNOWN_TRANSITION_PRESETS,
};

use std::path::Path;
use serde_json::Value;
use crate::ProjectParseError;

/// Validates an in-memory JSON Value representing a J2V video project.
pub fn validate_project_value(root: &Value) -> ValidationReport {
    validate_project_structure(root)
}

/// Reads and validates a J2V video project file from disk.
pub fn validate_project_file(path: impl AsRef<Path>) -> Result<ValidationReport, ProjectParseError> {
    let raw = std::fs::read_to_string(path)?;
    let val: Value = serde_json::from_str(&raw)?;
    Ok(validate_project_value(&val))
}
