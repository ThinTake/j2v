//! Selector compilation via `lightningcss` / `parcel_selectors`.
//!
//! Compiled selectors are stored as owned `{ raw, specificity }` pairs —
//! never as borrowed `SelectorList<'i>` — so `CompiledSheet` stays `'static`.
//! Cascade re-parses `raw` once per `apply_sheets_to_nodes` call.

use lightningcss::printer::PrinterOptions;
use lightningcss::selector::{Component, PseudoClass, Selector, SelectorList};
use lightningcss::stylesheet::ParserOptions;
use lightningcss::traits::{ParseWithOptions, ToCss};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSelector {
    /// Canonical CSS representation of one selector (no top-level commas).
    pub raw: String,
    /// Exact packed specificity from `parcel_selectors::parser::Selector::specificity()`.
    pub specificity: u32,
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
        match rejection(sel) {
            Rejection::None => out.push(CompiledSelector {
                raw,
                specificity: sel.specificity(),
            }),
            Rejection::PseudoElement => warnings.push(format!(
                "unsupported pseudo-element selector skipped: '{raw}'"
            )),
            Rejection::Interactive => warnings.push(format!(
                "unsupported interactive/dynamic pseudo-class skipped: '{raw}'"
            )),
        }
    }
    (out, warnings)
}

enum Rejection {
    None,
    PseudoElement,
    Interactive,
}

fn rejection(sel: &Selector<'_>) -> Rejection {
    for component in sel.iter_raw_match_order() {
        match component {
            Component::PseudoElement(_) | Component::Slotted(_) | Component::Part(_) => {
                return Rejection::PseudoElement;
            }
            Component::NonTSPseudoClass(pc) => {
                if !matches!(pc, PseudoClass::Dir { .. }) {
                    return Rejection::Interactive;
                }
            }
            Component::Negation(sels)
            | Component::Is(sels)
            | Component::Where(sels)
            | Component::Has(sels)
            | Component::Any(_, sels) => {
                for inner in sels.iter() {
                    match rejection(inner) {
                        Rejection::None => {}
                        other => return other,
                    }
                }
            }
            _ => {}
        }
    }
    Rejection::None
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
    }

    #[test]
    fn rejects_interactive_and_pseudo_element_selectors() {
        let (sels, warnings) =
            compile_selector_list_str(".card:hover, .card::before, .card");
        assert_eq!(sels.len(), 1);
        assert_eq!(sels[0].raw, ".card");
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("interactive/dynamic"), "{warnings:?}");
        assert!(warnings[1].contains("pseudo-element"), "{warnings:?}");
    }
}
