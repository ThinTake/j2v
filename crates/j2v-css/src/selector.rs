//! Selector compilation via `lightningcss` / `parcel_selectors`.
//!
//! Compiled selectors are stored as owned `{ raw, specificity, pseudo }`
//! triples — never as borrowed `SelectorList<'i>` — so `CompiledSheet` stays
//! `'static`. Cascade re-parses `raw` once per `apply_sheets_to_nodes` call;
//! for `::before`/`::after` rules `raw` is the originating selector with the
//! trailing pseudo-element stripped, and `pseudo` says which virtual node to
//! synthesize from the matched element.

use lightningcss::printer::PrinterOptions;
use lightningcss::selector::{Component, PseudoClass, PseudoElement, Selector, SelectorList};
use lightningcss::stylesheet::ParserOptions;
use lightningcss::traits::{ParseWithOptions, ToCss};

/// Which generated-content pseudo-element a selector targets, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoTarget {
    Before,
    After,
}

impl PseudoTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            PseudoTarget::Before => "before",
            PseudoTarget::After => "after",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSelector {
    /// Canonical CSS representation of one selector (no top-level commas).
    /// For `::before`/`::after` selectors the trailing pseudo-element is
    /// stripped so this is the originating element's selector.
    pub raw: String,
    /// Exact packed specificity from `parcel_selectors::parser::Selector::specificity()`,
    /// including `(0, 0, 1)` for a `::before`/`::after` pseudo-element.
    pub specificity: u32,
    /// `Some(Before)`/`Some(After)` for generated-content rules, else `None`.
    pub pseudo: Option<PseudoTarget>,
}

pub fn compile_selector_list_str(s: &str) -> (Vec<CompiledSelector>, Vec<String>) {
    match SelectorList::parse_string_with_options(s, ParserOptions::default()) {
        Ok(list) => compile_selector_list(&list),
        Err(_) => (
            Vec::new(),
            vec![format!("unparsable selector skipped: '{s}'")],
        ),
    }
}

pub fn compile_selector_list(
    list: &SelectorList<'_>,
) -> (Vec<CompiledSelector>, Vec<String>) {
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    for sel in &list.0 {
        let raw = match sel.to_css_string(PrinterOptions::default()) {
            Ok(raw) => raw,
            Err(_) => {
                warnings.push("unparsable selector skipped".to_string());
                continue;
            }
        };
        match classify(sel, true) {
            Ok(pseudo) => match strip_pseudo_suffix(&raw, pseudo) {
                Some(stripped) => out.push(CompiledSelector {
                    raw: stripped,
                    specificity: sel.specificity(),
                    pseudo,
                }),
                None => warnings.push(format!(
                    "unsupported pseudo-element selector skipped: '{raw}'"
                )),
            },
            Err(Rejection::PseudoElement) => warnings.push(format!(
                "unsupported pseudo-element selector skipped: '{raw}'"
            )),
            Err(Rejection::Interactive) => warnings.push(format!(
                "unsupported interactive/dynamic pseudo-class skipped: '{raw}'"
            )),
        }
    }
    (out, warnings)
}

enum Rejection {
    PseudoElement,
    Interactive,
}

