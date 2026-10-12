pub mod animation;
pub mod node;
pub mod project;
pub mod scene;
pub mod style;
pub mod values;
pub mod variables;

pub use animation::{AnimationIn, AnimationOut, KeyframeProperty, PropertyAnimation};
pub use node::{Node, TriggerBy};
pub use project::{FontDefinition, Project, ProjectMeta};
pub use scene::{Scene, SceneTransition, TransitionPreset};
pub use style::{BackfaceVisibility, BackgroundRepeat, BorderStyle, Perspective, Style, TransformStyle};
pub use values::{Color, LengthPercentage, LengthPercentageAuto};
pub use variables::substitute_variables;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum ProjectParseError {
    #[error("JSON deserialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Validation error: {0}")]
    Validation(String),
}

/// Parses and deserializes a project JSON string, applying theme and variable substitutions.
pub fn parse_project_json(raw_json: &str) -> Result<Project, ProjectParseError> {
    let mut val: serde_json::Value = serde_json::from_str(raw_json)?;

    // Extract variables if present
    if let Some(vars_obj) = val.get("variables").and_then(|v| v.as_object()) {
        let mut vars_map = std::collections::HashMap::new();
        for (k, v) in vars_obj {
            if let Some(s) = v.as_str() {
                vars_map.insert(k.clone(), s.to_string());
            }
        }
        substitute_variables(&mut val, &vars_map);
    }

    let project: Project = serde_json::from_value(val)?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_social_post_json() {
        let json = r##"{
          "version": "1.0",
          "meta": {
            "title": "Social Post",
            "width": 1080,
            "height": 1920,
            "fps": 30
          },
          "scenes": [
            {
              "id": "main",
              "duration": "5s",
              "background": "${bg}",
              "nodes": [
                {
                  "tag": "h1",
                  "content": "PORTRAIT MODE",
                  "style": {
                    "color": "${accent}",
                    "fontSize": "120px",
                    "textAlign": "center"
                  },
                  "animationIn": {
                    "preset": "zoomIn",
                    "duration": "1s"
                  }
                }
              ]
            }
          ],
          "variables": {
            "bg": "#111111",
            "accent": "#ff00ff"
          }
        }"##;

        let proj = parse_project_json(json).expect("Failed to parse project");
        assert_eq!(proj.meta.title, "Social Post");
        assert_eq!(proj.meta.width, 1080);
        assert_eq!(proj.meta.height, 1920);
        assert_eq!(proj.scenes.len(), 1);
        let scene = &proj.scenes[0];
        assert_eq!(scene.background.as_deref(), Some("#111111"));
        let h1 = &scene.nodes[0];
        assert_eq!(h1.tag, "h1");
        assert_eq!(h1.content.as_deref(), Some("PORTRAIT MODE"));
        assert_eq!(h1.style.as_ref().unwrap().color, Some(Color::new(1.0, 0.0, 1.0, 1.0)));
        assert_eq!(h1.style.as_ref().unwrap().font_size, Some(LengthPercentage::Points(120.0)));
    }
}
