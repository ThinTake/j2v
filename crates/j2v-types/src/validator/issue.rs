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
    /// Origin file for the issue (project file or referenced scene file,
    /// e.g. "project.json" or "scenes/intro.json"). `None` when unknown
    /// (legacy callers that don't provide file context).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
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
    #[serde(default)]
    pub errors: Vec<ValidationError>,
    #[serde(default)]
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

/// Formats a human-readable node identifier, e.g. `div#hero-card`, `'div' node`, `#hero-card`, or `"node"`.
pub fn format_node_label(tag: Option<&str>, id: Option<&str>) -> String {
    let clean_id = id.map(|s| s.trim()).filter(|s| !s.is_empty());
    let clean_tag = tag.map(|s| s.trim()).filter(|s| !s.is_empty());
    match (clean_tag, clean_id) {
        (Some(t), Some(i)) => format!("{}#{}", t, i),
        (Some(t), None) => format!("'{}' node", t),
        (None, Some(i)) => format!("#{}", i),
        (None, None) => "node".to_string(),
    }
}
