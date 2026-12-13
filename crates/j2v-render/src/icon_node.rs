//! Native `<icon>` node: `<icon set="lucide" name="terminal" size="24" color="${accent}" />`.
//!
//! Painted through the existing usvg → Skia path (`SvgCache`,
//! `render_usvg_tree_in_box_anim`). Zero scripting in the paint path: all
//! inputs come from the already-baked `attrs`/`style` maps.

use std::collections::HashMap;
use std::sync::Mutex;

use j2v_types::style::Style;
use skia_safe::{Color4f, Rect};

use crate::svg::SvgCache;

static RENDER_ISSUES: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn note_render_issue(node_id: Option<&str>, err: &str) {
    let msg = match node_id {
        Some(id) => format!("icon#{id}: {err}"),
        None => format!("icon: {err}"),
    };
    if let Ok(mut guard) = RENDER_ISSUES.lock() {
        if guard.len() < 64 && !guard.contains(&msg) {
            guard.push(msg);
        }
    }
}

/// Drain render-time icon warnings (called by CLI/MCP after a render).
pub fn drain_render_issues() -> Vec<String> {
    RENDER_ISSUES.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else if let Some(s) = v.as_str() {
            let s = s.trim().trim_end_matches("px").trim();
            s.parse::<f64>().ok()
        } else {
            None
        }
    })
}

fn style_width(style: Option<&Style>) -> Option<f32> {
    style.and_then(|s| s.width.clone()).and_then(|w| match w {
        j2v_types::values::LengthPercentageAuto::Points(p) => Some(p),
        _ => None,
    })
}

fn style_height(style: Option<&Style>) -> Option<f32> {
    style.and_then(|s| s.height.clone()).and_then(|w| match w {
        j2v_types::values::LengthPercentageAuto::Points(p) => Some(p),
        _ => None,
    })
}

/// Natural square size for layout: `style.width` > `attrs.size` > 24.
pub fn icon_size(attrs: &HashMap<String, serde_json::Value>, style: Option<&Style>) -> f32 {
    if let Some(w) = style_width(style) {
        if w.is_finite() && w > 0.0 {
            return w;
        }
    }
    if let Some(s) = attr_f64(attrs, "size") {
        if s.is_finite() && s > 0.0 {
            return s as f32;
        }
    }
    24.0
}

pub fn icon_natural_size(
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
) -> (f32, f32) {
    let explicit_w = style_width(style);
    let explicit_h = style_height(style);
    let size = icon_size(attrs, style);
    match (explicit_w, explicit_h) {
        (Some(w), Some(h)) => (w.max(1.0), h.max(1.0)),
        (Some(w), None) => (w.max(1.0), size.max(1.0)),
        (None, Some(h)) => (size.max(1.0), h.max(1.0)),
        (None, None) => (size.max(1.0), size.max(1.0)),
    }
}

fn resolve_color(
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    brand_hex: Option<&str>,
    set: &str,
    name: &str,
) -> Result<String, String> {
    if let Some(c) = attr_str(attrs, "color").map(str::trim).filter(|s| !s.is_empty()) {
        if c.eq_ignore_ascii_case("brand") {
            return brand_hex.map(|b| b.to_string()).ok_or_else(|| {
                format!("icon \"{set}:{name}\" has no brand color; set color explicitly")
            });
        }
        if c.eq_ignore_ascii_case("currentcolor") {
            if let Some(css) = style.and_then(|s| s.color) {
                return Ok(css.to_string());
            }
            return Ok("#FFFFFF".to_string());
        }
        // Validate color parses (CSS hex / named). Fall through to CSS on failure
        // with a warning issued by the validator; here keep the raw string so
        // usvg still gets *something* deterministic.
        if j2v_types::values::Color::parse(c).is_some() {
            return Ok(c.to_string());
        }
        return Ok(c.to_string());
    }
    if let Some(css) = style.and_then(|s| s.color) {
        return Ok(css.to_string());
    }
    Ok("#FFFFFF".to_string())
}

/// Render an `<icon>` node into `local_rect`. Returns the resolved markup on
/// success (useful for tests); errors are returned, never panicked.
pub fn render_icon(
    canvas: &skia_safe::Canvas,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    local_rect: Rect,
    svg_cache: &SvgCache,
) -> Result<(), String> {
    // `name` supports `set:name` shorthand; explicit `set` wins on conflict.
    let raw_name = attr_str(attrs, "name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "icon requires attrs.name".to_string())?;
    let raw_set = attr_str(attrs, "set").map(str::trim).unwrap_or("lucide");
    let (prefix_set, short_name) = j2v_icons::split_set_prefix(raw_name);
    let (eff_set, eff_name) = match prefix_set {
        Some(p) if !p.eq_ignore_ascii_case(raw_set) && !raw_set.eq_ignore_ascii_case("lucide") => {
            return Err(format!(
                "icon set conflict: attrs.set=\"{raw_set}\" but name=\"{raw_name}\" (did you mean one set?)"
            ));
        }
        Some(p) => (p, short_name),
        None => (raw_set, raw_name),
    };
    let variant = attr_str(attrs, "variant").map(str::trim).filter(|s| !s.is_empty());
    let icon = j2v_icons::get(eff_set, eff_name, variant).map_err(|e| e.to_string())?;
    let color = resolve_color(attrs, style, icon.brand_hex, icon.set, icon.name)?;
    let stroke_width = attr_f64(attrs, "strokeWidth").map(|w| w as f32);
    let markup = j2v_icons::svg(&icon, &color, stroke_width);
    let tree = svg_cache.get_or_parse_content(&markup)?;
    let fit = style
        .and_then(|s| s.object_fit)
        .unwrap_or(j2v_types::style::ObjectFit::Contain);
    let pos = style.and_then(|s| s.object_position.as_deref());
    let anim = crate::svg::parse_svg_anim(attrs);
    crate::svg::render_usvg_tree_in_box_anim(
        canvas,
        &tree,
        local_rect,
        fit,
        pos,
        anim.as_ref(),
        None,
    );
    Ok(())
}

/// Parse an icon color for sheet rendering (falls back to white).
pub fn parse_sheet_color(s: &str) -> Color4f {
    j2v_types::values::Color::parse(s)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(Color4f::new(1.0, 1.0, 1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_prefers_style_width() {
        let mut attrs = HashMap::new();
        attrs.insert("size".to_string(), serde_json::json!(48));
        assert!((icon_size(&attrs, None) - 48.0).abs() < 0.01);
        assert!((icon_size(&HashMap::new(), None) - 24.0).abs() < 0.01);
    }

    #[test]
    fn brand_requires_hex() {
        let attrs: HashMap<String, serde_json::Value> =
            [("color".to_string(), serde_json::json!("brand"))]
                .into_iter()
                .collect();
        assert!(resolve_color(&attrs, None, None, "lucide", "terminal").is_err());
        assert_eq!(
            resolve_color(&attrs, None, Some("#181717"), "simple", "github").unwrap(),
            "#181717"
        );
    }
}
