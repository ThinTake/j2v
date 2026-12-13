//! HTML5-to-J2V adapter: parse a WPT `.html` document into an in-memory
//! `j2v_types::Project` (800x600 white canvas) plus reftest metadata.
//!
//! `<link rel="match|mismatch">`, `<meta name="fuzzy">`, `<style>` blocks and
//! local `<link rel="stylesheet">` files are extracted from the document;
//! `<body>` becomes the scene node tree. Remote (`http(s)://`) stylesheets
//! and references are skipped cleanly.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use html5ever::tendril::TendrilSink;
use j2v_types::{parse_inline_style_str, Color, Node, Project, ProjectMeta, Scene};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

/// Minimal UA stylesheet prepended before author styles so WPT reftests
/// match browser body margins. The block-defaults rule (Phase 9A) makes
/// HTML block tags exercise real Taffy `Display::Block` (auto width fill,
/// vertical margin collapsing, `margin: 0 auto` centering); J2V-native
/// scenes never see this sheet, and unspecified `display` there still
/// falls back to the legacy flex column for backwards compatibility.
pub const UA_CSS: &str = "body { margin: 8px; } p { margin-top: 16px; margin-bottom: 16px; } \
    div, p, h1, h2, h3, h4, h5, h6, section, article, main, header, footer, ul, ol, li, body { display: block; }";

const VIEWPORT_W: u32 = 800;
const VIEWPORT_H: u32 = 600;

/// Depth guard for the recursive DOM conversion (crashtest fixtures nest
/// deeply; HTML5 parsers themselves are iterative, this converter is not).
const MAX_DEPTH: usize = 512;

const SKIP_TAGS: &[&str] = &[
    "script", "style", "link", "meta", "title", "head", "noscript", "template", "base",
];

/// Fuzzy reftest tolerance from `<meta name="fuzzy">`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FuzzySpec {
    pub max_diff: u8,
    pub max_pixels: usize,
}

/// Parse a WPT fuzzy spec: `"maxDifference=0-2; totalPixels=0-100"` or the
/// shorthand `"0-2;0-100"` (first range = max difference, second = pixels).
pub fn parse_fuzzy(content: &str) -> FuzzySpec {
    let mut spec = FuzzySpec::default();
    let mut bare_index = 0usize;
    for part in content.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (key, range) = match part.split_once('=') {
            Some((k, v)) => (Some(k.trim().to_ascii_lowercase()), v.trim()),
            None => (None, part),
        };
        let mut iter = range.splitn(2, '-');
        let lo: usize = iter.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let hi: usize = iter
            .next()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(lo);
        match key.as_deref() {
            Some("maxdifference") | Some("maxdiff") => {
                spec.max_diff = hi.min(u8::MAX as usize) as u8
            }
            Some("totalpixels") | Some("maxpixels") => spec.max_pixels = hi,
            _ => {
                if bare_index == 0 {
                    spec.max_diff = hi.min(u8::MAX as usize) as u8;
                } else if bare_index == 1 {
                    spec.max_pixels = hi;
                }
                let _ = lo;
                bare_index += 1;
            }
        }
    }
    spec
}

/// A parsed WPT document ready for the runner.
#[allow(dead_code)] // `path` is retained for diagnostics/future reporting.
pub struct WptDocument {
    pub path: PathBuf,
    pub project: Project,
    pub match_refs: Vec<PathBuf>,
    pub mismatch_refs: Vec<PathBuf>,
    pub fuzzy: FuzzySpec,
}

fn resolve_href(href: &str, html_path: &Path, wpt_root: &Path) -> Option<PathBuf> {
    let href = href.trim();
    if href.is_empty()
        || href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with("//")
    {
        return None;
    }
    let href = href.split(['#', '?']).next().unwrap_or(href);
    if let Some(stripped) = href.strip_prefix('/') {
        Some(wpt_root.join(stripped))
    } else {
        let parent = html_path.parent().unwrap_or_else(|| Path::new("."));
        Some(parent.join(href))
    }
}

fn element_name(handle: &Handle) -> Option<String> {
    match &handle.data {
        NodeData::Element { name, .. } => Some(name.local.to_string().to_ascii_lowercase()),
        _ => None,
    }
}

