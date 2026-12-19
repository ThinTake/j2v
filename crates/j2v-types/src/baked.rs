//! Pre-baked frame override application.
//!
//! Helpers shared by the template frame pre-baker (`j2v-template`, load
//! time) and the Skia render loop (`j2v-render`, frame time). Applying a
//! [`FrameOverride`](crate::node::FrameOverride) is a pure data operation:
//! no scripting engine is involved, so workers stay lock-free.

use std::collections::HashMap;

use crate::node::FrameOverride;
use crate::style::Style;

/// Applies one pre-baked frame override onto a node's mutable style, attrs,
/// and content. Patch keys are normalized to camelCase style property names
/// (`backgroundColor`, `transform`, ...) matching [`Style`]'s serde schema
/// before the merge, so kebab-case keys from CSS strings apply correctly.
pub fn apply_frame_override(
    style: &mut Style,
    attrs: &mut HashMap<String, serde_json::Value>,
    content: &mut Option<String>,
    ov: &FrameOverride,
) {
    use crate::style::normalize_style_patch_key;
    if let Some(c) = &ov.content {
        *content = Some(c.clone());
    }
    for (k, v) in &ov.attr_patches {
        attrs.insert(k.clone(), v.clone());
    }
    if !ov.style_patches.is_empty() {
        let base_val = serde_json::to_value(&*style).unwrap_or(serde_json::Value::Null);
        if let serde_json::Value::Object(base_map) = base_val {
            let mut current_map = base_map;
            for (k, v) in &ov.style_patches {
                let nk = normalize_style_patch_key(k);
                let mut candidate = current_map.clone();
                candidate.insert(nk, v.clone());
                if let Ok(restored) = serde_json::from_value::<Style>(serde_json::Value::Object(candidate.clone())) {
                    *style = restored;
                    current_map = candidate;
                }
            }
        }
    }
}

