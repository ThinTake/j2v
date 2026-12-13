//! Immutable flat DOM arena for `parcel_selectors` matching at load time.
//!
//! Built once per `apply_sheets_to_nodes` call in exact pre-order DFS, so
//! Pass 2 can walk `&mut [Node]` in the same order with a cursor. Never
//! used inside the Skia render loop.

use std::collections::HashMap;

use j2v_types::node::Node;
use lightningcss::selector::{Direction, PseudoClass, PseudoElement, SelectorList};
use parcel_selectors::attr::{CaseSensitivity, NamespaceConstraint};
use parcel_selectors::context::MatchingContext;
use parcel_selectors::matching::ElementSelectorFlags;
use parcel_selectors::parser::SelectorImpl;
use parcel_selectors::{Element, OpaqueElement};

// `lightningcss::selector::Selectors` is private; recover it as the `Impl`
// generic of lightningcss's public `SelectorList<'i>` alias via projection.
pub trait SelectorImplOf {
    type Impl;
}

impl<'i, Impl: SelectorImpl<'i>> SelectorImplOf
    for parcel_selectors::SelectorList<'i, Impl>
{
    type Impl = Impl;
}

pub type LightningSelectors = <SelectorList<'static> as SelectorImplOf>::Impl;

#[derive(Debug)]
pub struct DomNodeData {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    /// Stringified attributes (lowercase keys) for `[attr]` matching.
    pub attrs: HashMap<String, String>,
    pub is_empty: bool,
    pub parent: Option<usize>,
    pub prev_sibling: Option<usize>,
    pub next_sibling: Option<usize>,
}

#[derive(Debug, Default)]
pub struct DomArena {
    pub nodes: Vec<DomNodeData>,
    /// Direct element children per node index (parallel to `nodes`),
    /// populated by `from_nodes`; used by `:has()` / `:nth-*(of S)`.
    pub children: Vec<Vec<usize>>,
}

impl DomArena {
    pub fn from_nodes(roots: &[Node]) -> Self {
        let mut arena = DomArena::default();
        build_slice(roots, None, &mut arena);
        arena
    }

