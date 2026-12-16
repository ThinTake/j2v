//! Cascade: apply compiled sheets to the AST at load time.
//!
//! Priority: UA defaults (existing `computed.rs`) < layered stylesheets
//! < unlayered stylesheets < inline `node.style` < `!important` stylesheet
//! rules. Normal rules only fill `None` slots; `!important` overwrites.
//! Runs once before timeline evaluation; never per-frame.

use crate::dom::{is_pseudo_node, DomArena, DomElement, DomNodeData, LightningSelectors};
use crate::selector::{
    compile_selector_list_str, parse_relative_selector, split_selector_list_top, HasClause,
    HasScope, NthOfClause, PseudoTarget,
};
use crate::stylesheet::{
    compile_stylesheets_with_context, container_condition_matches, CompileContext,
    CompiledContainerRule, CompiledRule, CompiledSheet, CssDiagnostic,
};
use j2v_types::values::LengthPercentageAuto;
use j2v_types::node::Node;
use j2v_types::project::Project;
use j2v_types::style::{CssWideKeyword, Style};
use lightningcss::selector::SelectorList;
use lightningcss::stylesheet::ParserOptions;
use lightningcss::traits::ParseWithOptions;
use parcel_selectors::context::{MatchingContext, MatchingMode, QuirksMode};
use parcel_selectors::matching::matches_selector;

fn seed_root_custom_properties(nodes: &mut [Node], sheet: &CompiledSheet) {
    if sheet.root_custom_properties.is_empty() {
        return;
    }
    for node in nodes.iter_mut() {
        let style = node.style.get_or_insert_with(Style::default);
        for (k, v) in &sheet.root_custom_properties {
            style.custom_properties.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

/// Seeds `initial-value` for `@property`-registered `inherits: false`
/// properties onto every node that does not declare the property itself.
/// This makes the reset hold even for callers that run the plain
/// `compute_node_styles` (which knows no registered properties); the
/// computed pass enforces the same rule when props are passed explicitly.
fn seed_registered_initials(nodes: &mut [Node], sheet: &CompiledSheet) {
    if sheet.registered_properties.is_empty() {
        return;
    }
    for node in nodes {
        if !is_pseudo_node(node) {
            let style = node.style.get_or_insert_with(Style::default);
            for reg in sheet.registered_properties.values() {
                if reg.inherits {
                    continue;
                }
                if let Some(init) = reg.initial_value.as_deref() {
                    if reg.is_valid_value(init) {
                        style
                            .custom_properties
                            .entry(reg.name.clone())
                            .or_insert_with(|| init.to_string());
                    }
                }
            }
        }
        seed_registered_initials(&mut node.children, sheet);
    }
}

type Matched<'a> = (Option<usize>, u32, usize, &'a Style, &'a Style);

type ParsedSel<'a> = (
    lightningcss::selector::Selector<'a>,
    u32,
    Option<PseudoTarget>,
    &'a [HasClause],
    &'a [NthOfClause],
);

fn parse_compiled_rules<'a>(rules: &'a [CompiledRule]) -> Vec<Vec<ParsedSel<'a>>> {
    let mut out = Vec::with_capacity(rules.len());
    for rule in rules {
        let mut parsed = Vec::with_capacity(rule.selectors.len());
        for sel in &rule.selectors {
            if let Ok(list) = SelectorList::parse_string_with_options(
                &sel.raw,
                ParserOptions::default(),
            ) {
                for parsed_sel in list.0 {
                    parsed.push((
                        parsed_sel,
                        sel.specificity,
                        sel.pseudo,
                        sel.has_clauses.as_slice(),
                        sel.nth_of_clauses.as_slice(),
                    ));
                }
            }
            // Parse failures were already diagnosed at compile time; skip.
        }
        out.push(parsed);
    }
    out
}

/// Matches a base (clause-stripped) selector plus its `:has()` /
/// `:nth-*(of S)` clauses against arena element `idx`.
fn selector_matches<'a, 'x>(
    arena: &DomArena,
    idx: usize,
    sel: &lightningcss::selector::Selector<'a>,
    has_clauses: &[HasClause],
    nth_of_clauses: &[NthOfClause],
    ctx: &mut MatchingContext<'x, 'a, LightningSelectors>,
) -> bool {
    let el = DomElement { arena, index: idx };
    if !matches_selector(sel, 0, None, &el, ctx, &mut |_, _| {}) {
        return false;
    }
    for clause in has_clauses {
        let matched = has_clause_matches(arena, idx, clause);
        if clause.negated && matched {
            return false;
        }
        if !clause.negated && !matched {
            return false;
        }
    }
    for clause in nth_of_clauses {
        let matched = nth_of_matches(arena, idx, clause);
        if clause.negated && matched {
            return false;
        }
        if !clause.negated && !matched {
            return false;
        }
    }
    true
}

/// Matches `idx` against a selector-list text (used for `:has` inners and
/// `of S` filters), recursively evaluating any nested clauses.
fn inner_selector_matches(arena: &DomArena, idx: usize, raw: &str) -> bool {
    if raw.trim().is_empty() {
        return false;
    }
    let (compiled, _) = compile_selector_list_str(raw);
    let mut cache = parcel_selectors::NthIndexCache::default();
    for cs in &compiled {
        let Ok(list) =
            SelectorList::parse_string_with_options(&cs.raw, ParserOptions::default())
        else {
            continue;
        };
        let mut ctx = MatchingContext::new(
            MatchingMode::Normal,
            None,
            Some(&mut cache),
            QuirksMode::NoQuirks,
        );
        for sel in &list.0 {
            if selector_matches(
                arena,
                idx,
                sel,
                &cs.has_clauses,
                &cs.nth_of_clauses,
                &mut ctx,
            ) {
                return true;
            }
        }
    }
    false
}

fn has_clause_matches(arena: &DomArena, idx: usize, clause: &HasClause) -> bool {
    for item in split_selector_list_top(&clause.inner_raw) {
        let trimmed = item.trim();
        let explicit = trimmed.starts_with(['>', '+', '~']);
        let (item_scope, inner_text) = parse_relative_selector(trimmed);
        let scope = if explicit { item_scope } else if item_scope == HasScope::Descendant {
            clause.scope
        } else {
            item_scope
        };
        let candidates: Vec<usize> = match scope {
            HasScope::Child => arena.children(idx).to_vec(),
            HasScope::NextSibling => arena.nodes[idx].next_sibling.into_iter().collect(),
            HasScope::LaterSibling => {
                let mut v = Vec::new();
                let mut cur = arena.nodes[idx].next_sibling;
                while let Some(i) = cur {
                    v.push(i);
                    cur = arena.nodes[i].next_sibling;
                }
                v
            }
            HasScope::Descendant => {
                let mut v = Vec::new();
                let mut stack: Vec<usize> = arena.children(idx).to_vec().into_iter().rev().collect();
                while let Some(i) = stack.pop() {
                    v.push(i);
                    stack.extend(arena.children(i).iter().rev().copied());
                }
                v
            }
        };
        if candidates
            .iter()
            .any(|&c| inner_selector_matches(arena, c, &inner_text))
        {
            return true;
        }
    }
    false
}

fn nth_formula_matches(a: i32, b: i32, index1: i32) -> bool {
    if a == 0 {
        return index1 == b;
    }
    let diff = index1 - b;
    diff % a == 0 && diff / a >= 0
}

fn nth_of_matches(arena: &DomArena, idx: usize, clause: &NthOfClause) -> bool {
    let siblings: Vec<usize> = match arena.nodes[idx].parent {
        Some(p) => arena.children(p).to_vec(),
        None => arena
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.parent.is_none())
            .map(|(i, _)| i)
            .collect(),
    };
    let filtered: Vec<usize> = siblings
        .into_iter()
        .filter(|&s| inner_selector_matches(arena, s, &clause.selectors_raw))
        .collect();
    let Some(pos) = filtered.iter().position(|&x| x == idx) else {
        return clause.negated;
    };
    let index1 = if clause.is_last {
        (filtered.len() - pos) as i32
    } else {
        pos as i32 + 1
    };
    let matched = nth_formula_matches(clause.a, clause.b, index1);
    if clause.negated { !matched } else { matched }
}

