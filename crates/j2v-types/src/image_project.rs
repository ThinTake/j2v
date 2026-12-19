//! Static multi-image project schema (`images[]`) and zero-copy lowering into
//! single-frame [`Project`]s.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::animation::KeyframesRule;
use crate::node::{Node, TemplateSource};
use crate::project::{FontDefinition, Project, ProjectMeta};
use crate::scene::Scene;
use crate::theme::ThemeSource;
use crate::values::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageOutputFormat {
    #[default]
    Png,
    #[serde(alias = "jpg")]
    Jpeg,
    Webp,
}

impl ImageOutputFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            ImageOutputFormat::Png => "png",
            ImageOutputFormat::Jpeg => "jpg",
            ImageOutputFormat::Webp => "webp",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            ImageOutputFormat::Png => "image/png",
            ImageOutputFormat::Jpeg => "image/jpeg",
            ImageOutputFormat::Webp => "image/webp",
        }
    }
}

fn default_image_title() -> String {
    "j2v_image".to_string()
}

fn default_image_width() -> u32 {
    1080
}

fn default_image_height() -> u32 {
    1080
}

fn default_image_background() -> String {
    "#000000".to_string()
}

fn default_image_quality() -> u8 {
    92
}

fn default_image_scale() -> f32 {
    1.0
}

