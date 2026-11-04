//! Error types for the J2V node template & Rhai plugin system.
//!
//! Every error carries the JSON-pointer path of the caller node (when known)
//! and the template file that caused it, so `j2v validate` and the CLI can
//! print actionable diagnostics instead of raw Rhai engine dumps.

use thiserror::Error;

/// Alias used across the crate.
pub type TemplateResult<T> = Result<T, TemplateError>;

#[derive(Error, Debug)]
pub enum TemplateError {
    #[error("IO error reading '{path}': {reason}")]
    Io { path: String, reason: String },

    #[error("Invalid JSON in '{path}': {reason}")]
    InvalidJson { path: String, reason: String },

    #[error("Invalid template definition in '{path}': {reason}")]
    InvalidDefinition { path: String, reason: String },

    #[error("Template '{tag}' not found (referenced at {at}). Searched: {searched}")]
    NotFound {
        tag: String,
        at: String,
        searched: String,
    },

    #[error("Unknown template or node tag '<{tag}>' at {at}{}", suggestion.as_ref().map(|s| format!(". {}", s)).unwrap_or_default())]
    UnknownTag {
        tag: String,
        at: String,
        suggestion: Option<String>,
    },

    #[error("Template '<{tag}>' missing required prop '{prop}' (expected {expected}) at {at}")]
    MissingProp {
        tag: String,
        prop: String,
        expected: String,
        at: String,
    },

    #[error("Template '<{tag}>' prop '{prop}' expects {expected} but got {got} at {at}")]
    PropTypeMismatch {
        tag: String,
        prop: String,
        expected: String,
        got: String,
        at: String,
    },

    #[error("Unknown prop '{prop}' passed to template '<{tag}>' at {at}{}", suggestion.as_ref().map(|s| format!(". {}", s)).unwrap_or_default())]
    UnknownProp {
        tag: String,
        prop: String,
        at: String,
        suggestion: Option<String>,
    },

    #[error("Unknown slot '{slot}' on template '<{tag}>' (defines slots: [{defines}]) at {at}{}", suggestion.as_ref().map(|s| format!(". {}", s)).unwrap_or_default())]
    UnknownSlot {
        tag: String,
        slot: String,
        defines: String,
        at: String,
        suggestion: Option<String>,
    },

    #[error("Rhai script error in '{path}'{at}: {reason}")]
    Script {
        path: String,
        at: String,
        reason: String,
    },

    #[error("Rhai expression error at {at} (in '{path}'): {reason}")]
    Expression { path: String, at: String, reason: String },

    #[error("Template recursion limit exceeded ({limit} levels) at {at}: cycle {cycle}")]
    RecursionLimit {
        limit: usize,
        at: String,
        cycle: String,
    },

    #[error("Template expansion produced {nodes} nodes (limit {limit}) at {at}: check for exponential $for/fragment growth")]
    NodeLimit { nodes: usize, limit: usize, at: String },

    #[error("Script resource limit exceeded at {at}: {reason}")]
    ScriptLimitExceeded { at: String, reason: String },

    #[error("Frame pre-bake error for node '{node}' at {at}: {reason}")]
    Bake {
        node: String,
        at: String,
        reason: String,
    },

    #[error("Timeline reference rewrite error at {at}: {reason}")]
    Namespace { at: String, reason: String },
}

impl TemplateError {
    /// Converts into a [`j2v_types::ValidationError`] for `j2v validate`.
    pub fn to_validation_error(&self) -> j2v_types::ValidationError {
        use j2v_types::{ValidationError, ValidationSeverity};
        let severity = match self {
            TemplateError::UnknownProp { .. } | TemplateError::UnknownSlot { .. } => {
                ValidationSeverity::Warning
            }
            _ => ValidationSeverity::Error,
        };
        let path = match self {
            TemplateError::Io { path, .. }
            | TemplateError::InvalidJson { path, .. }
            | TemplateError::InvalidDefinition { path, .. } => path.clone(),
            TemplateError::Script { path, at, .. } => {
                if at.is_empty() { path.clone() } else { at.clone() }
            }
            TemplateError::Expression { at, .. } => at.clone(),
            _ => self.at_hint(),
        };
        ValidationError {
            path,
            message: self.to_string(),
            severity,
            suggestion: self.suggestion_hint(),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
            file: None,
        }
    }