    /// Direct element children of `index` (empty for leaves/out-of-range).
    pub fn children(&self, index: usize) -> &[usize] {
        self.children.get(index).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

/// Whether `node` is a synthesized `::before`/`::after` virtual node
/// (tagged at synthesis time in `cascade.rs`).
pub fn is_pseudo_node(node: &Node) -> bool {
    node.attrs.get("_pseudo").is_some()
}

fn build_slice(slice: &[Node], parent: Option<usize>, arena: &mut DomArena) {
    let mut prev_idx: Option<usize> = None;
    for node in slice {
        // Synthesized pseudo-nodes are invisible to selector matching:
        // skipping them here keeps `:first-child`/`:nth-child`/`:empty`
        // and sibling combinators seeing only real author nodes, even on
        // a second cascade pass over a tree that already has them.
        if is_pseudo_node(node) {
            continue;
        }
        let idx = arena.nodes.len();
        if let Some(p) = prev_idx {
            arena.nodes[p].next_sibling = Some(idx);
        }
        let classes = crate::selector::node_classes(&node.attrs);
        let mut attrs: HashMap<String, String> = HashMap::new();
        for (k, v) in &node.attrs {
            let key = k.to_ascii_lowercase();
            match v {
                serde_json::Value::String(s) => {
                    attrs.insert(key, s.clone());
                }
                serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
                    attrs.insert(key, v.to_string());
                }
                serde_json::Value::Array(arr)
                    if key == "class" || k == "className" =>
                {
                    let joined = arr
                        .iter()
                        .filter_map(|item| item.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    if !joined.is_empty() {
                        attrs.insert(key, joined);
                    }
                }
                _ => {}
            }
        }
        if let Some(id) = &node.id {
            attrs.insert("id".to_string(), id.clone());
        }
        if let Some(role) = &node.role {
            attrs.insert("role".to_string(), role.clone());
        }
        if let Some(surface) = &node.surface {
            attrs.insert("surface".to_string(), surface.clone());
        }
        if let Some(slot) = &node.slot {
            attrs.insert("slot".to_string(), slot.clone());
        }
        if !classes.is_empty() {
            attrs.insert("class".to_string(), classes.join(" "));
        }
        let has_real_child = node.children.iter().any(|c| !is_pseudo_node(c));
        let is_empty =
            !has_real_child && node.content.as_deref().map_or(true, |c| c.is_empty());
        arena.nodes.push(DomNodeData {
            tag: node.tag.to_ascii_lowercase(),
            id: node.id.clone(),
            classes,
            attrs,
            is_empty,
            parent,
            prev_sibling: prev_idx,
            next_sibling: None,
        });
        arena.children.push(Vec::new());
        if let Some(p) = parent {
            if let Some(siblings) = arena.children.get_mut(p) {
                siblings.push(idx);
            }
        }
        build_slice(&node.children, Some(idx), arena);
        prev_idx = Some(idx);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DomElement<'a> {
    pub arena: &'a DomArena,
    pub index: usize,
}

impl DomElement<'_> {
    fn data(&self) -> &DomNodeData {
        &self.arena.nodes[self.index]
    }

    fn at(arena: &DomArena, index: usize) -> DomElement<'_> {
        DomElement { arena, index }
    }
}

impl<'i> Element<'i> for DomElement<'_> {
    type Impl = LightningSelectors;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(&self.arena.nodes[self.index])
    }

    fn parent_element(&self) -> Option<Self> {
        self.data().parent.map(|i| Self::at(self.arena, i))
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.data().prev_sibling.map(|i| Self::at(self.arena, i))
    }

    fn next_sibling_element(&self) -> Option<Self> {
        self.data().next_sibling.map(|i| Self::at(self.arena, i))
    }

    fn is_html_element_in_html_document(&self) -> bool {
        true
    }

    fn has_local_name(
        &self,
        local_name: &lightningcss::values::ident::Ident<'i>,
    ) -> bool {
        let want: &str = local_name.as_ref();
        self.data().tag.eq_ignore_ascii_case(want)
    }

    fn has_namespace(&self, ns: &lightningcss::values::string::CowArcStr<'i>) -> bool {
        let ns_str: &str = ns.as_ref();
        ns_str.is_empty()
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.data().tag == other.data().tag
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&lightningcss::values::string::CowArcStr<'i>>,
        local_name: &lightningcss::values::ident::Ident<'i>,
        operation: &parcel_selectors::attr::AttrSelectorOperation<
            &lightningcss::values::string::CSSString<'i>,
        >,
    ) -> bool {
        let ns_ok = match ns {
            NamespaceConstraint::Any => true,
            NamespaceConstraint::Specific(url) => {
                let url_str: &str = url.as_ref();
                url_str.is_empty()
            }
        };
        if !ns_ok {
            return false;
        }
        let want: &str = local_name.as_ref();
        let key = want.to_ascii_lowercase();
        match self.data().attrs.get(&key) {
            Some(val) => operation.eval_str(val),
            None => false,
        }
    }

    fn match_non_ts_pseudo_class<F>(
        &self,
        pc: &PseudoClass<'i>,
        _context: &mut MatchingContext<'_, 'i, LightningSelectors>,
        _flags_setter: &mut F,
    ) -> bool
    where
        F: FnMut(&Self, ElementSelectorFlags),
    {
        // `parcel_selectors` handles `:root`/`:empty` via `Component::Root`/
        // `Component::Empty` + `is_root()`/`is_empty()` below, not here.
        // Everything except `:dir()` was rejected at compile time (see
        // `selector::compile_selector_list`); keep `false` for safety.
        match pc {
            PseudoClass::Dir { direction } => {
                let want = match direction {
                    Direction::Ltr => "ltr",
                    Direction::Rtl => "rtl",
                };
                self.data()
                    .attrs
                    .get("dir")
                    .is_some_and(|v| v.eq_ignore_ascii_case(want))
            }
            _ => false,
        }
    }

    fn match_pseudo_element(
        &self,
        _pe: &PseudoElement<'i>,
        _context: &mut MatchingContext<'_, 'i, LightningSelectors>,
    ) -> bool {
        false
    }

    fn is_link(&self) -> bool {
        self.data().tag == "a" && self.data().attrs.contains_key("href")
    }

    fn is_html_slot_element(&self) -> bool {
        self.data().tag == "slot"
    }

    fn has_id(
        &self,
        id: &lightningcss::values::ident::Ident<'i>,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let want: &str = id.as_ref();
        self.data()
            .id
            .as_deref()
            .is_some_and(|v| case_sensitivity.eq(v.as_bytes(), want.as_bytes()))
    }

    fn has_class(
        &self,
        name: &lightningcss::values::ident::Ident<'i>,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let want: &str = name.as_ref();
        self.data()
            .classes
            .iter()
            .any(|c| case_sensitivity.eq(c.as_bytes(), want.as_bytes()))
    }

    fn imported_part(
        &self,
        _name: &lightningcss::values::ident::Ident<'i>,
    ) -> Option<lightningcss::values::ident::Ident<'i>> {
        None
    }

    fn is_part(&self, _name: &lightningcss::values::ident::Ident<'i>) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        self.data().is_empty
    }

    fn is_root(&self) -> bool {
        self.data().parent.is_none()
    }
}
