use std::collections::HashMap;

pub type XmlNodeId = usize;

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

#[derive(Debug, Clone)]
pub struct CssRule {
    pub specificity: (u32, u32, u32),
    pub id_match: Option<String>,
    pub class_matches: Vec<String>,
    pub tag_match: Option<String>,
    pub decls: Vec<(String, String)>,
}

/// Owned XML DOM arena for an animated SVG document.
///
/// SMIL animation elements (`<animate>`, `<set>`, `<animateColor>`,
/// `<animateTransform>`, `<animateMotion>`) are stripped from the rendered DOM
/// tree and captured as [`RawSmilElement`] records during the single initial
/// `roxmltree` parse.
#[derive(Debug, Clone)]
pub struct SvgXmlDom {
    pub nodes: Vec<XmlNode>,
    pub root: XmlNodeId,
    pub id_map: HashMap<String, XmlNodeId>,
    /// Preserved raw `d` strings of `<path id="...">` elements (including inside `<defs>`)
    /// so `<animateMotion><mpath xlink:href="#id"/></animateMotion>` can resolve them directly.
    pub path_defs: HashMap<String, String>,
    /// Simple stylesheet rules extracted from `<style>` elements for CSS
    /// property precedence & underlying value lookup (§19.2.5).
    pub style_rules: Vec<CssRule>,
}

#[derive(Debug, Clone)]
pub struct XmlNode {
    pub parent: Option<XmlNodeId>,
    pub tag: String,
    pub ns_prefix: Option<String>,
    pub ns_decls: Vec<(Option<String>, String)>,
    pub attrs: Vec<(String, String)>,
    pub inline_style: Vec<(String, String)>,
    pub text: Option<String>,
    pub children: Vec<XmlNodeId>,
    pub is_smil_stripped: bool,
}

/// Raw SMIL element extracted during DOM construction.
#[derive(Debug, Clone)]
pub struct RawSmilElement {
    pub tag: String,
    pub parent_id: Option<XmlNodeId>,
    pub doc_order: usize,
    pub attrs: HashMap<String, String>,
    pub mpath_href: Option<String>,
}

/// Per-element overrides evaluated for a single timestamp.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ElementOverride {
    /// XML attribute overrides (applied to XML attributes; removes conflicting
    /// inline style declarations if `clear_inline_style` is set).
    pub attrs: Vec<(String, String)>,
    /// CSS inline `style="..."` property overrides (replaces existing keys or appends).
    pub style_props: Vec<(String, String)>,
    /// Inline style property names to remove (e.g., when animating via XML attr).
    pub remove_style_props: Vec<String>,
}

pub type NodeOverrides = HashMap<XmlNodeId, ElementOverride>;