/// Classifies a selector: `Ok(pseudo)` for a supported selector (with the
/// trailing `::before`/`::after` target, if any), `Err` for a selector to
/// skip with a diagnostic. Pseudo-elements nested inside functional
/// pseudo-classes (`:is()`, `:not()`, …) are unsupported.
fn classify(sel: &Selector<'_>, allow_pseudo: bool) -> Result<Option<PseudoTarget>, Rejection> {
    let mut found: Option<PseudoTarget> = None;
    for component in sel.iter_raw_match_order() {
        match component {
            Component::PseudoElement(pe) => {
                let target = match pe {
                    PseudoElement::Before => PseudoTarget::Before,
                    PseudoElement::After => PseudoTarget::After,
                    _ => return Err(Rejection::PseudoElement),
                };
                if !allow_pseudo || found.is_some() {
                    return Err(Rejection::PseudoElement);
                }
                found = Some(target);
            }
            Component::Slotted(_) | Component::Part(_) => {
                return Err(Rejection::PseudoElement);
            }
            Component::NonTSPseudoClass(pc) => {
                if !matches!(pc, PseudoClass::Dir { .. }) {
                    return Err(Rejection::Interactive);
                }
            }
            Component::Negation(sels)
            | Component::Is(sels)
            | Component::Where(sels)
            | Component::Has(sels)
            | Component::Any(_, sels) => {
                for inner in sels.iter() {
                    classify(inner, false)?;
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

/// Strips the trailing `::before`/`::after` (or legacy single-colon form,
/// which is how `lightningcss` serializes them) from `raw`. Returns `None`
/// when a pseudo-element is present but not trailing. A bare `::before`
/// becomes `*`; a descendant ` .a ::before` becomes `.a *`.
fn strip_pseudo_suffix(raw: &str, pseudo: Option<PseudoTarget>) -> Option<String> {
    let Some(target) = pseudo else {
        return Some(raw.to_string());
    };
    let trimmed = raw.trim_end();
    let suffixes: &[&str] = match target {
        PseudoTarget::Before => &["::before", ":before"],
        PseudoTarget::After => &["::after", ":after"],
    };
    for suffix in suffixes {
        if trimmed.len() >= suffix.len()
            && trimmed[trimmed.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            let before = &trimmed[..trimmed.len() - suffix.len()];
            if before.is_empty() {
                return Some("*".to_string());
            }
            if before.ends_with(|c: char| c.is_whitespace()) {
                let core = before.trim_end();
                if core.is_empty() {
                    return Some("*".to_string());
                }
                return Some(format!("{core} *"));
            }
            return Some(before.to_string());
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_selectors() {
        let (sels, warnings) = compile_selector_list_str("h1, .card, #hero, div.card");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(sels.len(), 4);
        // parcel packs specificity as `a << 20 | b << 10 | c`.
        assert_eq!(sels[0].specificity, 1);
        assert_eq!(sels[1].specificity, 1 << 10);
        assert_eq!(sels[2].specificity, 1 << 20);
        assert_eq!(sels[0].raw, "h1");
        assert_eq!(sels[3].raw, "div.card");
        assert!(sels.iter().all(|s| s.pseudo.is_none()));
    }

    #[test]
    fn allows_before_after_with_stripped_raw_and_full_specificity() {
        let (sels, warnings) = compile_selector_list_str(
            ".card::before, .card:first-child::after, .card:before, ::after",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(sels.len(), 4);
        assert_eq!(sels[0].raw, ".card");
        assert_eq!(sels[0].pseudo, Some(PseudoTarget::Before));
        assert_eq!(sels[0].specificity, (1 << 10) | 1);
        assert_eq!(sels[1].raw, ".card:first-child");
        assert_eq!(sels[1].pseudo, Some(PseudoTarget::After));
        assert_eq!(sels[1].specificity, (2 << 10) | 1);
        assert_eq!(sels[2].raw, ".card");
        assert_eq!(sels[2].pseudo, Some(PseudoTarget::Before));
        assert_eq!(sels[3].raw, "*");
        assert_eq!(sels[3].pseudo, Some(PseudoTarget::After));
        assert_eq!(sels[3].specificity, 1);
    }

    #[test]
    fn rejects_interactive_and_unsupported_pseudo_element_selectors() {
        let (sels, warnings) = compile_selector_list_str(
            ".card:hover, .card::first-line, .card::marker, .card",
        );
        assert_eq!(sels.len(), 1);
        assert_eq!(sels[0].raw, ".card");
        assert_eq!(sels[0].pseudo, None);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(warnings[0].contains("interactive/dynamic"), "{warnings:?}");
        assert!(warnings[1].contains("pseudo-element"), "{warnings:?}");
        assert!(warnings[2].contains("pseudo-element"), "{warnings:?}");
    }
}