    /// Best-effort JSON-pointer location of the failure.
    pub fn at_hint(&self) -> String {
        match self {
            TemplateError::NotFound { at, .. }
            | TemplateError::UnknownTag { at, .. }
            | TemplateError::MissingProp { at, .. }
            | TemplateError::PropTypeMismatch { at, .. }
            | TemplateError::UnknownProp { at, .. }
            | TemplateError::UnknownSlot { at, .. }
            | TemplateError::RecursionLimit { at, .. }
            | TemplateError::NodeLimit { at, .. }
            | TemplateError::ScriptLimitExceeded { at, .. }
            | TemplateError::Bake { at, .. }
            | TemplateError::Namespace { at, .. } => {
                if at.is_empty() {
                    "/scenes".to_string()
                } else {
                    at.clone()
                }
            }
            TemplateError::Io { path, .. }
            | TemplateError::InvalidJson { path, .. }
            | TemplateError::InvalidDefinition { path, .. } => path.clone(),
            TemplateError::Script { at, path, .. } => {
                if at.is_empty() { path.clone() } else { at.clone() }
            }
            TemplateError::Expression { at, .. } => {
                if at.is_empty() {
                    "/scenes".to_string()
                } else {
                    at.clone()
                }
            }
        }
    }

    /// Actionable fix hint when the error kind has one.
    pub fn suggestion_hint(&self) -> Option<String> {
        match self {
            TemplateError::UnknownTag { suggestion, .. }
            | TemplateError::UnknownProp { suggestion, .. }
            | TemplateError::UnknownSlot { suggestion, .. } => suggestion.clone(),
            TemplateError::MissingProp { tag, prop, expected, .. } => Some(format!(
                "Add \"{}\": ... ({} value) inside \"attrs\" of the '<{}>' node.",
                prop, expected, tag
            )),
            TemplateError::NotFound { tag, searched, .. } => Some(format!(
                "Define template '{}' in project.json \"templates\" or add templates/{}.json. Searched: {}.",
                tag, tag, searched
            )),
            _ => None,
        }
    }

    /// Short machine-readable code for JSON diagnostics.
    pub fn code(&self) -> &'static str {
        match self {
            TemplateError::Io { .. } => "template-io",
            TemplateError::InvalidJson { .. } => "template-invalid-json",
            TemplateError::InvalidDefinition { .. } => "template-invalid-definition",
            TemplateError::NotFound { .. } => "template-not-found",
            TemplateError::UnknownTag { .. } => "template-unknown-tag",
            TemplateError::MissingProp { .. } => "template-missing-prop",
            TemplateError::PropTypeMismatch { .. } => "template-prop-type",
            TemplateError::UnknownProp { .. } => "template-unknown-prop",
            TemplateError::UnknownSlot { .. } => "template-unknown-slot",
            TemplateError::Script { .. } => "template-script-error",
            TemplateError::Expression { .. } => "template-expression-error",
            TemplateError::RecursionLimit { .. } => "template-recursion-limit",
            TemplateError::NodeLimit { .. } => "template-node-limit",
            TemplateError::ScriptLimitExceeded { .. } => "template-script-limit",
            TemplateError::Bake { .. } => "template-bake-error",
            TemplateError::Namespace { .. } => "template-namespace-error",
        }
    }
}

/// Case-insensitive Levenshtein best-match used for "did you mean" hints.
pub fn best_match<'a>(target: &str, candidates: &[&'a str], max_distance: usize) -> Option<&'a str> {
    let target = target.to_lowercase();
    let mut best: Option<&'a str> = None;
    let mut best_dist = max_distance + 1;
    for c in candidates {
        let lower = c.to_lowercase();
        if lower == target {
            return Some(*c);
        }
        let dist = levenshtein(&target, &lower);
        if dist < best_dist {
            best_dist = dist;
            best = Some(*c);
        }
    }
    if best_dist <= max_distance {
        best
    } else {
        None
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            curr[j + 1] = (curr[j] + 1).min(prev[j + 1] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}