impl XmlNode {
    /// Looks up a base XML attribute or inline style value on this element.
    pub fn get_effective_attr(&self, name: &str) -> Option<&str> {
        // Inline style takes CSS precedence over XML presentation attributes.
        if is_css_presentation_attr(name) {
            if let Some((_, val)) = self
                .inline_style
                .iter()
                .rev()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
            {
                return Some(val.as_str());
            }
        }
        self.attrs
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn get_xml_attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn get_style_prop(&self, name: &str) -> Option<&str> {
        self.inline_style
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

impl SvgXmlDom {
    /// Parses SVG bytes into an [`SvgXmlDom`] and returns any extracted SMIL elements.
    pub fn parse(bytes: &[u8]) -> Result<(Self, Vec<RawSmilElement>), String> {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| format!("SVG is not valid UTF-8: {}", e))?;
        let text = text.trim_start_matches('\u{feff}');
        let doc = roxmltree::Document::parse_with_options(
            text,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .map_err(|e| format!("Failed to parse SVG XML: {}", e))?;

        let mut dom = Self {
            nodes: Vec::new(),
            root: 0,
            id_map: HashMap::new(),
            path_defs: HashMap::new(),
            style_rules: Vec::new(),
        };
        let mut smil_elements = Vec::new();
        let root_elem = doc.root_element();
        let mut ns_stack: Vec<(Option<String>, String)> = Vec::new();
        dom.root = dom.build_node(root_elem, None, &mut ns_stack, &mut smil_elements);

        Ok((dom, smil_elements))
    }

    /// Looks up the highest-precedence CSS rule declaration matching `node_id` for `prop`.
    pub fn get_css_rule_prop(&self, node_id: XmlNodeId, prop: &str) -> Option<&str> {
        let node = self.nodes.get(node_id)?;
        let node_id_attr = node.get_xml_attr("id");
        let node_classes: Vec<&str> = node
            .get_xml_attr("class")
            .map(|c| c.split_ascii_whitespace().collect())
            .unwrap_or_default();

        let mut best: Option<((u32, u32, u32), usize, &str)> = None;
        for (rule_idx, rule) in self.style_rules.iter().enumerate() {
            if let Some(ref req_id) = rule.id_match {
                if node_id_attr != Some(req_id.as_str()) {
                    continue;
                }
            }
            if let Some(ref req_tag) = rule.tag_match {
                if node.tag != *req_tag {
                    continue;
                }
            }
            if !rule
                .class_matches
                .iter()
                .all(|rc| node_classes.iter().any(|nc| nc == rc))
            {
                continue;
            }
            if let Some((_, val)) = rule
                .decls
                .iter()
                .rev()
                .find(|(k, _)| k.eq_ignore_ascii_case(prop))
            {
                let candidate = (rule.specificity, rule_idx, val.as_str());
                let replace = match best {
                    None => true,
                    Some((b_spec, b_idx, _)) => {
                        candidate.0 > b_spec || (candidate.0 == b_spec && candidate.1 > b_idx)
                    }
                };
                if replace {
                    best = Some(candidate);
                }
            }
        }
        best.map(|(_, _, val)| val)
    }

    /// Resolves an element's CSS-only property (inline `style=""` -> `<style>` rules).
    pub fn get_css_only_prop(&self, node_id: XmlNodeId, name: &str) -> Option<&str> {
        let node = self.nodes.get(node_id)?;
        if let Some(v) = node.get_style_prop(name) {
            return Some(v);
        }
        self.get_css_rule_prop(node_id, name)
    }

    /// Resolves effective property on `node_id` alone (inline style -> `<style>` -> XML attr).
    pub fn get_effective_attr_on_node(&self, node_id: XmlNodeId, name: &str) -> Option<&str> {
        let node = self.nodes.get(node_id)?;
        if is_css_presentation_attr(name) {
            if let Some(v) = node.get_style_prop(name) {
                return Some(v);
            }
            if let Some(v) = self.get_css_rule_prop(node_id, name) {
                return Some(v);
            }
        }
        node.get_xml_attr(name)
    }

    fn build_node(
        &mut self,
        node: roxmltree::Node<'_, '_>,
        parent_id: Option<XmlNodeId>,
        ns_stack: &mut Vec<(Option<String>, String)>,
        smil_elements: &mut Vec<RawSmilElement>,
    ) -> XmlNodeId {
        if node.is_text() {
            let id = self.nodes.len();
            self.nodes.push(XmlNode {
                parent: parent_id,
                tag: String::new(),
                ns_prefix: None,
                ns_decls: Vec::new(),
                attrs: Vec::new(),
                inline_style: Vec::new(),
                text: Some(node.text().unwrap_or_default().to_string()),
                children: Vec::new(),
                is_smil_stripped: false,
            });
            return id;
        }

        let tag_name = node.tag_name();
        let local_tag = tag_name.name();
        let is_svg_or_no_ns = matches!(tag_name.namespace(), None | Some(SVG_NS));
        if is_svg_or_no_ns && is_smil_tag(local_tag) {
            let doc_order = smil_elements.len();
            let mut attrs = HashMap::new();
            for attr in node.attributes() {
                let key = format_attr_key(&node, &attr);
                attrs.insert(key, attr.value().to_string());
                // Also store normalized `href` if `xlink:href` was used so lookups are uniform.
                if attr.name() == "href"
                    && matches!(attr.namespace(), Some(XLINK_NS) | None)
                    && !attrs.contains_key("href")
                {
                    attrs.insert("href".to_string(), attr.value().to_string());
                }
            }
            let mpath_href = node
                .children()
                .find(|c| c.is_element() && c.tag_name().name() == "mpath")
                .and_then(|mp| {
                    mp.attribute((XLINK_NS, "href"))
                        .or_else(|| mp.attribute("href"))
                        .map(str::to_string)
                });
            smil_elements.push(RawSmilElement {
                tag: local_tag.to_string(),
                parent_id,
                doc_order,
                attrs,
                mpath_href,
            });
            let id = self.nodes.len();
            self.nodes.push(XmlNode {
                parent: parent_id,
                tag: local_tag.to_string(),
                ns_prefix: None,
                ns_decls: Vec::new(),
                attrs: Vec::new(),
                inline_style: Vec::new(),
                text: None,
                children: Vec::new(),
                is_smil_stripped: true,
            });
            return id;
        }

        let ns_prev_len = ns_stack.len();
        let mut ns_decls = Vec::new();
        for ns in node.namespaces() {
            let prefix = ns.name().map(str::to_string);
            if prefix.as_deref() == Some("xml") {
                continue;
            }
            let uri = ns.uri().to_string();
            let already_active = ns_stack
                .iter()
                .rev()
                .find(|(p, _)| *p == prefix)
                .is_some_and(|(_, u)| *u == uri);
            if !already_active {
                ns_decls.push((prefix.clone(), uri.clone()));
                ns_stack.push((prefix, uri));
            }
        }

        let ns_prefix = tag_name.namespace().and_then(|uri| {
            let active_default = ns_stack
                .iter()
                .rev()
                .find(|(p, _)| p.is_none())
                .map(|(_, u)| u.as_str());
            if active_default == Some(uri) {
                None
            } else {
                node.lookup_prefix(uri).map(str::to_string)
            }
        });

        let mut attrs = Vec::new();
        let mut inline_style = Vec::new();
        let mut elem_id: Option<String> = None;
        let mut path_d: Option<String> = None;

        for attr in node.attributes() {
            let key = format_attr_key(&node, &attr);
            let value = attr.value();
            if key == "style" {
                inline_style = parse_inline_style(value);
            } else {
                if key == "id" && !value.is_empty() {
                    elem_id = Some(value.to_string());
                }
                if local_tag == "path" && key == "d" {
                    path_d = Some(value.to_string());
                }
                attrs.push((key, value.to_string()));
            }
        }

        let id = self.nodes.len();
        self.nodes.push(XmlNode {
            parent: parent_id,
            tag: local_tag.to_string(),
            ns_prefix,
            ns_decls,
            attrs,
            inline_style,
            text: None,
            children: Vec::new(),
            is_smil_stripped: false,
        });

        if let Some(eid) = elem_id {
            if let Some(d) = path_d {
                self.path_defs.insert(eid.clone(), d);
            }
            self.id_map.insert(eid, id);
        }

        let mut child_ids = Vec::new();
        let mut style_text = if local_tag == "style" {
            Some(String::new())
        } else {
            None
        };
        for child in node.children() {
            if child.is_element() || child.is_text() {
                if let (Some(st), Some(t)) = (style_text.as_mut(), child.text()) {
                    st.push_str(t);
                }
                let child_id = self.build_node(child, Some(id), ns_stack, smil_elements);
                if !self.nodes[child_id].is_smil_stripped {
                    child_ids.push(child_id);
                }
            }
        }
        if let Some(css) = style_text {
            parse_stylesheet(&css, &mut self.style_rules);
        }
        self.nodes[id].children = child_ids;
        ns_stack.truncate(ns_prev_len);
        id
    }

    /// Serializes the DOM into `buf`, applying per-node attribute and inline-style
    /// overrides directly without intermediate XML writer allocations.
    pub fn serialize_with_overrides(&self, overrides: &NodeOverrides, buf: &mut Vec<u8>) {
        buf.clear();
        self.serialize_node(self.root, overrides, buf);
    }

    fn serialize_node(&self, id: XmlNodeId, overrides: &NodeOverrides, buf: &mut Vec<u8>) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        if node.is_smil_stripped {
            return;
        }
        if let Some(ref text) = node.text {
            push_escaped_text(buf, text);
            return;
        }

        buf.push(b'<');
        if let Some(ref prefix) = node.ns_prefix {
            buf.extend_from_slice(prefix.as_bytes());
            buf.push(b':');
        }
        buf.extend_from_slice(node.tag.as_bytes());

        for (prefix, uri) in &node.ns_decls {
            buf.extend_from_slice(b" xmlns");
            if let Some(p) = prefix {
                buf.push(b':');
                buf.extend_from_slice(p.as_bytes());
            }
            buf.extend_from_slice(b"=\"");
            push_escaped_attr(buf, uri);
            buf.push(b'"');
        }

        let ov = overrides.get(&id);

        // Emit base XML attrs, substituting any overridden values in place.
        for (k, v) in &node.attrs {
            let val = ov
                .and_then(|o| o.attrs.iter().rev().find(|(ak, _)| ak == k).map(|(_, av)| av.as_str()))
                .unwrap_or(v.as_str());
            buf.push(b' ');
            buf.extend_from_slice(k.as_bytes());
            buf.extend_from_slice(b"=\"");
            push_escaped_attr(buf, val);
            buf.push(b'"');
        }

        // Emit any newly added XML attrs not present on the base node.
        if let Some(ov) = ov {
            for (k, v) in &ov.attrs {
                if !node.attrs.iter().any(|(bk, _)| bk == k) {
                    buf.push(b' ');
                    buf.extend_from_slice(k.as_bytes());
                    buf.extend_from_slice(b"=\"");
                    push_escaped_attr(buf, v);
                    buf.push(b'"');
                }
            }
        }

        // Merge inline style declarations with CSS style overrides.
        let has_style = !node.inline_style.is_empty()
            || ov.is_some_and(|o| !o.style_props.is_empty());
        if has_style {
            let mut merged_style: Vec<(&str, &str)> = Vec::with_capacity(
                node.inline_style.len() + ov.map_or(0, |o| o.style_props.len()),
            );
            for (k, v) in &node.inline_style {
                if ov.is_some_and(|o| {
                    o.remove_style_props
                        .iter()
                        .any(|rk| rk.eq_ignore_ascii_case(k))
                }) {
                    continue;
                }
                if let Some((_, ov_val)) = ov.and_then(|o| {
                    o.style_props
                        .iter()
                        .rev()
                        .find(|(sk, _)| sk.eq_ignore_ascii_case(k))
                }) {
                    if let Some(existing) = merged_style
                        .iter_mut()
                        .find(|(mk, _)| mk.eq_ignore_ascii_case(k))
                    {
                        existing.1 = ov_val.as_str();
                    } else {
                        merged_style.push((k.as_str(), ov_val.as_str()));
                    }
                } else if let Some(existing) = merged_style
                    .iter_mut()
                    .find(|(mk, _)| mk.eq_ignore_ascii_case(k))
                {
                    existing.1 = v.as_str();
                } else {
                    merged_style.push((k.as_str(), v.as_str()));
                }
            }
            if let Some(ov) = ov {
                for (k, v) in &ov.style_props {
                    if !merged_style
                        .iter()
                        .any(|(mk, _)| mk.eq_ignore_ascii_case(k))
                    {
                        merged_style.push((k.as_str(), v.as_str()));
                    }
                }
            }

            if !merged_style.is_empty() {
                buf.extend_from_slice(b" style=\"");
                for (idx, (k, v)) in merged_style.iter().enumerate() {
                    if idx > 0 {
                        buf.push(b';');
                    }
                    push_escaped_attr(buf, k);
                    buf.push(b':');
                    push_escaped_attr(buf, v);
                }
                buf.push(b'"');
            }
        }

        if node.children.is_empty() {
            buf.extend_from_slice(b"/>");
        } else {
            buf.push(b'>');
            for &child_id in &node.children {
                self.serialize_node(child_id, overrides, buf);
            }
            buf.extend_from_slice(b"</");
            if let Some(ref prefix) = node.ns_prefix {
                buf.extend_from_slice(prefix.as_bytes());
                buf.push(b':');
            }
            buf.extend_from_slice(node.tag.as_bytes());
            buf.push(b'>');
        }
    }
}

fn is_smil_tag(local: &str) -> bool {
    matches!(
        local,
        "animate" | "animateColor" | "animateTransform" | "animateMotion" | "set"
    )
}

fn format_attr_key(node: &roxmltree::Node<'_, '_>, attr: &roxmltree::Attribute<'_, '_>) -> String {
    match attr.namespace() {
        Some(XML_NS) => format!("xml:{}", attr.name()),
        Some(uri) => {
            if let Some(prefix) = node.lookup_prefix(uri) {
                format!("{}:{}", prefix, attr.name())
            } else if uri == XLINK_NS {
                format!("xlink:{}", attr.name())
            } else {
                attr.name().to_string()
            }
        }
        None => attr.name().to_string(),
    }
}

pub fn parse_inline_style(style: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut paren_depth = 0u32;
    let mut quote: Option<u8> = None;
    let bytes = style.as_bytes();

    for (i, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b';' if paren_depth == 0 => {
                push_style_decl(&style[start..i], &mut out);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < style.len() {
        push_style_decl(&style[start..], &mut out);
    }
    out
}

fn push_style_decl(decl: &str, out: &mut Vec<(String, String)>) {
    let trimmed = decl.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some((prop, val)) = trimmed.split_once(':') {
        let prop = prop.trim().to_ascii_lowercase();
        let val = val.trim().to_string();
        if !prop.is_empty() {
            if let Some(existing) = out.iter_mut().find(|(k, _)| *k == prop) {
                existing.1 = val;
            } else {
                out.push((prop, val));
            }
        }
    }
}

fn push_escaped_attr(buf: &mut Vec<u8>, s: &str) {
    for b in s.bytes() {
        match b {
            b'&' => buf.extend_from_slice(b"&amp;"),
            b'<' => buf.extend_from_slice(b"&lt;"),
            b'>' => buf.extend_from_slice(b"&gt;"),
            b'"' => buf.extend_from_slice(b"&quot;"),
            _ => buf.push(b),
        }
    }
}

fn push_escaped_text(buf: &mut Vec<u8>, s: &str) {
    for b in s.bytes() {
        match b {
            b'&' => buf.extend_from_slice(b"&amp;"),
            b'<' => buf.extend_from_slice(b"&lt;"),
            b'>' => buf.extend_from_slice(b"&gt;"),
            _ => buf.push(b),
        }
    }
}

/// Returns `true` if `name` is an SVG presentation attribute that can also
/// appear as a CSS property inside `style="..."`.
pub fn is_css_presentation_attr(name: &str) -> bool {
    matches!(
        name,
        "alignment-baseline"
            | "baseline-shift"
            | "clip-path"
            | "clip-rule"
            | "color"
            | "color-interpolation"
            | "color-interpolation-filters"
            | "color-rendering"
            | "cursor"
            | "direction"
            | "display"
            | "dominant-baseline"
            | "fill"
            | "fill-opacity"
            | "fill-rule"
            | "filter"
            | "flood-color"
            | "flood-opacity"
            | "font-family"
            | "font-size"
            | "font-size-adjust"
            | "font-stretch"
            | "font-style"
            | "font-variant"
            | "font-weight"
            | "image-rendering"
            | "letter-spacing"
            | "lighting-color"
            | "marker-end"
            | "marker-mid"
            | "marker-start"
            | "mask"
            | "opacity"
            | "overflow"
            | "paint-order"
            | "pointer-events"
            | "shape-rendering"
            | "stop-color"
            | "stop-opacity"
            | "stroke"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-opacity"
            | "stroke-width"
            | "text-anchor"
            | "text-decoration"
            | "text-rendering"
            | "unicode-bidi"
            | "vector-effect"
            | "visibility"
            | "word-spacing"
            | "writing-mode"
    )
}

/// Returns `true` if SVG CSS/presentation property `name` inherits down the `<g>` tree (§19.2.9).
pub fn is_inherited_svg_attr(name: &str) -> bool {
    matches!(
        name,
        "color"
            | "color-interpolation"
            | "color-interpolation-filters"
            | "color-rendering"
            | "cursor"
            | "direction"
            | "fill"
            | "fill-opacity"
            | "fill-rule"
            | "font-family"
            | "font-size"
            | "font-size-adjust"
            | "font-stretch"
            | "font-style"
            | "font-variant"
            | "font-weight"
            | "image-rendering"
            | "letter-spacing"
            | "marker-end"
            | "marker-mid"
            | "marker-start"
            | "paint-order"
            | "pointer-events"
            | "shape-rendering"
            | "stroke"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-opacity"
            | "stroke-width"
            | "text-anchor"
            | "text-rendering"
            | "visibility"
            | "word-spacing"
            | "writing-mode"
    )
}

fn strip_css_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn parse_stylesheet(raw: &str, out: &mut Vec<CssRule>) {
    let clean = strip_css_comments(raw);
    let mut rest = clean.as_str();
    while let Some(open) = rest.find('{') {
        let sel_str = rest[..open].trim();
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            break;
        };
        let body = &after_open[..close];
        rest = &after_open[close + 1..];

        if sel_str.starts_with('@') {
            continue;
        }
        let decls = parse_inline_style(body);
        if decls.is_empty() {
            continue;
        }
        for sel in sel_str.split(',') {
            if let Some(mut rule) = parse_simple_selector(sel.trim()) {
                rule.decls = decls.clone();
                out.push(rule);
            }
        }
    }
}

fn parse_simple_selector(sel: &str) -> Option<CssRule> {
    if sel.is_empty() || sel.contains([' ', '>', '+', '~', ':', '[']) {
        return None;
    }
    let mut id_match: Option<String> = None;
    let mut class_matches: Vec<String> = Vec::new();
    let mut tag_match: Option<String> = None;

    let bytes = sel.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let kind = bytes[i];
        let start = if kind == b'#' || kind == b'.' {
            i += 1;
            i
        } else {
            i
        };
        while i < bytes.len() && bytes[i] != b'#' && bytes[i] != b'.' {
            i += 1;
        }
        let token = &sel[start..i];
        if token.is_empty() {
            return None;
        }
        if kind == b'#' {
            id_match = Some(token.to_string());
        } else if kind == b'.' {
            class_matches.push(token.to_string());
        } else if token != "*" {
            tag_match = Some(token.to_string());
        }
    }

    let specificity = (
        u32::from(id_match.is_some()),
        class_matches.len() as u32,
        u32::from(tag_match.is_some()),
    );
    Some(CssRule {
        specificity,
        id_match,
        class_matches,
        tag_match,
        decls: Vec::new(),
    })
}
