//! Container metadata injection for rendered video outputs.
//!
//! Automatically tags MP4 and WebM containers with standard metadata:
//! - `encoded_by`: `"J2V by ThinTake.in"`
//! - `comment`: `"Created using J2V by ThinTake.in"`
//! - `description`: `"Created using J2V by ThinTake.in"`
//! - `artist`: `"ThinTake.in"`
//! - `title`: from project metadata

use std::process::Command;

/// Standard metadata constants for J2V renders.
pub const DEFAULT_ENCODED_BY: &str = "J2V by ThinTake.in";
pub const DEFAULT_COMMENT: &str = "Created using J2V by ThinTake.in";
pub const DEFAULT_ARTIST: &str = "ThinTake.in";

/// Container metadata parameters for FFmpeg output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub comment: Option<String>,
    pub description: Option<String>,
    pub encoded_by: Option<String>,
}

impl Default for ContainerMetadata {
    fn default() -> Self {
        Self {
            title: None,
            artist: Some(DEFAULT_ARTIST.to_string()),
            comment: Some(DEFAULT_COMMENT.to_string()),
            description: Some(DEFAULT_COMMENT.to_string()),
            encoded_by: Some(DEFAULT_ENCODED_BY.to_string()),
        }
    }
}

impl ContainerMetadata {
    /// Creates container metadata with optional title, author, and description overrides,
    /// falling back to standard J2V and ThinTake defaults.
    pub fn new(
        title: Option<&str>,
        author: Option<&str>,
        description: Option<&str>,
    ) -> Self {
        let title_opt = title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let artist_opt = author
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| Some(DEFAULT_ARTIST.to_string()));

        let desc_opt = description
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| Some(DEFAULT_COMMENT.to_string()));

        let comment_opt = desc_opt.clone();

        Self {
            title: title_opt,
            artist: artist_opt,
            comment: comment_opt,
            description: desc_opt,
            encoded_by: Some(DEFAULT_ENCODED_BY.to_string()),
        }
    }

    /// Helper to construct metadata from a [`j2v_types::ProjectMeta`].
    pub fn from_project_meta(meta: &j2v_types::ProjectMeta) -> Self {
        Self::new(
            Some(&meta.title),
            meta.author.as_deref(),
            meta.description.as_deref(),
        )
    }

    /// Converts the container metadata into FFmpeg command-line arguments.
    pub fn to_ffmpeg_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(ref title) = self.title {
            args.push("-metadata".to_string());
            args.push(format!("title={}", title));
        }
        if let Some(ref artist) = self.artist {
            args.push("-metadata".to_string());
            args.push(format!("artist={}", artist));
            args.push("-metadata".to_string());
            args.push(format!("author={}", artist));
        }
        if let Some(ref comment) = self.comment {
            args.push("-metadata".to_string());
            args.push(format!("comment={}", comment));
        }
        if let Some(ref desc) = self.description {
            args.push("-metadata".to_string());
            args.push(format!("description={}", desc));
        }
        if let Some(ref enc) = self.encoded_by {
            args.push("-metadata".to_string());
            args.push(format!("encoded_by={}", enc));
            // Stream-level handler tag in MP4/MOV container
            args.push("-metadata:s:v:0".to_string());
            args.push(format!("handler_name={}", enc));
        }
        args
    }

    /// Applies `-metadata` arguments to an FFmpeg [`Command`].
    ///
    /// Respects the `J2V_NO_METADATA=1` environment variable.
    pub fn apply_to_cmd(&self, cmd: &mut Command) {
        if std::env::var("J2V_NO_METADATA").as_deref() == Ok("1") {
            return;
        }
        for arg in self.to_ffmpeg_args() {
            cmd.arg(arg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_metadata() {
        let meta = ContainerMetadata::default();
        assert_eq!(meta.artist.as_deref(), Some("ThinTake.in"));
        assert_eq!(meta.comment.as_deref(), Some("Created using J2V by ThinTake.in"));
        assert_eq!(meta.description.as_deref(), Some("Created using J2V by ThinTake.in"));
        assert_eq!(meta.encoded_by.as_deref(), Some("J2V by ThinTake.in"));
        assert!(meta.title.is_none());
    }

    #[test]
    fn test_from_project_meta_overrides() {
        let proj_meta = j2v_types::ProjectMeta {
            title: "Launch Video".to_string(),
            author: Some("ThinTake Team".to_string()),
            description: Some("Product demo".to_string()),
            ..Default::default()
        };
        let meta = ContainerMetadata::from_project_meta(&proj_meta);
        assert_eq!(meta.title.as_deref(), Some("Launch Video"));
        assert_eq!(meta.artist.as_deref(), Some("ThinTake Team"));
        assert_eq!(meta.description.as_deref(), Some("Product demo"));
        assert_eq!(meta.encoded_by.as_deref(), Some("J2V by ThinTake.in"));
    }

    #[test]
    fn test_to_ffmpeg_args() {
        let meta = ContainerMetadata::new(Some("Demo"), None, None);
        let args = meta.to_ffmpeg_args();
        assert!(args.contains(&"title=Demo".to_string()));
        assert!(args.contains(&"comment=Created using J2V by ThinTake.in".to_string()));
        assert!(args.contains(&"encoded_by=J2V by ThinTake.in".to_string()));
        assert!(args.contains(&"handler_name=J2V by ThinTake.in".to_string()));
    }
}
