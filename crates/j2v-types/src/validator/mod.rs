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

/// Reads and validates a J2V video project file from disk, inlining
/// external scene references (`$ref`/`src`) best-effort so errors inside
/// referenced scene files are reported with their origin `file`.
pub fn validate_project_file(path: impl AsRef<Path>) -> Result<ValidationReport, ProjectParseError> {
    let path = path.as_ref();
    let raw = std::fs::read_to_string(path)?;
    let val: Value = serde_json::from_str(&raw)?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let main_file = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());
    let bundled = crate::bundle_project_value_with_provenance(&val, base_dir);
    let mut report = crate::validate_project_value_with_sources(
        &bundled.value,
        &bundled.scene_sources,
        main_file.as_deref(),
    );
    // Merge non-fatal bundle failures (missing/invalid `$ref` files) so
    // one bad reference never hides errors in the other scenes.
    for issue in bundled.issues {
        let mut issue = issue;
        if issue.file.is_none() {
            issue.file = main_file.clone();
        }
        report.errors.push(issue);
        report.success = false;
    }
    Ok(report)
}
