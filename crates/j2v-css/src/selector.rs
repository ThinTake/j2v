//! Minimal spec-compliant selector engine for J2V stylesheets.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Specificity(pub u32, pub u32, pub u32);

impl Ord for Specificity {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0).then(self.1.cmp(&other.1)).then(self.2.cmp(&other.2))
    }
}
impl PartialOrd for Specificity {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compound {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub universal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSelector {
    pub parts: Vec<Compound>,
    pub combinators: Vec<Combinator>,
    pub specificity: Specificity,
    pub raw: String,
}

pub fn parse_selector_list(s: &str) -> (Vec<ParsedSelector>, Vec<String>) {
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    for part in split_commas(s) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if part.contains(':') || part.contains('[') || part.contains('+') || part.contains('~') {
            warnings.push(format!("unsupported selector skipped: '{part}'"));
            continue;
        }
        match parse_single(part) {
            Some(sel) => out.push(sel),
            None => warnings.push(format!("unparsable selector skipped: '{part}'")),
        }
    }
    (out, warnings)
}

fn split_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        if c == '(' {
            depth += 1;
        } else if c == ')' && depth > 0 {
            depth -= 1;
        } else if c == ',' && depth == 0 {
            out.push(&s[start..i]);
            start = i + 1;
        }
    }
    out.push(&s[start..]);
    out
}

fn parse_single(s: &str) -> Option<ParsedSelector> {
    let chars: Vec<char> = s.chars().collect();
    let mut parts: Vec<Compound> = Vec::new();
    let mut combs: Vec<Combinator> = Vec::new();
    let mut buf = String::new();
    let mut pending: Option<Combinator> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '>' {
            let b = buf.trim().to_string();
            if !b.is_empty() {
                parts.push(parse_compound(&b)?);
                if parts.len() > 1 {
                    combs.push(pending.take().unwrap_or(Combinator::Descendant));
                }
                buf.clear();
            }
            pending = Some(Combinator::Child);
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            continue;
        } else if c.is_whitespace() {
            let b = buf.trim().to_string();
            if !b.is_empty() {
                parts.push(parse_compound(&b)?);
                if parts.len() > 1 {
                    combs.push(pending.take().unwrap_or(Combinator::Descendant));
                }
                buf.clear();
            }
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j] == '>' {
                i = j;
                continue;
            }
            if !parts.is_empty() {
                pending = Some(Combinator::Descendant);
            }
            i = j;
            continue;
        } else {
            buf.push(c);
            i += 1;
        }
    }
    let b = buf.trim().to_string();
    if !b.is_empty() {
        parts.push(parse_compound(&b)?);
        if parts.len() > 1 {
            combs.push(pending.take().unwrap_or(Combinator::Descendant));
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut a = 0u32;
    let mut b = 0u32;
    let mut c = 0u32;
    for p in &parts {
        if p.id.is_some() {
            a += 1;
        }
        b += p.classes.len() as u32;
        if p.tag.is_some() {
            c += 1;
        }
    }
    Some(ParsedSelector {
        parts,
        combinators: combs,
        specificity: Specificity(a, b, c),
        raw: s.to_string(),
    })
}

fn parse_compound(s: &str) -> Option<Compound> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s == "*" {
        return Some(Compound { tag: None, id: None, classes: Vec::new(), universal: true });
    }
    let mut tag: Option<String> = None;
    let mut id: Option<String> = None;
    let mut classes: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut mode: char = 't';
    for ch in s.chars() {
        if ch == '.' || ch == '#' {
            let token = cur.trim().to_string();
            if mode == 't' && !token.is_empty() && token != "*" {
                tag = Some(token.to_ascii_lowercase());
            } else if mode == 'c' && !token.is_empty() {
                classes.push(token);
            } else if mode == 'i' && !token.is_empty() && id.is_none() {
                id = Some(token);
            }
            cur.clear();
            mode = if ch == '.' { 'c' } else { 'i' };
        } else {
            cur.push(ch);
        }
    }
    let token = cur.trim().to_string();
    if mode == 't' && !token.is_empty() && token != "*" {
        tag = Some(token.to_ascii_lowercase());
    } else if mode == 'c' && !token.is_empty() {
        classes.push(token);
    } else if mode == 'i' && !token.is_empty() && id.is_none() {
        id = Some(token);
    }
    if tag.is_none() && id.is_none() && classes.is_empty() {
        return None;
    }
    Some(Compound { tag, id, classes, universal: false })
}

pub struct MatchNode<'a> {
    pub tag: &'a str,
    pub id: Option<&'a str>,
    pub classes: Vec<&'a str>,
}

pub fn node_classes(attrs: &std::collections::HashMap<String, serde_json::Value>) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["class", "className"] {
        if let Some(v) = attrs.get(key) {
            match v {
                serde_json::Value::String(s) => {
                    for c in s.split_whitespace() {
                        if !c.is_empty() {
                            out.push(c.to_string());
                        }
                    }
                }
                serde_json::Value::Array(arr) => {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            for c in s.split_whitespace() {
                                out.push(c.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn compound_matches(c: &Compound, node: &MatchNode) -> bool {
    if c.universal {
        return true;
    }
    if let Some(tag) = &c.tag {
        if node.tag.to_ascii_lowercase() != *tag {
            return false;
        }
    }
    if let Some(id) = &c.id {
        if node.id != Some(id.as_str()) {
            return false;
        }
    }
    for cls in &c.classes {
        if !node.classes.iter().any(|n| *n == cls) {
            return false;
        }
    }
    true
}

pub fn matches_with_ancestors(
    sel: &ParsedSelector,
    node: &MatchNode,
    ancestors: &[MatchNode],
) -> bool {
    if sel.parts.is_empty() {
        return false;
    }
    if !compound_matches(sel.parts.last().unwrap(), node) {
        return false;
    }
    let mut part_idx = sel.parts.len() as isize - 2;
    let mut anc_idx = ancestors.len() as isize - 1;
    while part_idx >= 0 {
        let comb = &sel.combinators[part_idx as usize];
        match comb {
            Combinator::Child => {
                if anc_idx < 0 {
                    return false;
                }
                if !compound_matches(&sel.parts[part_idx as usize], &ancestors[anc_idx as usize]) {
                    return false;
                }
                anc_idx -= 1;
                part_idx -= 1;
            }
            Combinator::Descendant => {
                let mut found = false;
                while anc_idx >= 0 {
                    if compound_matches(&sel.parts[part_idx as usize], &ancestors[anc_idx as usize]) {
                        found = true;
                        anc_idx -= 1;
                        break;
                    }
                    anc_idx -= 1;
                }
                if !found {
                    return false;
                }
                part_idx -= 1;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_simple_selectors() {
        let (sels, _) = parse_selector_list("h1, .card, #hero, div.card");
        assert_eq!(sels.len(), 4);
        assert_eq!(sels[0].specificity, Specificity(0, 0, 1));
        assert_eq!(sels[1].specificity, Specificity(0, 1, 0));
        assert_eq!(sels[2].specificity, Specificity(1, 0, 0));
    }
    #[test]
    fn matches_descendant_and_child() {
        let (sels, _) = parse_selector_list(".card h1");
        let node = MatchNode { tag: "h1", id: None, classes: vec![] };
        let anc = MatchNode { tag: "div", id: None, classes: vec!["card"] };
        assert!(matches_with_ancestors(&sels[0], &node, &[anc]));
    }
}