fn attr_values(handle: &Handle) -> Vec<(String, String)> {
    match &handle.data {
        NodeData::Element { attrs, .. } => attrs
            .borrow()
            .iter()
            .map(|a| {
                (
                    a.name.local.to_string().to_ascii_lowercase(),
                    a.value.to_string(),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn get_attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn text_content(handle: &Handle) -> String {
    let mut out = String::new();
    if let NodeData::Text { contents } = &handle.data {
        out.push_str(&contents.borrow());
    }
    for child in handle.children.borrow().iter() {
        out.push_str(&text_content(child));
    }
    out
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_first(handle: &Handle, tag: &str) -> Option<Handle> {
    if element_name(handle).as_deref() == Some(tag) {
        return Some(handle.clone());
    }
    for child in handle.children.borrow().iter() {
        if let Some(found) = find_first(child, tag) {
            return Some(found);
        }
    }
    None
}

/// Walk the whole document in order, invoking `visit` for every element.
fn walk_elements(handle: &Handle, visit: &mut dyn FnMut(&Handle, &str)) {
    if let Some(name) = element_name(handle) {
        visit(handle, &name);
    }
    for child in handle.children.borrow().iter() {
        walk_elements(child, visit);
    }
}

fn element_to_node(handle: &Handle, counter: &mut usize, depth: usize) -> Option<Node> {
    let tag = element_name(handle)?;
    if SKIP_TAGS.contains(&tag.as_str()) {
        return None;
    }
    let attrs_list = attr_values(handle);
    let id = match get_attr(&attrs_list, "id") {
        Some(v) if !v.trim().is_empty() => Some(v.trim().to_string()),
        _ => {
            // Synthetic ids keep layout lookup stable for nodes without ids
            // (layout keys fall back to a pointer string otherwise).
            let synthetic = format!("wpt-node-{counter}");
            *counter += 1;
            Some(synthetic)
        }
    };
    let mut attrs: HashMap<String, serde_json::Value> = HashMap::new();
    for (k, v) in &attrs_list {
        if k != "id" && k != "style" {
            attrs.insert(k.clone(), serde_json::Value::String(v.clone()));
        }
    }
    let style = get_attr(&attrs_list, "style").and_then(|s| parse_inline_style_str(s).ok());

    if depth >= MAX_DEPTH {
        return Some(Node {
            tag,
            id,
            attrs,
            style,
            ..Default::default()
        });
    }

    // Ordered children: element nodes plus synthetic <span> wrappers for
    // non-empty text slices in mixed content.
    let mut ordered: Vec<Node> = Vec::new();
    let mut text_parts: Vec<String> = Vec::new();
    let mut has_element_child = false;
    for child in handle.children.borrow().iter() {
        match &child.data {
            NodeData::Text { contents } => {
                let collapsed = collapse_ws(&contents.borrow());
                if !collapsed.is_empty() {
                    text_parts.push(collapsed.clone());
                    ordered.push(Node {
                        tag: "span".to_string(),
                        id: Some(format!("wpt-node-{counter}")),
                        content: Some(collapsed),
                        ..Default::default()
                    });
                    *counter += 1;
                }
            }
            NodeData::Element { .. } => {
                if let Some(node) = element_to_node(child, counter, depth + 1) {
                    has_element_child = true;
                    ordered.push(node);
                }
            }
            _ => {}
        }
    }

    let (content, children) = if has_element_child {
        (None, ordered)
    } else if text_parts.is_empty() {
        (None, Vec::new())
    } else {
        // Single-text-child convention.
        (Some(text_parts.join(" ")), Vec::new())
    };

    Some(Node {
        tag,
        id,
        content,
        attrs,
        style,
        children,
        ..Default::default()
    })
}

/// True when any node carries a `data-expected-*` / `data-offset-*` /
/// `data-total-*` layout assertion attribute.
pub fn has_attr_expectations(nodes: &[Node]) -> bool {
    fn node_has(node: &Node) -> bool {
        let hit = node.attrs.keys().any(|k| {
            matches!(
                k.as_str(),
                "data-expected-width"
                    | "data-expected-height"
                    | "data-offset-x"
                    | "data-offset-y"
                    | "data-total-x"
                    | "data-total-y"
            )
        });
        hit || node.children.iter().any(node_has)
    }
    nodes.iter().any(node_has)
}

/// Load and convert a WPT HTML file. `wpt_root` resolves `/`-absolute hrefs.
pub fn load_wpt_html(html_path: &Path, wpt_root: &Path) -> Result<WptDocument, String> {
    let html = fs::read_to_string(html_path)
        .map_err(|e| format!("failed to read {}: {e}", html_path.display()))?;
    let dom = html5ever::parse_document(RcDom::default(), Default::default())
        .from_utf8()
        .one(html.as_bytes());
    let document = dom.document.clone();

    let mut styles: Vec<String> = vec![UA_CSS.to_string()];
    let mut match_refs: Vec<PathBuf> = Vec::new();
    let mut mismatch_refs: Vec<PathBuf> = Vec::new();
    let mut fuzzy = FuzzySpec::default();

    walk_elements(&document, &mut |handle, tag| match tag {
        "link" => {
            let attrs = attr_values(handle);
            let rel = get_attr(&attrs, "rel").unwrap_or("").to_ascii_lowercase();
            let href = get_attr(&attrs, "href").unwrap_or("").to_string();
            let rel_tokens: Vec<&str> = rel.split_whitespace().collect();
            if rel_tokens.contains(&"match") {
                if let Some(p) = resolve_href(&href, html_path, wpt_root) {
                    match_refs.push(p);
                }
            } else if rel_tokens.contains(&"mismatch") {
                if let Some(p) = resolve_href(&href, html_path, wpt_root) {
                    mismatch_refs.push(p);
                }
            } else if rel_tokens.contains(&"stylesheet") {
                // Skip remote stylesheets cleanly; missing local files too.
                if let Some(p) = resolve_href(&href, html_path, wpt_root) {
                    if let Ok(css) = fs::read_to_string(&p) {
                        styles.push(css);
                    }
                }
            }
        }
        "meta" => {
            let attrs = attr_values(handle);
            if get_attr(&attrs, "name")
                .map(|n| n.eq_ignore_ascii_case("fuzzy"))
                .unwrap_or(false)
            {
                fuzzy = parse_fuzzy(get_attr(&attrs, "content").unwrap_or(""));
            }
        }
        "style" => {
            let css = text_content(handle);
            if !css.trim().is_empty() {
                styles.push(css);
            }
        }
        _ => {}
    });

    let mut counter = 0usize;
    let nodes: Vec<Node> = match find_first(&document, "body") {
        Some(body) => element_to_node(&body, &mut counter, 0)
            .map(|n| vec![n])
            .unwrap_or_default(),
        None => match find_first(&document, "html") {
            Some(html_el) => html_el
                .children
                .borrow()
                .iter()
                .filter_map(|c| element_to_node(c, &mut counter, 0))
                .collect(),
            None => Vec::new(),
        },
    };

    let project = Project {
        version: "1.0".to_string(),
        meta: ProjectMeta {
            width: VIEWPORT_W,
            height: VIEWPORT_H,
            fps: 30,
            background: "#ffffff".to_string(),
            root_color: Some(Color::BLACK),
            root_font_size: Some(16.0),
            ..Default::default()
        },
        styles,
        scenes: vec![Scene {
            id: "s1".to_string(),
            duration: Some("1s".to_string()),
            background: None,
            transition: None,
            beats: Vec::new(),
            nodes,
        }],
        ..Default::default()
    };

    Ok(WptDocument {
        path: html_path.to_path_buf(),
        project,
        match_refs,
        mismatch_refs,
        fuzzy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_parses_named_and_shorthand() {
        let named = parse_fuzzy("maxDifference=0-2; totalPixels=0-100");
        assert_eq!(named.max_diff, 2);
        assert_eq!(named.max_pixels, 100);
        let shorthand = parse_fuzzy("0-3;0-42");
        assert_eq!(shorthand.max_diff, 3);
        assert_eq!(shorthand.max_pixels, 42);
        assert_eq!(parse_fuzzy(""), FuzzySpec::default());
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    #[test]
    fn loads_cascade_ref_fixture_metadata() {
        let root = fixtures();
        let doc =
            load_wpt_html(&root.join("ref/cascade-layer-test.html"), &root).expect("load fixture");
        assert_eq!(doc.match_refs.len(), 1);
        assert_eq!(doc.mismatch_refs.len(), 1);
        assert!(doc.match_refs[0].ends_with("cascade-layer-ref.html"));
        // UA sheet + author <style>.
        assert!(doc.project.styles.len() >= 2);
        assert_eq!(doc.project.meta.width, 800);
        assert!(!doc.project.scenes[0].nodes.is_empty());
    }

    #[test]
    fn detects_att_expectations() {
        let root = fixtures();
        let doc =
            load_wpt_html(&root.join("att/flex-row-layout.html"), &root).expect("load att fixture");
        assert!(has_attr_expectations(&doc.project.scenes[0].nodes));
    }
}
