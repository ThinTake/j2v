use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationError {
    /// RFC 6901 / RFC 6902 JSON Pointer path (e.g., "/scenes/0/nodes/1/attrs/src")
    pub path: String,
    /// Detailed human-readable error description
    pub message: String,
    /// Severity of the issue (error blocks rendering, warning is informational)
    pub severity: ValidationSeverity,
    /// Actionable recommendation explaining how to fix the problem
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// Scene id, if the issue is inside a scene
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// 0-based scene index
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_index: Option<usize>,
    /// Node id, if the issue is inside a node and the node has an id
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    /// Node tag (e.g., "video", "h1")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationSummary {
    pub title: String,
    pub scenes: usize,
    pub resolution: String,
    pub fps: u32,
    pub audio_tracks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub success: bool,
    pub summary: ValidationSummary,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<ValidationError>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<ValidationError>,
}

impl ValidationReport {
    pub fn new(summary: ValidationSummary, issues: Vec<ValidationError>) -> Self {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        for issue in issues {
            match issue.severity {
                ValidationSeverity::Error => errors.push(issue),
                ValidationSeverity::Warning => warnings.push(issue),
            }
        }

        Self {
            success: errors.is_empty(),
            summary,
            errors,
            warnings,
        }
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    pub fn total_issues(&self) -> usize {
        self.errors.len() + self.warnings.len()
    }
}
