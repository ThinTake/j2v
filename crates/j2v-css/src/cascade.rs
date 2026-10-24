//! Cascade: apply compiled sheets to the AST at load time.
//!
//! Priority: UA defaults (existing `computed.rs`) < stylesheets (specificity,
//! then source order) < inline `node.style`. This module only fills `None`
//! slots, so inline styles always win. Runs once before timeline evaluation;
//! never per-frame.

use crate::declarations::merge_fill_missing;
use crate::selector::{matches_with_ancestors, node_classes, MatchNode};
use crate::stylesheet::CompiledSheet;
use j2v_types::node::Node;
use j2v_types::style::Style;

pub fn apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet) {
    if sheet.is_empty() {
        return;
    }
    let mut ancestors: Vec<Ancestor> = Vec::new();
    for node in nodes {
        apply_to_node(node, sheet, &mut ancestors);
    }
}

struct Ancestor {
    tag: String,
    id: Option<String>,
    classes: Vec<String>,
}

fn apply_to_node(node: &mut Node, sheet: &CompiledSheet, ancestors: &mut Vec<Ancestor>) {
    let classes = node_classes(&node.attrs);
    let match_node = MatchNode {
        tag: &node.tag,
        id: node.id.as_deref(),
        classes: classes.iter().map(|s| s.as_str()).collect(),
    };
    let anc_refs: Vec<MatchNode> = ancestors
        .iter()
        .map(|a| MatchNode {
            tag: &a.tag,
            id: a.id.as_deref(),
            classes: a.classes.iter().map(|s| s.as_str()).collect(),
        })
        .collect();

    // Collect matching rules, sort by (specificity, order), merge low→high.
    let mut matched: Vec<(crate::selector::Specificity, usize, &Style)> = Vec::new();
    for rule in &sheet.rules {
        for sel in &rule.selectors {
            if matches_with_ancestors(sel, &match_node, &anc_refs) {
                matched.push((sel.specificity.clone(), rule.order, &rule.style));
                break;
            }
        }
    }
    matched.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    if !matched.is_empty() {
        let mut overlay = Style::default();
        for (_, _, st) in matched {
            // Sheet-on-sheet: later (higher) wins.
            let mut tmp = overlay.clone();
            crate::declarations::merge_overlay(&mut tmp, st);
            overlay = tmp;
        }
        // Sheet-on-inline: only fill missing.
        match node.style.as_mut() {
            Some(existing) => merge_fill_missing(existing, &overlay),
            None => {
                if !overlay.is_empty() {
                    node.style = Some(overlay);
                }
            }
        }
    }

    ancestors.push(Ancestor {
        tag: node.tag.clone(),
        id: node.id.clone(),
        classes,
    });
    for child in &mut node.children {
        apply_to_node(child, sheet, ancestors);
    }
    ancestors.pop();
}