/// True when `prop` (camelCase, kebab-case, or `style.`-prefixed) can change
/// the box model or text metrics. Paint-only properties (`transform`,
/// `opacity`, `backgroundColor`, `color`, `boxShadow`, `content`, ...) keep
/// using the cached static Taffy layout.
pub fn is_layout_affecting_style_prop(prop: &str) -> bool {
    let key = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop)
        .to_lowercase()
        .replace(['-', '_'], "");
    matches!(
        key.as_str(),
        "flexbasis"
            | "width"
            | "height"
            | "minwidth"
            | "minheight"
            | "maxwidth"
            | "maxheight"
            | "aspectratio"
            | "margin"
            | "margintop"
            | "marginright"
            | "marginbottom"
            | "marginleft"
            | "padding"
            | "paddingtop"
            | "paddingright"
            | "paddingbottom"
            | "paddingleft"
            | "gap"
            | "rowgap"
            | "columngap"
            | "gridgap"
            | "gridrowgap"
            | "gridcolumngap"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "x"
            | "y"
            | "fontsize"
            | "lineheight"
            | "letterspacing"
            | "wordspacing"
            | "display"
            | "position"
            | "flexdirection"
            | "flexwrap"
            | "flexflow"
            | "placecontent"
            | "placeitems"
            | "placeself"
            | "grid"
            | "gridtemplate"
            | "overflowinline"
            | "overflowblock"
            | "wordwrap"
            | "flexgrow"
            | "flexshrink"
            | "flex"
            | "justifycontent"
            | "alignitems"
            | "alignself"
            | "aligncontent"
            | "justifyitems"
            | "justifyself"
            | "gridtemplatecolumns"
            | "gridtemplaterows"
            | "gridautoflow"
            | "gridautorows"
            | "gridautocolumns"
            | "gridcolumn"
            | "gridrow"
            | "gridarea"
            | "order"
            | "overflow"
            | "overflowx"
            | "overflowy"
            | "whitespace"
            | "textwrap"
            | "wordbreak"
            | "overflowwrap"
            | "fontfamily"
            | "fontweight"
            | "fontstyle"
            | "texttransform"
            | "tablelayout"
            | "borderspacing"
            | "captionside"
            | "gridtemplateareas"
            | "fontvariantnumeric"
            | "fontfeaturesettings"
            | "direction"
            | "lineclamp"
            | "maxlines"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{BakedNodeFrames, FrameOverride};
    use crate::values::Color;

    #[test]
    fn layout_affecting_classification() {
        for prop in [
            "width",
            "height",
            "fontSize",
            "paddingTop",
            "margin",
            "gap",
            "style.width",
            "top",
            "display",
            "position",
            "flexDirection",
            "gridTemplateAreas",
            "fontVariantNumeric",
            "fontFeatureSettings",
            "direction",
        ] {
            assert!(is_layout_affecting_style_prop(prop), "{} should affect layout", prop);
        }
        for prop in [
            "transform",
            "opacity",
            "backgroundColor",
            "color",
            "boxShadow",
            "content",
            "filter",
            "zIndex",
            "visibility",
        ] {
            assert!(!is_layout_affecting_style_prop(prop), "{} should be paint-only", prop);
        }
    }

    #[test]
    fn frame_override_application() {
        let mut style = Style::default();
        let mut attrs: HashMap<String, serde_json::Value> = HashMap::new();
        attrs.insert("target".to_string(), serde_json::json!(100));
        let mut content = Some("old".to_string());
        let ov = FrameOverride {
            content: Some("new".to_string()),
            style_patches: HashMap::from([("opacity".to_string(), serde_json::json!(0.5))]),
            attr_patches: HashMap::from([("target".to_string(), serde_json::json!(200))]),
        };
        apply_frame_override(&mut style, &mut attrs, &mut content, &ov);
        assert_eq!(content.as_deref(), Some("new"));
        assert_eq!(style.opacity, Some(0.5));
        assert_eq!(attrs["target"], serde_json::json!(200));
    }

    #[test]
    fn bad_style_patch_does_not_discard_valid_patches() {
        let mut style = Style::default();
        let mut attrs = HashMap::new();
        let mut content = None;
        let ov = FrameOverride {
            content: None,
            style_patches: HashMap::from([
                ("opacity".to_string(), serde_json::json!(0.7)),
                ("transform".to_string(), serde_json::json!(12345)), // Invalid: number instead of transform string
            ]),
            attr_patches: HashMap::new(),
        };
        apply_frame_override(&mut style, &mut attrs, &mut content, &ov);
        assert_eq!(style.opacity, Some(0.7), "valid opacity patch must survive bad transform patch");
    }

    #[test]
    fn kebab_case_patch_keys_apply() {
        // Frame patches produced from CSS declaration strings use kebab-case
        // (`background-color`); they must normalize to the camelCase schema
        // instead of deserializing into an all-None Style and vanishing.
        let mut style = Style::default();
        let mut attrs = HashMap::new();
        let mut content = None;
        let ov = FrameOverride {
            content: None,
            style_patches: HashMap::from([
                ("background-color".to_string(), serde_json::json!("#00ff00")),
                ("font-size".to_string(), serde_json::json!("24px")),
            ]),
            attr_patches: HashMap::new(),
        };
        apply_frame_override(&mut style, &mut attrs, &mut content, &ov);
        assert_eq!(
            style.background_color,
            Color::parse("#00ff00"),
            "kebab-case background-color must apply"
        );
        assert!(
            matches!(style.font_size, Some(crate::values::LengthPercentage::Points(_))),
            "kebab-case font-size must apply, got {:?}",
            style.font_size
        );
    }

    #[test]
    fn baked_lookup_by_progress() {
        let baked = BakedNodeFrames {
            start_frame: 30,
            frames: vec![
                FrameOverride { content: Some("a".to_string()), ..Default::default() },
                FrameOverride { content: Some("b".to_string()), ..Default::default() },
                FrameOverride { content: Some("c".to_string()), ..Default::default() },
            ],
            affects_layout: false,
        };
        assert_eq!(baked.for_progress(0.0).unwrap().content.as_deref(), Some("a"));
        assert_eq!(baked.for_progress(1.0).unwrap().content.as_deref(), Some("c"));
        assert_eq!(baked.for_progress(0.5).unwrap().content.as_deref(), Some("b"));
        assert_eq!(baked.for_progress(-1.0).unwrap().content.as_deref(), Some("a"));
        assert_eq!(baked.for_progress(2.0).unwrap().content.as_deref(), Some("c"));
        let empty = BakedNodeFrames::default();
        assert!(empty.for_progress(0.5).is_none());
        assert!(empty.is_empty());

        // Exact frame indexing across f32-rounded progress (60fps, 12s = 720 frames).
        let frames_720: Vec<FrameOverride> = (0..720)
            .map(|i| FrameOverride {
                content: Some(format!("f{i}")),
                ..Default::default()
            })
            .collect();
        let baked_720 = BakedNodeFrames {
            start_frame: 0,
            frames: frames_720,
            affects_layout: false,
        };
        assert_eq!(baked_720.for_progress((495.0f64 / 720.0) as f32 as f64).unwrap().content.as_deref(), Some("f495"));
        assert_eq!(baked_720.for_progress((684.0f64 / 720.0) as f32 as f64).unwrap().content.as_deref(), Some("f684"));
        assert_eq!(baked_720.for_progress((683.0f64 / 720.0) as f32 as f64).unwrap().content.as_deref(), Some("f683"));
    }
}