fn default_image_version() -> String {
    "1.0".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageMeta {
    #[serde(default = "default_image_title")]
    pub title: String,
    #[serde(default = "default_image_width")]
    pub width: u32,
    #[serde(default = "default_image_height")]
    pub height: u32,
    #[serde(default = "default_image_background")]
    pub background: String,
    #[serde(default)]
    pub format: ImageOutputFormat,
    #[serde(default = "default_image_quality")]
    pub quality: u8,
    #[serde(default = "default_image_scale")]
    pub scale: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(
        default,
        deserialize_with = "crate::project::deserialize_root_font_size_opt",
        skip_serializing_if = "Option::is_none"
    )]
    pub root_font_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Default for ImageMeta {
    fn default() -> Self {
        Self {
            title: default_image_title(),
            width: default_image_width(),
            height: default_image_height(),
            background: default_image_background(),
            format: ImageOutputFormat::default(),
            quality: default_image_quality(),
            scale: default_image_scale(),
            fps: None,
            root_font_size: None,
            root_color: None,
            author: None,
            description: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSpec {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<ImageOutputFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_overlays: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageReference {
    #[serde(rename = "$ref", alias = "src")]
    pub ref_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<ImageOutputFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_overlays: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ImageItem {
    Reference(ImageReference),
    Inline(ImageSpec),
}

impl<'de> Deserialize<'de> for ImageItem {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let val = serde_json::Value::deserialize(deserializer)?;
        if let Some(obj) = val.as_object() {
            if obj.contains_key("$ref") || obj.contains_key("src") {
                return ImageReference::deserialize(val)
                    .map(ImageItem::Reference)
                    .map_err(serde::de::Error::custom);
            }
        }
        ImageSpec::deserialize(val)
            .map(ImageItem::Inline)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageProject {
    #[serde(default = "default_image_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ImageMeta,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<Node>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub templates: HashMap<String, TemplateSource>,
    #[serde(
        default,
        deserialize_with = "crate::project::deserialize_styles",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub styles: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: BTreeMap<String, KeyframesRule>,
    #[serde(default)]
    pub images: Vec<ImageSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawImageProject {
    #[serde(default = "default_image_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ImageMeta,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<Node>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub templates: HashMap<String, TemplateSource>,
    #[serde(
        default,
        deserialize_with = "crate::project::deserialize_styles",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub styles: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: BTreeMap<String, KeyframesRule>,
    #[serde(default)]
    pub images: Vec<ImageItem>,
}

/// Returns true when `val` looks like an image project: it has a top-level
/// `"images"` property and no top-level `"scenes"` property.
pub fn is_image_project_value(val: &serde_json::Value) -> bool {
    val.get("images").is_some() && val.get("scenes").is_none()
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageSampleSpec {
    #[default]
    Settled,
    At {
        selector: String,
        fps: u32,
        duration_secs_hint: Option<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoweredImageJob {
    pub id: String,
    pub index: usize,
    pub project: Project,
    pub format: ImageOutputFormat,
    pub quality: u8,
    pub scale: f32,
    pub output_override: Option<String>,
    pub sample_at: ImageSampleSpec,
}

fn strip_node_timing(node: &mut Node) {
    node.start = None;
    node.end = None;
    node.duration = None;
    node.trigger_by = None;
    node.animation_in = None;
    node.animation_out = None;
    node.animations.clear();
    for child in &mut node.children {
        strip_node_timing(child);
    }
}

fn parse_duration_secs_hint(duration: &str, fps: u32) -> Option<f64> {
    let s = duration.trim();
    let (num_part, scale) = if let Some(n) = s.strip_suffix("ms") {
        (n, 0.001)
    } else if let Some(n) = s.strip_suffix('s') {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 60.0)
    } else if let Some(n) = s.strip_suffix('f') {
        (n, 1.0 / f64::from(fps.max(1)))
    } else {
        return None;
    };
    let value = num_part.trim().parse::<f64>().ok()?;
    if value.is_finite() && value >= 0.0 {
        Some(value * scale)
    } else {
        None
    }
}

impl ImageProject {
    /// Lowers each image into a standalone 1-scene [`Project`], moving each
    /// image's `nodes` by value (zero node deep-clones).
    pub fn into_single_frame_projects(self) -> Vec<LoweredImageJob> {
        let ImageProject {
            version,
            meta,
            variables,
            fonts,
            theme,
            overlays,
            templates,
            styles,
            keyframes,
            images,
        } = self;

        let mut jobs = Vec::with_capacity(images.len());
        for (index, img) in images.into_iter().enumerate() {
            let ImageSpec {
                id,
                width,
                height,
                background,
                format,
                quality,
                scale,
                output,
                include_overlays,
                at,
                duration,
                fps,
                mut nodes,
            } = img;

            let job_width = width.unwrap_or(meta.width);
            let job_height = height.unwrap_or(meta.height);
            let job_background = background
                .clone()
                .unwrap_or_else(|| meta.background.clone());
            let job_format = format.unwrap_or(meta.format);
            let job_quality = quality.unwrap_or(meta.quality).clamp(1, 100);
            let job_scale = scale.unwrap_or(meta.scale).clamp(0.1, 4.0);
            let include_overlays = include_overlays.unwrap_or(true);

            let (scene_duration, job_fps, sample_at, job_overlays) = match at {
                None => {
                    for node in &mut nodes {
                        strip_node_timing(node);
                    }
                    let mut ov: Vec<Node> = if include_overlays {
                        overlays.clone()
                    } else {
                        Vec::new()
                    };
                    for node in &mut ov {
                        strip_node_timing(node);
                    }
                    (
                        Some("60s".to_string()),
                        1u32,
                        ImageSampleSpec::Settled,
                        ov,
                    )
                }
                Some(selector) => {
                    let job_fps = fps.or(meta.fps).unwrap_or(30).max(1);
                    let dur = duration.unwrap_or_else(|| "5s".to_string());
                    let hint = parse_duration_secs_hint(&dur, job_fps);
                    let ov = if include_overlays {
                        overlays.clone()
                    } else {
                        Vec::new()
                    };
                    (
                        Some(dur),
                        job_fps,
                        ImageSampleSpec::At {
                            selector,
                            fps: job_fps,
                            duration_secs_hint: hint,
                        },
                        ov,
                    )
                }
            };

            let job_meta = ProjectMeta {
                title: meta.title.clone(),
                width: job_width,
                height: job_height,
                fps: job_fps,
                background: job_background,
                root_font_size: meta.root_font_size,
                root_color: meta.root_color,
                tts: None,
                author: meta.author.clone(),
                description: meta.description.clone(),
            };

            let scene = Scene {
                id: id.clone(),
                duration: scene_duration,
                background,
                transition: None,
                beats: Vec::new(),
                nodes,
            };

            let project = Project {
                version: version.clone(),
                meta: job_meta,
                variables: variables.clone(),
                fonts: fonts.clone(),
                audio: None,
                outro: None,
                tts: None,
                theme: theme.clone(),
                auto_sfx: None,
                scenes: vec![scene],
                overlays: job_overlays,
                templates: templates.clone(),
                styles: styles.clone(),
                keyframes: keyframes.clone(),
            };

            jobs.push(LoweredImageJob {
                id,
                index,
                project,
                format: job_format,
                quality: job_quality,
                scale: job_scale,
                output_override: output,
                sample_at,
            });
        }
        jobs
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn at_sampled_image_inherits_meta_fps_and_allows_override() {
        let raw = serde_json::json!({
            "version": "1.0",
            "meta": { "title": "fps", "width": 320, "height": 180, "fps": 60 },
            "images": [
                { "id": "inherit", "at": "50%", "duration": "2s", "nodes": [] },
                { "id": "override", "at": "50%", "duration": "2s", "fps": 24, "nodes": [] },
                { "id": "settled", "nodes": [] }
            ]
        })
        .to_string();
        let proj = crate::parse_image_project_json(&raw).expect("parses");
        let jobs = proj.into_single_frame_projects();
        assert_eq!(jobs[0].project.meta.fps, 60);
        assert_eq!(jobs[1].project.meta.fps, 24);
        assert_eq!(jobs[2].project.meta.fps, 1);
    }
}