#[allow(clippy::too_many_arguments)]
fn collect_rule_matches<'a, 'x>(
    arena: &DomArena,
    idx: usize,
    rule: &'a CompiledRule,
    parsed_sels: &[ParsedSel<'a>],
    ctx: &mut MatchingContext<'x, 'a, LightningSelectors>,
    matched_normal: &mut Vec<Matched<'a>>,
    matched_before: &mut Vec<Matched<'a>>,
    matched_after: &mut Vec<Matched<'a>>,
) {
    let mut best_normal: Option<u32> = None;
    let mut best_before: Option<u32> = None;
    let mut best_after: Option<u32> = None;
    for (sel, spec, pseudo, has_clauses, nth_of_clauses) in parsed_sels {
        if selector_matches(arena, idx, sel, has_clauses, nth_of_clauses, ctx) {
            let slot = match pseudo {
                None => &mut best_normal,
                Some(PseudoTarget::Before) => &mut best_before,
                Some(PseudoTarget::After) => &mut best_after,
            };
            if slot.map_or(true, |b| *spec > b) {
                *slot = Some(*spec);
            }
        }
    }
    for (bucket, best) in [
        (matched_normal, best_normal),
        (matched_before, best_before),
        (matched_after, best_after),
    ] {
        if let Some(spec) = best {
            bucket.push((
                rule.layer_rank,
                spec,
                rule.order,
                &rule.style,
                &rule.important_style,
            ));
        }
    }
}

fn build_resolved(
    matched_all: &[(Vec<Matched<'_>>, Vec<Matched<'_>>, Vec<Matched<'_>>)],
    arena: &DomArena,
) -> Vec<ResolvedEntry> {
    matched_all
        .iter()
        .enumerate()
        .map(|(idx, (normal, before, after))| ResolvedEntry {
            normal: build_overlay_pair(normal),
            before: build_pseudo(before, &arena.nodes[idx]),
            after: build_pseudo(after, &arena.nodes[idx]),
        })
        .collect()
}

fn collect_node_styles_preorder(nodes: &[Node], out: &mut Vec<Style>) {
    for node in nodes {
        if is_pseudo_node(node) {
            continue;
        }
        out.push(node.style.clone().unwrap_or_default());
        collect_node_styles_preorder(&node.children, out);
    }
}

fn definite_dimension(
    arena: &DomArena,
    styles: &[Style],
    idx: usize,
    width_axis: bool,
    depth: usize,
) -> Option<f32> {
    if depth > arena.nodes.len() {
        return None;
    }
    let style = styles.get(idx)?;
    let value = if width_axis { &style.width } else { &style.height };
    match value.as_ref()? {
        LengthPercentageAuto::Points(p) => Some(*p),
        LengthPercentageAuto::Percent(p) => arena
            .nodes[idx]
            .parent
            .and_then(|par| definite_dimension(arena, styles, par, width_axis, depth + 1))
            .map(|basis| basis * p),
        LengthPercentageAuto::Calc(calc) => arena
            .nodes[idx]
            .parent
            .and_then(|par| definite_dimension(arena, styles, par, width_axis, depth + 1))
            .map(|basis| calc.evaluate(basis)),
        LengthPercentageAuto::Relative(_) | LengthPercentageAuto::Auto => None,
    }
}

/// True when `crule`'s nearest qualifying ancestor container exists and its
/// condition holds against that ancestor's definite dimensions.
fn container_rule_matches(
    arena: &DomArena,
    styles: &[Style],
    idx: usize,
    crule: &CompiledContainerRule,
) -> bool {
    let mut cur = arena.nodes[idx].parent;
    while let Some(a) = cur {
        if let Some(ct_raw) = styles.get(a).and_then(|s| s.container_type.as_deref()) {
            let ct = ct_raw.trim().to_ascii_lowercase();
            if ct == "inline-size" || ct == "size" {
                let name_ok = match &crule.name {
                    None => true,
                    Some(want) => styles[a]
                        .container_name
                        .as_deref()
                        .is_some_and(|cn| cn.trim() == want.trim()),
                };
                if name_ok {
                    return match &crule.condition {
                        None => true,
                        Some(cond) => {
                            let w = definite_dimension(arena, styles, a, true, 0);
                            let h = definite_dimension(arena, styles, a, false, 0);
                            container_condition_matches(cond, w, h, &ct)
                        }
                    };
                }
            }
        }
        cur = arena.nodes[a].parent;
    }
    false
}
type StylePair = (Style, Style);

#[derive(Debug, Default)]
struct PseudoResolved {
    normal: Style,
    important: Style,
    text: String,
    /// Original `content` expression when it contains `counter()`/`counters()`:
    /// resolution needs tree-order counter state, so the load-time counter
    /// pass rewrites the synthesized node's text from this expression.
    content_expr: Option<String>,
}

#[derive(Debug, Default)]
struct ResolvedEntry {
    normal: Option<StylePair>,
    before: Option<PseudoResolved>,
    after: Option<PseudoResolved>,
}

/// Tags that cannot host generated-content children.
const REPLACED_TAGS: &[&str] = &[
    "img",
    "image",
    "video",
    "svg",
    "qrcode",
    "chart",
    "lottie",
    "skottie",
    "3d",
    "particles",
    "waveform",
    "narrator",
    "camera",
    "cursor",
    "presenter",
];

/// Rolls one property back to the pre-layer snapshot (typed field, CSS-wide
/// keyword, and deferred raw decl for that normalized property).
fn rollback_norm(dst: &mut Style, snapshot: &Style, norm: &str) {
    dst.copy_typed_for_norm(norm, snapshot);
    dst.css_keywords.retain(|k, _| norm_decl_key(k) != norm);
    if let Some((k, v)) = snapshot
        .css_keywords
        .iter()
        .find(|(k, _)| norm_decl_key(k) == norm)
    {
        dst.css_keywords.insert(k.clone(), *v);
    } else if norm != "direction" {
        if let Some((_, v)) = snapshot
            .css_keywords
            .iter()
            .find(|(k, _)| norm_decl_key(k) == "all")
        {
            dst.css_keywords.insert("all".to_string(), *v);
        }
    }
    dst.raw_css_decls.retain(|k, _| norm_decl_key(k) != norm);
    if let Some((k, v)) = snapshot
        .raw_css_decls
        .iter()
        .find(|(k, _)| norm_decl_key(k) == norm)
    {
        dst.raw_css_decls.insert(k.clone(), v.clone());
    }
}

/// Rolls every property back to the pre-layer snapshot (`all: revert-layer`;
/// custom properties are excluded, per the `all` shorthand definition).
fn rollback_all(dst: &mut Style, snapshot: &Style) {
    dst.copy_all_typed_from(snapshot);
    dst.css_keywords = snapshot.css_keywords.clone();
    dst.raw_css_decls = snapshot.raw_css_decls.clone();
}

/// Merges one rule, honoring `revert-layer`: affected properties roll back
/// to the snapshot taken before the rule's layer started (discarding only
/// same-layer declarations), then the rule merges with its `revert-layer`
/// keywords stripped. `revert` needs no special case here — merging a
/// keyword clears accumulated typed values for that property, leaving the
/// keyword for the computed pass (UA defaults / inheritance).
fn merge_rule_with_revert_layer(overlay: &mut Style, snapshot: &Style, rule: &Style) {
    let all_revert_layer = rule
        .css_keywords
        .iter()
        .any(|(k, v)| norm_decl_key(k) == "all" && *v == CssWideKeyword::RevertLayer);
    if all_revert_layer {
        rollback_all(overlay, snapshot);
    } else {
        for (k, v) in &rule.css_keywords {
            if *v == CssWideKeyword::RevertLayer {
                rollback_norm(overlay, snapshot, &norm_decl_key(k));
            }
        }
    }
    let mut effective = rule.clone();
    effective
        .css_keywords
        .retain(|_, v| *v != CssWideKeyword::RevertLayer);
    overlay.merge_overlay(&effective);
}

fn build_overlay_pair(matched: &[Matched<'_>]) -> Option<StylePair> {
    let mut normal_overlay = Style::default();
    let mut normal: Vec<&Matched<'_>> = matched.iter().filter(|m| !m.3.is_empty()).collect();
    normal.sort_by(|a, b| {
        a.0.is_none()
            .cmp(&b.0.is_none())
            .then(a.0.unwrap_or(0).cmp(&b.0.unwrap_or(0)))
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    let mut current_layer: Option<Option<usize>> = None;
    let mut layer_snapshot = Style::default();
    for m in normal {
        if current_layer != Some(m.0) {
            current_layer = Some(m.0);
            layer_snapshot = normal_overlay.clone();
        }
        merge_rule_with_revert_layer(&mut normal_overlay, &layer_snapshot, m.3);
    }

    let mut important_overlay = Style::default();
    let mut important: Vec<&Matched<'_>> = matched.iter().filter(|m| !m.4.is_empty()).collect();
    important.sort_by(|a, b| {
        a.0.is_some()
            .cmp(&b.0.is_some())
            .then(
                std::cmp::Reverse(a.0.unwrap_or(0))
                    .cmp(&std::cmp::Reverse(b.0.unwrap_or(0))),
            )
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    // `!important` layers sort in reverse; the snapshot/rollback mirrors
    // the normal pass in sorted order (same-layer rollback is exact,
    // cross-layer direction follows the important ordering).
    let mut current_layer: Option<Option<usize>> = None;
    let mut layer_snapshot = Style::default();
    for m in important {
        if current_layer != Some(m.0) {
            current_layer = Some(m.0);
            layer_snapshot = important_overlay.clone();
        }
        merge_rule_with_revert_layer(&mut important_overlay, &layer_snapshot, m.4);
    }

    if normal_overlay.is_empty() && important_overlay.is_empty() {
        None
    } else {
        Some((normal_overlay, important_overlay))
    }
}

fn norm_decl_key(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace(['-', '_'], "")
}

fn content_expr(style: &Style) -> Option<String> {
    if let Some(c) = &style.content {
        return Some(c.clone());
    }
    style
        .raw_css_decls
        .iter()
        .find(|(k, _)| norm_decl_key(k) == "content")
        .map(|(_, v)| v.clone())
}

/// Builds the synthesized-node payload for one `::before`/`::after` bucket,
/// or `None` when there is nothing to synthesize: no cascaded `content`,
/// `content: none|normal`, an unresolvable content expression, or a
/// replaced element origin. The stored styles have `content` cleared —
/// the resolved text lives on the synthesized `Node.content` instead.
fn build_pseudo(matched: &[Matched<'_>], data: &DomNodeData) -> Option<PseudoResolved> {
    if matched.is_empty() || REPLACED_TAGS.contains(&data.tag.as_str()) {
        return None;
    }
    let (mut normal, mut important) = build_overlay_pair(matched)?;
    let expr = content_expr(&important).or_else(|| content_expr(&normal))?;
    let trimmed = expr.trim();
    if trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("normal") {
        return None;
    }
    let lower = expr.to_ascii_lowercase();
    let content_expr = if lower.contains("counter(") {
        Some(expr.clone())
    } else {
        None
    };
    let text = if content_expr.is_some() {
        expr.clone()
    } else {
        resolve_content(&expr, &data.attrs)?
    };
    normal.content = None;
    important.content = None;
    for style in [&mut normal, &mut important] {
        style
            .raw_css_decls
            .retain(|k, _| norm_decl_key(k) != "content");
    }
    Some(PseudoResolved {
        normal,
        important,
        text,
        content_expr,
    })
}

/// Resolves a CSS `content` value against the originating element's
/// attributes: quoted string literals (with CSS escapes) and `attr(name)`
/// lookups, space-separated and concatenated. Returns `None` for tokens
/// outside that subset (`var()`, `counter()`, `url()`, …), which simply do
/// not synthesize a node.
// shortcut: string/attr concatenation only; upgrade if counter()/var() content is ever needed.
fn resolve_content(raw: &str, attrs: &std::collections::HashMap<String, String>) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == quote {
                    closed = true;
                    i += 1;
                    break;
                }
                if ch == '\\' {
                    i += 1;
                    if i >= chars.len() {
                        break;
                    }
                    let esc = chars[i];
                    if esc.is_ascii_hexdigit() {
                        let mut value: u32 = 0;
                        let mut digits = 0;
                        while i < chars.len() && digits < 6 && chars[i].is_ascii_hexdigit() {
                            value = value * 16 + chars[i].to_digit(16)?;
                            i += 1;
                            digits += 1;
                        }
                        if i < chars.len() && chars[i].is_whitespace() {
                            i += 1;
                        }
                        out.push(char::from_u32(value).unwrap_or('\u{FFFD}'));
                    } else if esc == '\n' {
                        i += 1;
                    } else if esc == '\r' {
                        i += 1;
                        if i < chars.len() && chars[i] == '\n' {
                            i += 1;
                        }
                    } else {
                        out.push(esc);
                        i += 1;
                    }
                } else {
                    out.push(ch);
                    i += 1;
                }
            }
            if !closed {
                return None;
            }
            continue;
        }
        // `attr(name)` — the only supported functional token.
        let rest: String = chars[i..].iter().take(4).collect();
        if rest.eq_ignore_ascii_case("attr") {
            let mut j = i + 4;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j >= chars.len() || chars[j] != '(' {
                return None;
            }
            let mut depth = 0i32;
            let mut k = j;
            let mut closed = false;
            while k < chars.len() {
                match chars[k] {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            closed = true;
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            if !closed {
                return None;
            }
            let inside: String = chars[j + 1..k].iter().collect();
            let name = inside
                .split(|ch: char| ch == ',' || ch.is_whitespace())
                .map(|t| t.trim())
                .find(|t| !t.is_empty())?;
            if let Some(v) = attrs.get(&name.to_ascii_lowercase()).or_else(|| attrs.get(name)) {
                out.push_str(v);
            }
            i = k + 1;
            continue;
        }
        return None;
    }
    Some(out)
}

pub fn apply_sheets_to_nodes(nodes: &mut [Node], sheet: &CompiledSheet) {
    if nodes.is_empty() {
        return;
    }
    if sheet.rules.is_empty() && sheet.container_rules.is_empty() {
        seed_root_custom_properties(nodes, sheet);
        seed_registered_initials(nodes, sheet);
        apply_counters_and_markers(nodes);
        return;
    }

    // Re-parse each stored raw selector once; the parsed selectors borrow
    // `&'s str` from `sheet` for the duration of this call only. `raw` has
    // any trailing `::before`/`::after` and all `:has()` / `of S` clauses
    // already stripped at compile time, so parsing it matches the
    // originating element in the arena below.
    let compiled_selectors = parse_compiled_rules(&sheet.rules);
    let compiled_container_selectors: Vec<Vec<Vec<ParsedSel<'_>>>> = sheet
        .container_rules
        .iter()
        .map(|cr| parse_compiled_rules(&cr.rules))
        .collect();

    // Pass 1: match every rule against every arena element. Normal,
    // `::before`, and `::after` matches are bucketed separately (best
    // specificity per rule *per target*, so a mixed selector list like
    // `.a, .b::before` contributes to both), all against the ORIGINAL
    // arena — synthetic children are only inserted in Pass 2.
    let arena = DomArena::from_nodes(nodes);
    let mut nth_cache = parcel_selectors::NthIndexCache::default();
    let mut matched_all: Vec<(Vec<Matched<'_>>, Vec<Matched<'_>>, Vec<Matched<'_>>)> =
        Vec::with_capacity(arena.nodes.len());

    for idx in 0..arena.nodes.len() {
        let mut ctx = MatchingContext::new(
            MatchingMode::Normal,
            None,
            Some(&mut nth_cache),
            QuirksMode::NoQuirks,
        );
        let mut matched_normal: Vec<Matched<'_>> = Vec::new();
        let mut matched_before: Vec<Matched<'_>> = Vec::new();
        let mut matched_after: Vec<Matched<'_>> = Vec::new();
        for (rule, parsed_sels) in sheet.rules.iter().zip(&compiled_selectors) {
            collect_rule_matches(
                &arena,
                idx,
                rule,
                parsed_sels,
                &mut ctx,
                &mut matched_normal,
                &mut matched_before,
                &mut matched_after,
            );
        }
        matched_all.push((matched_normal, matched_before, matched_after));
    }

    // Pass 1b: `@container` rules match against each node's nearest
    // qualifying ancestor container, using effective (inline + cascaded)
    // ancestor styles and their definite dimensions.
    if !sheet.container_rules.is_empty() {
        let mut original_styles = Vec::with_capacity(arena.nodes.len());
        collect_node_styles_preorder(nodes, &mut original_styles);
        let base_resolved = build_resolved(&matched_all, &arena);
        let effective_styles: Vec<Style> = original_styles
            .iter()
            .zip(base_resolved.iter())
            .map(|(orig, entry)| {
                let mut style = orig.clone();
                if let Some((normal, important)) = &entry.normal {
                    if !normal.is_empty() {
                        style.fill_missing(normal);
                    }
                    if !important.is_empty() {
                        style.merge_overlay(important);
                    }
                }
                style
            })
            .collect();
        debug_assert_eq!(effective_styles.len(), arena.nodes.len());
        for idx in 0..arena.nodes.len() {
            let mut ctx = MatchingContext::new(
                MatchingMode::Normal,
                None,
                Some(&mut nth_cache),
                QuirksMode::NoQuirks,
            );
            let (matched_normal, matched_before, matched_after) = &mut matched_all[idx];
            for (crule, parsed_rules) in sheet
                .container_rules
                .iter()
                .zip(&compiled_container_selectors)
            {
                if !container_rule_matches(&arena, &effective_styles, idx, crule) {
                    continue;
                }
                for (rule, parsed_sels) in crule.rules.iter().zip(parsed_rules) {
                    collect_rule_matches(
                        &arena,
                        idx,
                        rule,
                        parsed_sels,
                        &mut ctx,
                        matched_normal,
                        matched_before,
                        matched_after,
                    );
                }
            }
        }
    }

    let resolved = build_resolved(&matched_all, &arena);

    // Pass 2: apply resolved overlays in the same pre-order DFS.
    let mut cursor = 0usize;
    apply_resolved(nodes, &resolved, &mut cursor);
    debug_assert_eq!(cursor, arena.nodes.len());
    // Seed after Pass 2 with fill-missing so inline/rule custom properties win.
    seed_root_custom_properties(nodes, sheet);
    seed_registered_initials(nodes, sheet);
    // Phase 8: tree-order counters + list markers (load-time only).
    apply_counters_and_markers(nodes);
}

fn apply_resolved(nodes: &mut [Node], resolved: &[ResolvedEntry], cursor: &mut usize) {
    for node in nodes {
        // Synthetic pseudo-nodes were skipped by `DomArena`: they consume
        // no resolved slot and are never recursed into. Their style/content
        // refresh happens on the originating element below, which is how the
        // double-cascade (project_load + resolver) stays idempotent.
        if is_pseudo_node(node) {
            continue;
        }
        if let Some(entry) = resolved.get(*cursor) {
            if let Some((normal, important)) = &entry.normal {
                if !normal.is_empty() || !important.is_empty() {
                    let style = node.style.get_or_insert_with(Style::default);
                    if !normal.is_empty() {
                        style.fill_missing(normal);
                    }
                    if !important.is_empty() {
                        style.merge_overlay(important);
                    }
                }
            }
            apply_pseudo(node, PseudoTarget::Before, entry.before.as_ref());
            apply_pseudo(node, PseudoTarget::After, entry.after.as_ref());
        }
        *cursor += 1;
        apply_resolved(&mut node.children, resolved, cursor);
    }
}

/// Inserts the synthesized `::before`/`::after` child of `parent`, or merges
/// into the existing `_pseudo` child of the same kind when re-cascading.
fn apply_pseudo(parent: &mut Node, target: PseudoTarget, pseudo: Option<&PseudoResolved>) {
    let Some(pseudo) = pseudo else {
        return;
    };
    let kind = target.as_str();
    let empty = pseudo.text.is_empty();
    let tag = if empty { "div" } else { "span" };
    let content = if empty {
        None
    } else {
        Some(pseudo.text.clone())
    };
    let id = parent
        .id
        .as_deref()
        .map(|parent_id| format!("{parent_id}::__{kind}"));

    let existing = parent
        .children
        .iter_mut()
        .find(|child| child.attrs.get("_pseudo").and_then(|v| v.as_str()) == Some(kind));
    if let Some(existing) = existing {
        existing.tag = tag.to_string();
        existing.id = id;
        existing.content = content;
        match &pseudo.content_expr {
            Some(expr) => {
                existing.attrs.insert(
                    "_content_expr".to_string(),
                    serde_json::Value::String(expr.clone()),
                );
            }
            None => {
                existing.attrs.remove("_content_expr");
            }
        }
        let style = existing.style.get_or_insert_with(Style::default);
        if !pseudo.normal.is_empty() {
            style.fill_missing(&pseudo.normal);
        }
        if !pseudo.important.is_empty() {
            style.merge_overlay(&pseudo.important);
        }
        style.content = None;
        return;
    }

    let mut style = Style::default();
    if !pseudo.normal.is_empty() {
        style.fill_missing(&pseudo.normal);
    }
    if !pseudo.important.is_empty() {
        style.merge_overlay(&pseudo.important);
    }
    style.content = None;
    let mut attrs = std::collections::HashMap::new();
    attrs.insert(
        "_pseudo".to_string(),
        serde_json::Value::String(kind.to_string()),
    );
    if let Some(expr) = &pseudo.content_expr {
        attrs.insert(
            "_content_expr".to_string(),
            serde_json::Value::String(expr.clone()),
        );
    }
    let node = Node {
        tag: tag.to_string(),
        id,
        attrs,
        content,
        style: Some(style),
        ..Default::default()
    };
    match target {
        PseudoTarget::Before => parent.children.insert(0, node),
        PseudoTarget::After => parent.children.push(node),
    }
}

// ---------------------------------------------------------------------------
// Phase 8: load-time CSS counters + list-marker synthesis (zero per-frame cost)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct CounterState {
    stacks: std::collections::HashMap<String, Vec<i32>>,
    reversed: std::collections::HashSet<String>,
}

impl CounterState {
    fn snapshot(&self) -> (std::collections::HashMap<String, usize>, std::collections::HashSet<String>) {
        (
            self.stacks.iter().map(|(k, v)| (k.clone(), v.len())).collect(),
            self.reversed.clone(),
        )
    }

    fn restore(
        &mut self,
        snap: &(std::collections::HashMap<String, usize>, std::collections::HashSet<String>),
    ) {
        self.stacks.retain(|k, v| {
            let keep = snap.0.get(k).copied().unwrap_or(0);
            v.truncate(keep);
            !v.is_empty()
        });
        self.reversed = snap.1.clone();
    }

    fn ensure(&mut self, name: &str) {
        let stack = self.stacks.entry(name.to_string()).or_default();
        if stack.is_empty() {
            stack.push(0);
        }
    }

    fn top(&self, name: &str) -> i32 {
        self.stacks
            .get(name)
            .and_then(|v| v.last())
            .copied()
            .unwrap_or(0)
    }

    fn reset(&mut self, name: &str, value: i32, reversed: bool) {
        self.stacks.entry(name.to_string()).or_default().push(value);
        if reversed {
            self.reversed.insert(name.to_string());
        } else {
            self.reversed.remove(name);
        }
    }

    fn set(&mut self, name: &str, value: i32) {
        self.ensure(name);
        if let Some(top) = self.stacks.get_mut(name).and_then(|v| v.last_mut()) {
            *top = value;
        }
    }

    fn increment(&mut self, name: &str, delta: i32) {
        self.ensure(name);
        if let Some(top) = self.stacks.get_mut(name).and_then(|v| v.last_mut()) {
            *top += delta;
        }
    }
}

fn split_args_top_level(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    for ch in s.chars() {
        match in_str {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    in_str = None;
                }
            }
            None => match ch {
                '"' | '\'' => {
                    in_str = Some(ch);
                    cur.push(ch);
                }
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    depth -= 1;
                    cur.push(ch);
                }
                ',' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
                _ => cur.push(ch),
            },
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn counter_token_value(tok: Option<&str>, default: i32) -> i32 {
    let Some(tok) = tok else { return default };
    let t = tok.trim();
    if let Ok(v) = t.parse::<i64>() {
        return v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    }
    if let Ok(v) = t.parse::<f32>() {
        return v as i32;
    }
    // calc(...) counter values: fold with a neutral context (shortcut:
    // container-query units inside counter math resolve against 800px).
    let ctx = j2v_types::StyleContext::new(800.0, 600.0, 16.0);
    let evaluated = j2v_types::css_math::eval_css_math_in_str(t, &ctx, 16.0);
    evaluated.trim().parse::<f32>().map_or(default, |v| v as i32)
}

fn apply_counter_op(state: &mut CounterState, raw: Option<&str>, kind: u8) {
    // kind: 0 reset, 1 set, 2 increment
    let Some(raw) = raw else { return };
    if raw.trim().eq_ignore_ascii_case("none") {
        return;
    }
    let Some(items) =
        j2v_types::style_string::parse_counter_list(raw, kind == 0)
    else {
        return;
    };
    for item in items {
        match kind {
            0 => state.reset(
                &item.name,
                counter_token_value(item.value.as_deref(), 0),
                item.reversed,
            ),
            1 => state.set(
                &item.name,
                counter_token_value(item.value.as_deref(), 0),
            ),
            _ => {
                let delta = counter_token_value(
                    item.value.as_deref(),
                    if state.reversed.contains(&item.name) { -1 } else { 1 },
                );
                state.increment(&item.name, delta);
            }
        }
    }
}

/// Resolves `counter()`/`counters()` (plus quoted strings and `attr()`) in a
/// pseudo-element `content` expression against current counter state.
fn resolve_counter_content(
    expr: &str,
    state: &CounterState,
    attrs: &std::collections::HashMap<String, serde_json::Value>,
) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    let esc = chars[i];
                    if esc.is_ascii_hexdigit() {
                        let mut value: u32 = 0;
                        let mut digits = 0;
                        while i < chars.len() && digits < 6 && chars[i].is_ascii_hexdigit() {
                            value = value * 16 + chars[i].to_digit(16).unwrap_or(0);
                            i += 1;
                            digits += 1;
                        }
                        if i < chars.len() && chars[i].is_whitespace() {
                            i += 1;
                        }
                        out.push(char::from_u32(value).unwrap_or('\u{FFFD}'));
                        continue;
                    }
                    out.push(esc);
                    i += 1;
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            i += 1; // closing quote (or end)
            continue;
        }
        // Functional token?
        let rest_lower: String = chars[i..].iter().take(9).collect::<String>().to_ascii_lowercase();
        let fname = if rest_lower.starts_with("counters(") {
            Some("counters")
        } else if rest_lower.starts_with("counter(") {
            Some("counter")
        } else if rest_lower.starts_with("attr(") {
            Some("attr")
        } else {
            None
        };
        if let Some(fname) = fname {
            let open = i + fname.len();
            let mut depth = 0i32;
            let mut k = open;
            while k < chars.len() {
                match chars[k] {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            if k >= chars.len() {
                break;
            }
            let inside: String = chars[open + 1..k].iter().collect();
            let args: Vec<String> = split_args_top_level(&inside);
            match fname {
                "counter" => {
                    let name = args.first().map(|a| a.trim().trim_matches('"').to_string()).unwrap_or_default();
                    let style = args.get(1).map(|a| a.trim()).unwrap_or("decimal");
                    out.push_str(&j2v_types::style_string::format_counter_value(
                        state.top(&name),
                        style,
                    ));
                }
                "counters" => {
                    let name = args.first().map(|a| a.trim().trim_matches('"').to_string()).unwrap_or_default();
                    let sep_raw = args.get(1).map(|a| a.trim().to_string()).unwrap_or_default();
                    let sep = sep_raw.trim_matches('"').trim_matches('\'').to_string();
                    let style = args.get(2).map(|a| a.trim()).unwrap_or("decimal");
                    let values: Vec<i32> = state.stacks.get(&name).cloned().unwrap_or_default();
                    let values = if values.is_empty() { vec![0] } else { values };
                    let parts: Vec<String> = values
                        .iter()
                        .map(|v| j2v_types::style_string::format_counter_value(*v, style))
                        .collect();
                    out.push_str(&parts.join(&sep));
                }
                "attr" => {
                    let name = args.first().map(|a| a.trim().to_string()).unwrap_or_default();
                    if let Some(v) = attrs
                        .get(&name.to_ascii_lowercase())
                        .or_else(|| attrs.get(&name))
                        .and_then(|v| v.as_str())
                    {
                        out.push_str(v);
                    }
                }
                _ => {}
            }
            i = k + 1;
            continue;
        }
        // Unsupported token (url(), var(), bare ident): skip it.
        while i < chars.len() && !chars[i].is_whitespace() {
            if chars[i] == '(' {
                let mut depth = 0i32;
                while i < chars.len() {
                    match chars[i] {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            i += 1;
                            if depth == 0 {
                                break;
                            }
                            continue;
                        }
                        _ => {}
                    }
                    i += 1;
                }
                break;
            }
            i += 1;
        }
    }
    out
}

#[derive(Clone)]
struct InheritedListStyle {
    style_type: String,
    position: j2v_types::style::ListStylePosition,
    image: String,
}

impl Default for InheritedListStyle {
    fn default() -> Self {
        Self {
            style_type: "disc".to_string(),
            position: j2v_types::style::ListStylePosition::Outside,
            image: "none".to_string(),
        }
    }
}

fn raw_decl_field<'a>(style: &'a Style, norm: &str) -> Option<&'a str> {
    style
        .raw_css_decls
        .iter()
        .find(|(k, _)| norm_decl_key(k) == norm)
        .map(|(_, v)| v.as_str())
}

fn marker_style_from(li_style: Option<&Style>) -> Style {
    let mut s = Style::default();
    if let Some(li) = li_style {
        s.color = li.color;
        s.font_size = li.font_size.clone();
        s.font_family = li.font_family.clone();
        s.font_weight = li.font_weight;
        s.font_style = li.font_style;
        s.line_height = li.line_height.clone();
        s.letter_spacing = li.letter_spacing.clone();
    }
    s
}

fn extract_url_token(image: &str) -> Option<String> {
    let t = image.trim();
    let inner = t.strip_prefix("url(")?.strip_suffix(')')?;
    let u = inner.trim().trim_matches('"').trim_matches('\'');
    if u.is_empty() {
        None
    } else {
        Some(u.to_string())
    }
}

/// Synthesizes/updates/removes the `__j2v_marker` child (or leaf-content
/// prefix) for one list-item node. `outside` markers prefix leaf text the
/// same as `inside` (shortcut: true hanging-indent gutter layout needs
/// layout-engine support; upgrade when li gets a real marker box).
fn sync_marker(node: &mut Node, eff: &InheritedListStyle, list_item_value: i32) {
    let is_marker_child = |n: &Node| {
        n.attrs.get("_pseudo").and_then(|v| v.as_str()) == Some("marker")
    };
    let remove_marker = |node: &mut Node| {
        if let Some(prev) = node
            .attrs
            .remove("_j2v_marker_text")
            .and_then(|v| v.as_str().map(|s| s.to_string()))
        {
            if let Some(content) = &node.content {
                if let Some(stripped) = content.strip_prefix(&prev) {
                    node.content = Some(stripped.to_string());
                }
            }
        }
        node.children.retain(|c| !is_marker_child(c));
    };

    let glyph_raw =
        j2v_types::style_string::format_counter_value(list_item_value, &eff.style_type);
    // Ordered counter styles take a `.` marker suffix (disc/circle/square,
    // disclosure, `none`, and string styles do not).
    let lower_type = eff.style_type.trim().to_ascii_lowercase();
    let unordered = matches!(
        lower_type.as_str(),
        "disc" | "circle" | "square" | "none" | "disclosure-open" | "disclosure-closed"
    ) || eff.style_type.trim().starts_with('"')
        || eff.style_type.trim().starts_with('\'');
    let glyph = if unordered || glyph_raw.is_empty() {
        glyph_raw
    } else {
        format!("{glyph_raw}.")
    };
    let image_url = if eff.image.eq_ignore_ascii_case("none") {
        None
    } else {
        extract_url_token(&eff.image)
    };
    if glyph.is_empty() && image_url.is_none() {
        remove_marker(node);
        return;
    }

    // Leaf list items (own text, no element children): prefix the text.
    let has_element_children = node.children.iter().any(|c| !is_marker_child(c));
    if !has_element_children && image_url.is_none() {
        if let Some(content) = node.content.clone() {
            if let Some(prev) = node
                .attrs
                .get("_j2v_marker_text")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
            {
                let stripped = content.strip_prefix(&prev).unwrap_or(&content).to_string();
                node.content = Some(format!("{glyph} {stripped}"));
            } else {
                node.content = Some(format!("{glyph} {content}"));
            }
            node.attrs.insert(
                "_j2v_marker_text".to_string(),
                serde_json::Value::String(format!("{glyph} ")),
            );
            return;
        }
    }

    // Container list items: a synthesized marker child at index 0.
    remove_marker(node);
    // (remove_marker also stripped any leaf prefix; container path re-adds below)
    let (tag, content) = match &image_url {
        Some(_) => ("img", None),
        None => ("span", Some(glyph)),
    };
    let mut attrs = std::collections::HashMap::new();
    attrs.insert(
        "_pseudo".to_string(),
        serde_json::Value::String("marker".to_string()),
    );
    attrs.insert(
        "_marker".to_string(),
        serde_json::Value::String("__j2v_marker".to_string()),
    );
    if let Some(url) = &image_url {
        attrs.insert(
            "src".to_string(),
            serde_json::Value::String(url.clone()),
        );
    }
    let id = node.id.as_deref().map(|p| format!("{p}::__j2v_marker"));
    let marker = Node {
        tag: tag.to_string(),
        id,
        attrs,
        content,
        style: Some(marker_style_from(node.style.as_ref())),
        ..Default::default()
    };
    node.children.insert(0, marker);
}

/// HTML attribute as an integer (`start="5"` / `"value": 5` in JSON).
fn attr_int(node: &Node, name: &str) -> Option<i32> {
    match node.attrs.get(name)? {
        serde_json::Value::String(s) => s.trim().parse::<i32>().ok(),
        serde_json::Value::Number(n) => n.as_i64().map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32),
        _ => None,
    }
}

/// Boolean HTML attribute (`reversed` present and not `"false"`/`false`).
fn attr_bool_true(node: &Node, name: &str) -> bool {
    match node.attrs.get(name) {
        None => false,
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => !s.trim().eq_ignore_ascii_case("false"),
        Some(_) => true,
    }
}

/// `<ol type="1|a|A|i|I">` → default `list-style-type` (HTML Phase 1).
fn ol_type_attr_style_type(node: &Node) -> Option<String> {
    let t = node.attrs.get("type")?.as_str()?;
    Some(match t.trim() {
        "1" => "decimal",
        "a" => "lower-alpha",
        "A" => "upper-alpha",
        "i" => "lower-roman",
        "I" => "upper-roman",
        _ => return None,
    }.to_string())
}

fn counter_visit(
    node: &mut Node,
    inherited: &InheritedListStyle,
    state: &mut CounterState,
) {
    // Marker pseudo-nodes are leaves with no counter/marker semantics.
    if node.attrs.get("_pseudo").and_then(|v| v.as_str()) == Some("marker") {
        return;
    }
    let tag = node.tag.to_ascii_lowercase();
    let style = node.style.as_ref();
    let typed_str = |get: &dyn Fn(&Style) -> &Option<String>, norm: &str| -> Option<String> {
        style
            .and_then(|s| get(s).clone())
            .or_else(|| style.and_then(|s| raw_decl_field(s, norm)).map(|v| v.to_string()))
    };
    let own_type = typed_str(&|s: &Style| &s.list_style_type, "liststyletype");
    let own_image = typed_str(&|s: &Style| &s.list_style_image, "liststyleimage");
    let own_position = style.and_then(|s| s.list_style_position);

    // Effective list style for this node's marker and its descendants.
    let eff = InheritedListStyle {
        style_type: own_type.clone().unwrap_or_else(|| inherited.style_type.clone()),
        position: own_position.unwrap_or(inherited.position),
        image: own_image.clone().unwrap_or_else(|| inherited.image.clone()),
    };
    let child_inherited = if tag == "ol" {
        InheritedListStyle {
            // HTML Phase 1: `<ol type>` supplies the default type; author
            // CSS `list-style-type` (`own_type`) still wins.
            style_type: own_type
                .clone()
                .or_else(|| ol_type_attr_style_type(node))
                .unwrap_or_else(|| "decimal".to_string()),
            position: eff.position,
            image: eff.image.clone(),
        }
    } else if tag == "ul" || tag == "menu" {
        InheritedListStyle {
            // HTML Phase 1: `<ul>`/`<menu>` reset to `disc` (author CSS wins).
            style_type: own_type.clone().unwrap_or_else(|| "disc".to_string()),
            position: eff.position,
            image: eff.image.clone(),
        }
    } else {
        eff.clone()
    };

    let display = style.and_then(|s| s.display);
    let is_list_item_display = display == Some(j2v_types::style::Display::ListItem);
    let is_li = tag == "li" || is_list_item_display;
    let display_suppressed = matches!(display, Some(d) if d != j2v_types::style::Display::ListItem);

    if tag == "ol" {
        // HTML Phase 1: `<ol start>` / `<ol reversed>` seed the counter so
        // the first item shows `start` (or the item count when reversed
        // without an explicit start).
        let reversed_ol = attr_bool_true(node, "reversed");
        let seed = match attr_int(node, "start") {
            Some(start) => {
                if reversed_ol {
                    start.saturating_add(1)
                } else {
                    start.saturating_sub(1)
                }
            }
            None => {
                if reversed_ol {
                    let k = node
                        .children
                        .iter()
                        .filter(|c| {
                            c.tag.eq_ignore_ascii_case("li")
                                || c.style.as_ref().and_then(|s| s.display)
                                    == Some(j2v_types::style::Display::ListItem)
                        })
                        .count() as i32;
                    k.saturating_add(1)
                } else {
                    0
                }
            }
        };
        state.reset("list-item", seed, reversed_ol);
    } else if tag == "ul" || tag == "menu" {
        state.reset("list-item", 0, false);
    }

    // HTML Phase 1 default list indentation: outside markers need a gutter.
    // Only when the author set no padding at all (typed or raw logical).
    // Mutation is deferred below (the immutable `style` borrow is still
    // live for the counter ops).
    let mut default_pad_rtl: Option<bool> = None;
    if (tag == "ol" || tag == "ul" || tag == "menu")
        && eff.position == j2v_types::style::ListStylePosition::Outside
    {
        let padding_unset = {
            let s = node.style.as_ref();
            let typed_unset = s.map_or(true, |s| {
                s.padding.is_none()
                    && s.padding_left.is_none()
                    && s.padding_right.is_none()
            });
            let raw_unset = s.map_or(true, |s| {
                !s.raw_css_decls.iter().any(|(k, _)| {
                    matches!(
                        norm_decl_key(k).as_str(),
                        "padding"
                            | "paddingleft"
                            | "paddingright"
                            | "paddinginlinestart"
                            | "paddinginlineend"
                            | "paddinginline"
                    )
                })
            });
            typed_unset && raw_unset
        };
        if padding_unset {
            let rtl = {
                let s = node.style.as_ref();
                s.and_then(|s| s.direction) == Some(j2v_types::style::Direction::Rtl)
                    || s.and_then(|s| raw_decl_field(s, "direction"))
                        .is_some_and(|v| v.trim().eq_ignore_ascii_case("rtl"))
            };
            default_pad_rtl = Some(rtl);
        }
    }

    // Author counters in spec order: reset, set, increment.
    let reset_raw = typed_str(&|s: &Style| &s.counter_reset, "counterreset");
    let set_raw = typed_str(&|s: &Style| &s.counter_set, "counterset");
    let incr_raw = typed_str(&|s: &Style| &s.counter_increment, "counterincrement");
    apply_counter_op(state, reset_raw.as_deref(), 0);
    apply_counter_op(state, set_raw.as_deref(), 1);
    apply_counter_op(state, incr_raw.as_deref(), 2);

    if let Some(rtl) = default_pad_rtl {
        let st = node.style.get_or_insert_with(Style::default);
        if rtl {
            st.padding_right = Some(j2v_types::values::LengthPercentage::Points(24.0));
        } else {
            st.padding_left = Some(j2v_types::values::LengthPercentage::Points(24.0));
        }
    }

    // Implicit `list-item` counter (CSS Lists 3): li increments by one
    // (decrements inside a reversed ol). Runs even when a flex/grid display
    // suppresses the marker box itself.
    if is_li {
        // HTML Phase 1: `<li value="N">` sets the counter directly (no
        // increment); following siblings step from N.
        if tag == "li" {
            if let Some(v) = attr_int(node, "value") {
                state.set("list-item", v);
            } else {
                let delta = if state.reversed.contains("list-item") { -1 } else { 1 };
                state.increment("list-item", delta);
            }
        } else {
            let delta = if state.reversed.contains("list-item") { -1 } else { 1 };
            state.increment("list-item", delta);
        }
    }

    // Resolve counter() content on synthesized pseudo-nodes.
    if let Some(expr) = node
        .attrs
        .get("_content_expr")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
    {
        let resolved = resolve_counter_content(&expr, state, &node.attrs.clone());
        node.content = Some(resolved);
    }

    if is_li && !display_suppressed {
        let value = state.top("list-item");
        sync_marker(node, &eff, value);
    }

    // Children share one counter scope: resets made by a child stay visible
    // to following siblings and are rolled back when this subtree ends.
    let snap = state.snapshot();
    for child in &mut node.children {
        counter_visit(child, &child_inherited, state);
    }
    state.restore(&snap);
}

/// Load-time pass: evaluates CSS counters over the tree in document order,
/// resolves `content: counter()` on pseudo-nodes, and synthesizes list
/// markers for `<li>`/`display: list-item` nodes. Idempotent across
/// re-cascades (markers/pseudo text are recomputed from scratch).
pub fn apply_counters_and_markers(nodes: &mut [Node]) {
    let mut state = CounterState::default();
    let inherited = InheritedListStyle::default();
    for node in nodes {
        counter_visit(node, &inherited, &mut state);
    }
}

/// Compiles `project.styles` and cascades the rules into every scene's
/// nodes in place. Normal rules only fill unset (`None`) slots, so inline
/// node styles win over them; `!important` rules overwrite. Applying twice
/// is idempotent. Returns any stylesheet diagnostics for warning surfaces.
/// Runs at load time, never per-frame.
pub fn apply_project_stylesheets(project: &mut Project) -> Vec<CssDiagnostic> {
    let mut diagnostics = Vec::new();

    // 1. User author stylesheets apply first (higher priority than built-ins).
    // Stylesheet/author keyframes are merged into
    // `ResolvedProject.keyframes` by the timeline resolver; keep the author
    // `Project` AST limited to its explicit top-level `keyframes{}` entries.
    if !project.styles.is_empty() {
        let ctx = CompileContext::from_meta(&project.meta);
        let sheet = compile_stylesheets_with_context(&project.styles, &ctx);
        for scene in &mut project.scenes {
            apply_sheets_to_nodes(&mut scene.nodes, &sheet);
        }
        apply_sheets_to_nodes(&mut project.overlays, &sheet);
        diagnostics = sheet.diagnostics;
    }

    // 2. Built-in standard animation library and utility classes (user-agent fallback)
    let builtin_sheet = crate::stylesheet::get_builtin_animation_sheet();
    for scene in &mut project.scenes {
        apply_sheets_to_nodes(&mut scene.nodes, builtin_sheet);
    }
    apply_sheets_to_nodes(&mut project.overlays, builtin_sheet);
    // Built-in keyframes are merged into `ResolvedProject.keyframes` by the
    // timeline resolver. Do not inject them into the author AST, otherwise
    // every project round-trip gains 12 unused keyframe definitions.

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stylesheet::compile_stylesheets;
    use j2v_types::values::Color;

    fn node_with(tag: &str, id: Option<&str>, class: Option<&str>) -> Node {
        let mut attrs = std::collections::HashMap::new();
        if let Some(c) = class {
            attrs.insert("class".to_string(), serde_json::Value::String(c.to_string()));
        }
        Node {
            tag: tag.to_string(),
            id: id.map(|s| s.to_string()),
            attrs,
            ..Default::default()
        }
    }

    #[test]
    fn selector_list_uses_max_matching_specificity() {
        // `.foo, #hero`: the id selector (1-0-0) must beat the class
        // selector (0-1-0) for node#hero.foo even though it sorts first.
        let sheet = compile_stylesheets(&[
            ".foo, #hero { color: #ff0000; }".to_string(),
            ".foo { color: #00ff00; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 2);
        let mut nodes = vec![node_with("div", Some("hero"), Some("foo"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let color = nodes[0].style.as_ref().and_then(|s| s.color).expect("color applied");
        assert!(
            color.r > 0.9 && color.g < 0.1 && color.b < 0.1,
            "id selector must win, got {:?}",
            color
        );
    }

    #[test]
    fn class_and_tag_selectors_cascade_by_specificity_then_order() {
        let sheet = compile_stylesheets(&[
            "div { color: #0000ff; }".to_string(),
            ".card { color: #00ff00; }".to_string(),
        ]);
        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let color = nodes[0].style.as_ref().and_then(|s| s.color).unwrap();
        assert!(color.g > 0.9 && color.r < 0.1, "class must beat tag, got {:?}", color);
    }

    #[test]
    fn inline_style_always_wins_over_sheets() {
        let sheet = compile_stylesheets(&[".card { color: #ff0000; }".to_string()]);
        let mut node = node_with("div", None, Some("card"));
        node.style = Some(j2v_types::style::Style {
            color: Some(Color::new(0.0, 0.0, 1.0, 1.0)),
            ..Default::default()
        });
        let mut nodes = vec![node];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        assert_eq!(
            nodes[0].style.as_ref().and_then(|s| s.color),
            Some(Color::new(0.0, 0.0, 1.0, 1.0))
        );
    }

    #[test]
    fn test_builtin_utility_classes_apply_without_styles() {
        let mut project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![j2v_types::scene::Scene {
                id: "s1".to_string(),
                duration: Some("3s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![node_with("div", None, Some("animate-spin"))],
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };

        let _ = apply_project_stylesheets(&mut project);
        assert!(project.keyframes.is_empty());
        assert!(crate::stylesheet::get_builtin_animation_sheet()
            .keyframes
            .contains_key("spin"));
        assert!(crate::stylesheet::get_builtin_animation_sheet()
            .keyframes
            .contains_key("bounce"));
        let anim = project.scenes[0].nodes[0]
            .style
            .as_ref()
            .and_then(|s| s.animation.as_deref())
            .expect("animation should be populated");
        assert!(anim.contains("spin") && anim.contains("1s") && anim.contains("linear") && anim.contains("infinite"));
    }

    fn is_color(node: &Node, r: f32, g: f32, b: f32) -> bool {
        node.style
            .as_ref()
            .and_then(|s| s.color)
            .is_some_and(|c| (c.r - r).abs() < 0.01 && (c.g - g).abs() < 0.01 && (c.b - b).abs() < 0.01)
    }

    fn parent_with(children: Vec<Node>) -> Node {
        Node {
            tag: "div".to_string(),
            children,
            ..Default::default()
        }
    }

    fn kid(tag: &str) -> Node {
        node_with(tag, None, None)
    }

    fn apply(css: &str, nodes: &mut Vec<Node>) {
        let sheet = compile_stylesheets(&[css.to_string()]);
        apply_sheets_to_nodes(nodes, &sheet);
    }

    #[test]
    fn nth_child_and_first_last_only_child() {
        let cases: &[(&str, &[usize])] = &[
            ("div:first-child { color: #ff0000; }", &[0]),
            ("div:last-child { color: #ff0000; }", &[3]),
            ("div:nth-child(2n) { color: #ff0000; }", &[1, 3]),
            ("div:nth-child(odd) { color: #ff0000; }", &[0, 2]),
            ("div:nth-last-child(2) { color: #ff0000; }", &[2]),
            ("div:only-child { color: #ff0000; }", &[]),
        ];
        for (css, expected) in cases {
            let mut nodes = vec![parent_with(vec![kid("div"), kid("div"), kid("div"), kid("div")])];
            apply(css, &mut nodes);
            for (i, child) in nodes[0].children.iter().enumerate() {
                assert_eq!(
                    is_color(child, 1.0, 0.0, 0.0),
                    expected.contains(&i),
                    "{css} child {i}"
                );
            }
        }
        let mut nodes = vec![parent_with(vec![kid("div")])];
        apply("div:only-child { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn nth_of_type_distinguishes_tags() {
        let mut nodes = vec![parent_with(vec![kid("h1"), kid("p"), kid("h1"), kid("p")])];
        apply("p:nth-of-type(2) { color: #ff0000; }", &mut nodes);
        assert!(!is_color(&nodes[0].children[1], 1.0, 0.0, 0.0));
        assert!(is_color(&nodes[0].children[3], 1.0, 0.0, 0.0));

        let mut nodes = vec![parent_with(vec![kid("h1"), kid("p"), kid("h1"), kid("p")])];
        apply("h1:nth-of-type(2) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0].children[2], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn sibling_combinators_adjacent_and_general() {
        let mut nodes = vec![parent_with(vec![
            node_with("div", None, Some("lead")),
            kid("p"),
            kid("span"),
            kid("p"),
            kid("p"),
        ])];
        apply(
            ".lead + p { color: #ff0000; } .lead ~ p { background-color: #00ff00; }",
            &mut nodes,
        );
        let kids = &nodes[0].children;
        let bg_green = |n: &Node| {
            n.style.as_ref().and_then(|s| s.background_color).is_some_and(|c| {
                (c.r - 0.0).abs() < 0.01 && (c.g - 1.0).abs() < 0.01 && (c.b - 0.0).abs() < 0.01
            })
        };
        assert!(is_color(&kids[1], 1.0, 0.0, 0.0) && bg_green(&kids[1]));
        assert!(!is_color(&kids[2], 1.0, 0.0, 0.0) && !bg_green(&kids[2]));
        assert!(!is_color(&kids[3], 1.0, 0.0, 0.0) && bg_green(&kids[3]));
        assert!(!is_color(&kids[4], 1.0, 0.0, 0.0) && bg_green(&kids[4]));
    }

    #[test]
    fn attribute_selectors_all_operators_and_j2v_fields() {
        fn attr_node(pairs: &[(&str, &str)]) -> Node {
            let mut attrs = std::collections::HashMap::new();
            for (k, v) in pairs {
                attrs.insert(k.to_string(), serde_json::Value::String(v.to_string()));
            }
            Node {
                tag: "div".to_string(),
                attrs,
                ..Default::default()
            }
        }
        let selectors = [
            "[data-tier] { color: #ff0000; }",
            "[data-tier=\"pro\"] { color: #ff0000; }",
            "[data-tier^=\"p\"] { color: #ff0000; }",
            "[data-tier$=\"o\"] { color: #ff0000; }",
            "[data-tier*=\"r\"] { color: #ff0000; }",
            "[data-tags~=\"fast\"] { color: #ff0000; }",
        ];
        for css in selectors {
            let mut nodes = vec![
                attr_node(&[("data-tier", "pro"), ("data-tags", "fast slow")]),
                attr_node(&[("data-tags", "slow")]),
            ];
            apply(css, &mut nodes);
            assert!(is_color(&nodes[0], 1.0, 0.0, 0.0), "{css} must match pro node");
            assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0), "{css} must not match free node");
        }

        let mut themed = attr_node(&[]);
        themed.role = Some("headline".to_string());
        themed.surface = Some("dark".to_string());
        let mut nodes = vec![themed, attr_node(&[])];
        apply("[role=\"headline\"] { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));

        let mut themed = attr_node(&[]);
        themed.role = Some("headline".to_string());
        themed.surface = Some("dark".to_string());
        let mut nodes = vec![themed, attr_node(&[])];
        apply("[surface=\"dark\"] { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));
    }

    #[test]
    fn functional_pseudo_classes_not_is_where_specificity() {
        let mut nodes = vec![
            node_with("div", None, Some("card")),
            node_with("div", None, Some("card muted")),
        ];
        apply(".card:not(.muted) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));

        // `:is(#hero, .card)` takes the (1,0,0) specificity of its strongest
        // argument even when only `.card` matches, beating a later `.card`.
        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply(
            ":is(#hero, .card) { color: #ff0000; } .card { color: #00ff00; }",
            &mut nodes,
        );
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));

        // `:where(#hero.card)` has zero specificity and loses to plain `div`.
        let mut nodes = vec![node_with("div", Some("hero"), Some("card"))];
        apply(
            "div { color: #0000ff; } :where(#hero.card) { color: #ff0000; }",
            &mut nodes,
        );
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0));
    }

    #[test]
    fn empty_and_root_pseudo_classes() {
        let mut with_content = kid("div");
        with_content.content = Some("hi".to_string());
        let mut with_child = kid("div");
        with_child.children = vec![kid("span")];
        let mut nodes = vec![kid("div"), with_content, with_child];
        apply(":empty { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[2], 1.0, 0.0, 0.0));

        let mut nodes = vec![parent_with(vec![kid("div")])];
        apply(":root { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn root_custom_properties_inherit_across_nested_children_and_allow_override() {
        let css = ":root { --c: #ff0000; } \
                   .a { --c: #0000ff; color: var(--c); } \
                   .b { color: var(--c); } \
                   .plain { color: var(--c); }";
        let sheet = compile_stylesheets(&[css.to_string()]);
        assert!(sheet.root_custom_properties.contains_key("--c"), "sheet root vars: {:?}", sheet.root_custom_properties);
        let mut a = node_with("div", None, Some("a"));
        a.children = vec![node_with("span", None, Some("b"))];
        let mut nodes = vec![a, node_with("div", None, Some("plain"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let ctx = j2v_types::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::compute_node_styles(&mut nodes, &ctx);
        assert!(is_color(&nodes[1], 1.0, 0.0, 0.0), ":root var must seed sibling top-level node");
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0), "own --c overrides :root");
        assert!(is_color(&nodes[0].children[0], 0.0, 0.0, 1.0), "child inherits overridden --c");
    }

    #[test]
    fn unsupported_pseudo_element_and_hover_emit_diagnostic_and_never_match() {
        // `::first-line` is still unsupported, `:hover` is interactive, but
        // `::before` is now a supported rule — it just synthesizes nothing
        // here because it declares no `content`.
        let sheet = compile_stylesheets(&[(
            ".card:hover { color: #ff0000; } \
             .card::first-line { color: #00ff00; } \
             .card::before { color: #00ff00; } \
             .card { color: #0000ff; }"
        )
            .to_string()]);
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("interactive/dynamic") && d.message.contains(":hover")), "{:?}", sheet.diagnostics);
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("pseudo-element") && d.message.contains("first-line")), "{:?}", sheet.diagnostics);
        assert!(!sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains(":before")), "{:?}", sheet.diagnostics);
        assert_eq!(sheet.rules.len(), 2);

        let mut nodes = vec![node_with("div", None, Some("card"))];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0));
        assert!(nodes[0].children.is_empty(), "no content => no synthesized node");
    }

    #[test]
    fn pseudo_child_resolves_var_and_legacy_single_colon() {
        // Legacy `:before` compiles like `::before`, and the synthesized
        // child inherits the origin's custom properties, so `var()` in
        // its other declarations resolves in the computed-style pass.
        let mut nodes = vec![node_with("div", None, Some("a"))];
        apply(
            ".a { --accent: #0000ff; } .a:before { content: \"x\"; color: var(--accent); }",
            &mut nodes,
        );
        let ctx = j2v_types::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::compute_node_styles(&mut nodes, &ctx);
        assert_eq!(nodes[0].children.len(), 1, "{:?}", nodes[0].children);
        assert_eq!(nodes[0].children[0].content.as_deref(), Some("x"));
        assert!(is_color(&nodes[0].children[0], 0.0, 0.0, 1.0));
    }

    fn pseudo_kind(node: &Node) -> Option<&str> {
        node.attrs.get("_pseudo").and_then(|v| v.as_str())
    }

    #[test]
    fn pseudo_before_inserts_text_span_at_index_zero() {
        let mut nodes = vec![node_with("div", Some("hero"), Some("badge"))];
        nodes[0].children = vec![kid("span")];
        apply(".badge::before { content: \"★ \"; color: #f97316; }", &mut nodes);
        let kids = &nodes[0].children;
        assert_eq!(kids.len(), 2);
        assert_eq!(kids[0].tag, "span");
        assert_eq!(pseudo_kind(&kids[0]), Some("before"));
        assert_eq!(kids[0].id.as_deref(), Some("hero::__before"));
        assert_eq!(kids[0].content.as_deref(), Some("★ "));
        assert!(is_color(&kids[0], 249.0 / 255.0, 115.0 / 255.0, 22.0 / 255.0), "{:?}", kids[0].style);
        // The originating element itself is untouched by the pseudo rule.
        assert!(!is_color(&nodes[0], 249.0 / 255.0, 115.0 / 255.0, 22.0 / 255.0));
    }

    #[test]
    fn pseudo_after_empty_content_inserts_decorative_div_at_end() {
        let mut nodes = vec![node_with("div", None, Some("card"))];
        nodes[0].children = vec![kid("span")];
        apply(
            ".card::after { content: \"\"; position: absolute; width: 4px; height: 100%; background-color: #2563eb; }",
            &mut nodes,
        );
        let kids = &nodes[0].children;
        assert_eq!(kids.len(), 2);
        let after = &kids[1];
        assert_eq!(after.tag, "div");
        assert_eq!(pseudo_kind(after), Some("after"));
        assert_eq!(after.content, None);
        let style = after.style.as_ref().expect("pseudo style");
        assert!(
            style
                .background_color
                .is_some_and(|c| (c.r - 37.0 / 255.0).abs() < 0.01
                    && (c.g - 99.0 / 255.0).abs() < 0.01
                    && (c.b - 235.0 / 255.0).abs() < 0.01),
            "{:?}",
            style.background_color
        );
        assert_eq!(style.width, Some(j2v_types::LengthPercentageAuto::Points(4.0)));
    }

    #[test]
    fn pseudo_content_attr_and_concatenation_resolve_from_origin() {
        let mut tagged = node_with("div", None, Some("tag"));
        tagged.attrs.insert(
            "data-prefix".to_string(),
            serde_json::Value::String("pre-".to_string()),
        );
        tagged.attrs.insert(
            "data-index".to_string(),
            serde_json::Value::String("7".to_string()),
        );
        let mut nodes = vec![tagged];
        apply(
            ".tag::before { content: attr(data-prefix); } \
             .tag::after { content: \"[\" attr(data-index) \"] \"; }",
            &mut nodes,
        );
        assert_eq!(nodes[0].children.len(), 2, "{:?}", nodes[0].children);
        assert_eq!(nodes[0].children[0].content.as_deref(), Some("pre-"));
        assert_eq!(nodes[0].children[1].content.as_deref(), Some("[7] "));
    }

    #[test]
    fn pseudo_first_child_isolation_survives_second_cascade() {
        let mut nodes = vec![parent_with(vec![
            node_with("div", None, Some("item")),
            node_with("div", None, Some("item")),
        ])];
        let sheet = compile_stylesheets(&[(
            ".item:first-child { color: #ff0000; } \
             .item::before { content: \"•\"; }"
        )
            .to_string()]);
        // Twice: the second pass re-matches against a tree that already
        // contains synthesized children.
        apply_sheets_to_nodes(&mut nodes, &sheet);
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let items = &nodes[0].children;
        assert_eq!(items.len(), 2, "pseudo nodes attach to items, not the parent");
        assert!(is_color(&items[0], 1.0, 0.0, 0.0), "first real item keeps :first-child");
        assert!(!is_color(&items[1], 1.0, 0.0, 0.0));
        for item in items {
            assert_eq!(item.children.len(), 1, "exactly one ::before per item");
            assert_eq!(pseudo_kind(&item.children[0]), Some("before"));
            assert_eq!(item.children[0].content.as_deref(), Some("•"));
        }
    }

    #[test]
    fn pseudo_synthesis_is_idempotent_across_double_cascade() {
        let mut nodes = vec![node_with("div", None, Some("a"))];
        let sheet = compile_stylesheets(&[(
            ".a::before { content: \"x\"; color: #ff0000; } \
             .a::after { content: \"\"; background-color: #0000ff; }"
        )
            .to_string()]);
        apply_sheets_to_nodes(&mut nodes, &sheet);
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let kids = &nodes[0].children;
        assert_eq!(kids.len(), 2, "exactly one ::before and one ::after: {kids:?}");
        assert_eq!(pseudo_kind(&kids[0]), Some("before"));
        assert_eq!(pseudo_kind(&kids[1]), Some("after"));
    }

    #[test]
    fn pseudo_skips_replaced_tags_and_content_none() {
        let mut nodes = vec![
            node_with("img", None, Some("a")),
            node_with("div", None, Some("b")),
            node_with("div", None, Some("c")),
        ];
        apply(
            ".a::before { content: \"x\"; } \
             .b::before { content: none; } \
             .c::before { content: normal; }",
            &mut nodes,
        );
        assert!(nodes.iter().all(|n| n.children.is_empty()), "{nodes:?}");
    }

    #[test]
    fn pseudo_empty_matches_only_real_nodes_on_second_pass() {
        // `:empty` must not be disturbed by a synthesized child: the div
        // was empty for matching purposes in pass 1 and stays matched in
        // pass 2 even though it now physically has a ::before child.
        let mut nodes = vec![node_with("div", None, Some("a"))];
        let sheet = compile_stylesheets(&[(
            ".a:empty { background-color: #ff0000; } \
             .a::before { content: \"x\"; }"
        )
            .to_string()]);
        apply_sheets_to_nodes(&mut nodes, &sheet);
        apply_sheets_to_nodes(&mut nodes, &sheet);
        let bg = nodes[0]
            .style
            .as_ref()
            .and_then(|s| s.background_color);
        assert_eq!(bg, Some(Color::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(nodes[0].children.len(), 1);
    }

    fn compute(nodes: &mut Vec<Node>) {
        let ctx = j2v_types::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::compute_node_styles(nodes, &ctx);
    }

    #[test]
    fn revert_layer_rolls_back_only_current_layer() {
        let mut nodes = vec![node_with("div", None, Some("x"))];
        apply(
            "@layer a { .x { color: #0000ff; background-color: #0000ff; } } \
             @layer b { .x { color: #ff0000; } .x { color: revert-layer; } }",
            &mut nodes,
        );
        compute(&mut nodes);
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0), "revert-layer keeps layer a color: {:?}", nodes[0].style);
        let bg = nodes[0].style.as_ref().and_then(|s| s.background_color);
        assert_eq!(bg, Some(Color::new(0.0, 0.0, 1.0, 1.0)), "other props untouched");

        // With no lower layer, revert-layer falls back to initial.
        let mut nodes = vec![node_with("div", None, Some("x"))];
        apply(
            "@layer b { .x { color: #ff0000; } .x { color: revert-layer; } }",
            &mut nodes,
        );
        compute(&mut nodes);
        assert!(!is_color(&nodes[0], 1.0, 0.0, 0.0), "no lower layer => initial, not red");
        assert!(is_color(&nodes[0], 1.0, 1.0, 1.0), "initial color is the root color");

        // `all: revert-layer` rolls back every property to the lower layer.
        let mut nodes = vec![node_with("div", None, Some("x"))];
        apply(
            "@layer a { .x { color: #0000ff; } } \
             @layer b { .x { color: #ff0000; background-color: #ff0000; } .x { all: revert-layer; } }",
            &mut nodes,
        );
        compute(&mut nodes);
        assert!(is_color(&nodes[0], 0.0, 0.0, 1.0), "all: revert-layer restores layer a");
        assert_eq!(
            nodes[0].style.as_ref().and_then(|s| s.background_color),
            None,
            "same-layer background discarded, none in lower layer"
        );
    }

    #[test]
    fn revert_discards_author_declarations() {
        let mut nodes = vec![node_with("div", None, Some("x"))];
        apply(".x { color: #ff0000; } .x { color: revert; }", &mut nodes);
        compute(&mut nodes);
        assert!(!is_color(&nodes[0], 1.0, 0.0, 0.0), "revert drops author red");
        assert!(is_color(&nodes[0], 1.0, 1.0, 1.0), "falls back to inherited/root color");
    }

    fn bg_is_color(node: &Node, r: f32, g: f32, b: f32) -> bool {
        node.style
            .as_ref()
            .and_then(|s| s.background_color)
            .is_some_and(|c| (c.r - r).abs() < 0.01 && (c.g - g).abs() < 0.01 && (c.b - b).abs() < 0.01)
    }

    #[test]
    fn has_scopes_and_negation_match_on_arena() {
        // Descendant (grandchild) vs child scope.
        let make = || {
            vec![{
                let mut inner = parent_with(vec![kid("span")]);
                inner.children[0].attrs.insert(
                    "class".to_string(),
                    serde_json::Value::String("b".to_string()),
                );
                let mut root = node_with("div", None, Some("a"));
                root.children = vec![inner];
                root
            }]
        };
        let mut nodes = make();
        apply(".a:has(.b) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0), "descendant :has");
        let mut nodes = make();
        apply(".a:has(> .b) { color: #ff0000; }", &mut nodes);
        assert!(!is_color(&nodes[0], 1.0, 0.0, 0.0), "child :has rejects grandchild");

        // Sibling scopes + :not(:has(...)).
        let mut nodes = vec![parent_with(vec![
            node_with("div", None, Some("lead")),
            kid("p"),
            node_with("p", None, Some("tail")),
        ])];
        apply(
            ".lead:has(+ p) { color: #ff0000; } .lead:has(~ .tail) { background-color: #ff0000; }",
            &mut nodes,
        );
        let lead_fresh = &nodes[0].children[0];
        assert!(is_color(lead_fresh, 1.0, 0.0, 0.0), ":has(+ p)");
        assert!(bg_is_color(lead_fresh, 1.0, 0.0, 0.0), ":has(~ .tail)");

        let mut nodes = vec![node_with("div", None, None), parent_with(vec![node_with("span", None, Some("b"))])];
        apply("div:not(:has(.b)) { color: #ff0000; }", &mut nodes);
        assert!(is_color(&nodes[0], 1.0, 0.0, 0.0));
        assert!(!is_color(&nodes[1], 1.0, 0.0, 0.0));
    }

    #[test]
    fn nth_child_of_selector_filters_siblings() {
        let make = || {
            vec![parent_with(vec![
                node_with("span", None, Some("item")),
                kid("span"),
                node_with("span", None, Some("item")),
                node_with("span", None, Some("item")),
            ])]
        };
        let mut nodes = make();
        apply("span:nth-child(2 of .item) { background-color: #ff0000; }", &mut nodes);
        let reds: Vec<usize> = nodes[0]
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| bg_is_color(c, 1.0, 0.0, 0.0))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(reds, vec![2]);

        let mut nodes = make();
        apply("span:nth-last-child(odd of .item) { background-color: #ff0000; }", &mut nodes);
        let reds: Vec<usize> = nodes[0]
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| bg_is_color(c, 1.0, 0.0, 0.0))
            .map(|(i, _)| i)
            .collect();
        // .item positions from the end: idx3=1st(odd), idx2=2nd, idx0=3rd(odd).
        assert_eq!(reds, vec![0, 3]);
    }

    #[test]
    fn container_size_query_matches_definite_ancestor() {
        let mut box_node = node_with("div", None, Some("box"));
        box_node.style = Some(j2v_types::style::Style {
            width: Some(j2v_types::LengthPercentageAuto::Points(400.0)),
            ..Default::default()
        });
        box_node.children = vec![node_with("span", None, Some("inner"))];
        let mut nodes = vec![box_node];
        apply(
            ".box { container-type: inline-size; } \
             @container (min-width: 300px) { .inner { color: #ff0000; } } \
             @container (max-width: 300px) { .inner { background-color: #ff0000; } }",
            &mut nodes,
        );
        let inner = &nodes[0].children[0];
        assert!(is_color(inner, 1.0, 0.0, 0.0), "400px satisfies min-width 300px");
        assert!(!bg_is_color(inner, 1.0, 0.0, 0.0), "400px fails max-width 300px");
        let style = nodes[0].style.as_ref().expect("box style");
        assert_eq!(style.container_type.as_deref(), Some("inline-size"));

        // style(...) queries are diagnosed and skipped, other rules survive.
        let sheet = compile_stylesheets(&[
            "@container style(--mode: dark) { .inner { color: #ff0000; } } \
             .inner { color: #0000ff; }"
                .to_string(),
        ]);
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("style(...)")), "{:?}", sheet.diagnostics);
        assert!(sheet.container_rules.is_empty());
        assert_eq!(sheet.rules.len(), 1);
    }

    #[test]
    fn property_inherits_false_seeds_initial_even_via_plain_compute() {
        let sheet = compile_stylesheets(&[(
            "@property --x { syntax: \"<color>\"; inherits: false; initial-value: #ff0000; } \
             .a { --x: #00ff00; color: var(--x); } .b { color: var(--x); }"
        )
            .to_string()]);
        let reg = sheet.registered_properties.get("--x").expect("registered --x");
        assert_eq!(reg.syntax, "<color>");
        assert!(!reg.inherits);
        // lightningcss serializes the color in its shortest form.
        assert_eq!(
            reg.initial_value.as_deref().and_then(Color::parse),
            Some(Color::new(1.0, 0.0, 0.0, 1.0))
        );

        let mut a = node_with("div", None, Some("a"));
        a.children = vec![node_with("span", None, Some("b"))];
        let mut nodes = vec![a];
        apply_sheets_to_nodes(&mut nodes, &sheet);
        // Plain compute (no registered props passed): cascade seeding of the
        // initial value is what resets the child.
        compute(&mut nodes);
        assert!(is_color(&nodes[0], 0.0, 1.0, 0.0));
        assert!(is_color(&nodes[0].children[0], 1.0, 0.0, 0.0));
    }

    #[test]
    fn phase8_nested_counters_resolve_in_before_content() {
        let step = |text: &str| {
            let mut n = node_with("div", None, Some("step"));
            n.content = Some(text.to_string());
            n
        };
        let mut wrap = node_with("div", None, Some("plain"));
        wrap.children = vec![step("a"), step("b"), step("c")];
        let mut nodes = vec![wrap];
        apply(
            ".plain { counter-reset: step 0; } \
             .step { counter-increment: step; } \
             .step::before { content: counter(step, upper-roman) \". \"; }",
            &mut nodes,
        );
        let got: Vec<Option<String>> = nodes[0]
            .children
            .iter()
            .map(|s| s.children.first().and_then(|b| b.content.clone()))
            .collect();
        assert_eq!(
            got,
            vec![
                Some("I. ".to_string()),
                Some("II. ".to_string()),
                Some("III. ".to_string())
            ]
        );
    }

    #[test]
    fn phase8_counter_set_and_nested_counters() {
        let item = |class: &str| node_with("div", None, Some(class));
        let mut nodes = vec![node_with("div", None, Some("plain"))];
        nodes[0].children = vec![item("outer"), item("outer jump")];
        // Inner items number via counters(); counter-set jumps the second
        // outer item to 5 (then its increment makes 6).
        nodes[0].children[0].children = vec![item("inner"), item("inner")];
        nodes[0].children[1].children = vec![item("inner"), item("inner"), item("inner")];
        apply(
            ".plain { counter-reset: outer 0; } \
             .outer { counter-increment: outer; } \
             .outer.jump { counter-set: outer 5; } \
             .inner { counter-increment: inner; } \
             .inner::before { content: counters(outer, \".\") \"/\" counter(inner); }",
            &mut nodes,
        );
        let first = &nodes[0].children[0].children;
        assert_eq!(first[1].children[0].content.as_deref(), Some("1/2"));
        let second = &nodes[0].children[1].children;
        assert_eq!(second[2].children[0].content.as_deref(), Some("6/3"));
    }

    #[test]
    fn phase8_list_markers_ua_defaults_and_flex_suppression() {
        let li = |text: &str| {
            let mut n = node_with("li", None, None);
            n.content = Some(text.to_string());
            n
        };
        let mut ol = node_with("ol", None, None);
        ol.children = vec![li("one"), li("two")];
        let mut ul = node_with("ul", None, None);
        ul.children = vec![li("a"), li("b")];
        let mut flex_li = li("flexed");
        flex_li.style = Some(Style {
            display: Some(j2v_types::style::Display::Flex),
            ..Default::default()
        });
        let mut ul2 = node_with("ul", None, None);
        ul2.children = vec![flex_li];
        let mut boxed = li("boxed");
        boxed.style = Some(Style {
            list_style_type: Some("square".to_string()),
            list_style_position: Some(j2v_types::style::ListStylePosition::Inside),
            ..Default::default()
        });
        let mut ul3 = node_with("ul", None, None);
        ul3.children = vec![boxed];
        let mut none_li = li("plain");
        none_li.style = Some(Style {
            list_style: Some("none".to_string()),
            list_style_type: Some("none".to_string()),
            ..Default::default()
        });
        let mut ul4 = node_with("ul", None, None);
        ul4.children = vec![none_li];
        let mut nodes = vec![ol, ul, ul2, ul3, ul4];
        for _ in 0..2 {
            // Twice: markers must stay idempotent across re-cascades.
            let sheet = compile_stylesheets(&[String::new()]);
            apply_sheets_to_nodes(&mut nodes, &sheet);
        }
        assert_eq!(nodes[0].children[0].content.as_deref(), Some("1. one"));
        assert_eq!(nodes[0].children[1].content.as_deref(), Some("2. two"));
        assert_eq!(nodes[1].children[0].content.as_deref(), Some("• a"));
        assert!(nodes[1].children[0].children.is_empty());
        assert_eq!(nodes[2].children[0].content.as_deref(), Some("flexed"));
        assert_eq!(nodes[3].children[0].content.as_deref(), Some("▪ boxed"));
        assert_eq!(nodes[4].children[0].content.as_deref(), Some("plain"));
    }

    #[test]
    fn html_phase1_ol_attrs_and_li_value() {
        use j2v_types::values::LengthPercentage;
        let li = |text: &str, value: Option<i32>| {
            let mut n = node_with("li", None, None);
            n.content = Some(text.to_string());
            if let Some(v) = value {
                n.attrs.insert(
                    "value".to_string(),
                    serde_json::Value::String(v.to_string()),
                );
            }
            n
        };
        let ol = |attrs: &[(&str, &str)], items: Vec<Node>| {
            let mut n = node_with("ol", None, None);
            for (k, v) in attrs {
                n.attrs
                    .insert(k.to_string(), serde_json::Value::String(v.to_string()));
            }
            n.children = items;
            n
        };
        let mut nodes = vec![
            ol(
                &[("reversed", "")],
                vec![li("a", None), li("b", None), li("c", None)],
            ),
            ol(&[("start", "5")], vec![li("a", None), li("b", None)]),
            ol(
                &[("type", "A")],
                vec![li("a", None), li("b", None)],
            ),
            ol(
                &[],
                vec![li("a", Some(10)), li("b", None), li("c", None)],
            ),
            // Author CSS type overrides the `type` attribute default.
            {
                let mut n = ol(
                    &[("type", "A")],
                    vec![li("a", None), li("b", None)],
                );
                n.style = Some(Style {
                    list_style_type: Some("lower-roman".to_string()),
                    ..Default::default()
                });
                n
            },
        ];
        let sheet = compile_stylesheets(&[String::new()]);
        apply_sheets_to_nodes(&mut nodes, &sheet);

        assert_eq!(nodes[0].children[0].content.as_deref(), Some("3. a"));
        assert_eq!(nodes[0].children[1].content.as_deref(), Some("2. b"));
        assert_eq!(nodes[0].children[2].content.as_deref(), Some("1. c"));

        assert_eq!(nodes[1].children[0].content.as_deref(), Some("5. a"));
        assert_eq!(nodes[1].children[1].content.as_deref(), Some("6. b"));

        assert_eq!(nodes[2].children[0].content.as_deref(), Some("A. a"));
        assert_eq!(nodes[2].children[1].content.as_deref(), Some("B. b"));

        assert_eq!(nodes[3].children[0].content.as_deref(), Some("10. a"));
        assert_eq!(nodes[3].children[1].content.as_deref(), Some("11. b"));
        assert_eq!(nodes[3].children[2].content.as_deref(), Some("12. c"));

        assert_eq!(nodes[4].children[0].content.as_deref(), Some("i. a"));
        assert_eq!(nodes[4].children[1].content.as_deref(), Some("ii. b"));

        // Default outside-marker gutter (author padding unset).
        for n in &nodes {
            assert_eq!(
                n.style.as_ref().and_then(|s| s.padding_left.clone()),
                Some(LengthPercentage::Points(24.0)),
                "ol should gain default 24px start padding"
            );
        }
    }

    #[test]
    fn html_phase1_nested_ul_and_menu_reset_to_disc() {
        let li = |text: &str| {
            let mut n = node_with("li", None, None);
            n.content = Some(text.to_string());
            n
        };
        let wrap = |tag: &str, items: Vec<Node>| {
            let mut n = node_with(tag, None, None);
            n.children = items;
            n
        };
        let mut nodes = vec![
            // `<ul>`/`<menu>` nested inside `<ol>` must reset to `disc`,
            // not inherit `decimal`.
            wrap("ol", vec![wrap("ul", vec![li("nested-ul")])]),
            wrap("ol", vec![wrap("menu", vec![li("nested-menu")])]),
            wrap("menu", vec![li("top-menu")]),
        ];
        let sheet = compile_stylesheets(&[String::new()]);
        apply_sheets_to_nodes(&mut nodes, &sheet);

        assert_eq!(
            nodes[0].children[0].children[0].content.as_deref(),
            Some("• nested-ul")
        );
        assert_eq!(
            nodes[1].children[0].children[0].content.as_deref(),
            Some("• nested-menu")
        );
        assert_eq!(
            nodes[2].children[0].content.as_deref(),
            Some("• top-menu")
        );
    }
}
