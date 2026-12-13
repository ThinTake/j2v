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

/// Anchor scope of a `:has(...)` relative selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HasScope {
    /// `:has(.b)` — any descendant.
    Descendant,
    /// `:has(> .b)` — a direct child.
    Child,
    /// `:has(+ .b)` — the next sibling.
    NextSibling,
    /// `:has(~ .b)` — any later sibling.
    LaterSibling,
}

/// One `:has(...)` clause extracted from a selector (`parcel_selectors`
/// matches `Component::Has` as `unreachable!()`, so the cascade evaluates
/// these against `DomArena` itself; the clause text is stripped from
/// `CompiledSelector::raw`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasClause {
    /// Scope of the first relative selector in `inner_raw` (individual list
    /// items may declare their own leading combinator).
    pub scope: HasScope,
    /// The full `:has(...)` argument (a selector list), combinators kept.
    pub inner_raw: String,
    /// `true` for `:not(:has(...))`.
    pub negated: bool,
}

/// One `:nth-child(An+B of S)` / `:nth-last-child(An+B of S)` clause
/// (`parcel_selectors` matches `Component::NthOf` as `todo!()`, so these are
/// evaluated against `DomArena` by the cascade; stripped from `raw`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NthOfClause {
    pub is_last: bool,
    pub a: i32,
    pub b: i32,
    /// The `S` selector list text.
    pub selectors_raw: String,
    pub negated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSelector {
    /// Canonical CSS representation of one selector (no top-level commas).
    /// For `::before`/`::after` selectors the trailing pseudo-element is
    /// stripped so this is the originating element's selector. `:has(...)`
    /// and `:nth-*(... of S)` clauses are likewise stripped here and carried
    /// in `has_clauses` / `nth_of_clauses` for manual cascade evaluation.
    pub raw: String,
    /// Exact packed specificity from `parcel_selectors::parser::Selector::specificity()`,
    /// including `(0, 0, 1)` for a `::before`/`::after` pseudo-element, plus
    /// the Selectors-4 `:has` contribution (max inner specificity, zero
    /// inside `:where(...)`).
    pub specificity: u32,
    /// `Some(Before)`/`Some(After)` for generated-content rules, else `None`.
    pub pseudo: Option<PseudoTarget>,
    pub has_clauses: Vec<HasClause>,
    pub nth_of_clauses: Vec<NthOfClause>,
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
                Some(stripped) => {
                    let (base, has_clauses, nth_of_clauses, extra_spec) =
                        extract_relational(&stripped);
                    out.push(CompiledSelector {
                        raw: base,
                        specificity: sel.specificity().saturating_add(extra_spec),
                        pseudo,
                        has_clauses,
                        nth_of_clauses,
                    });
                }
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

/// Splits a selector list on top-level commas (paren/bracket/quote aware).
pub(crate) fn split_selector_list_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for ch in s.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            cur.push(ch);
            escaped = true;
            continue;
        }
        if ch == '\'' && !in_double {
            in_single = !in_single;
        } else if ch == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match ch {
                '(' => paren += 1,
                ')' => paren -= 1,
                '[' => bracket += 1,
                ']' => bracket -= 1,
                ',' if paren <= 0 && bracket <= 0 => {
                    let part = cur.trim().to_string();
                    if !part.is_empty() {
                        out.push(part);
                    }
                    cur.clear();
                    continue;
                }
                _ => {}
            }
        }
        cur.push(ch);
    }
    let part = cur.trim().to_string();
    if !part.is_empty() {
        out.push(part);
    }
    out
}

/// Splits one relative selector into its scope and the remaining selector
/// text (leading `>`/`+`/`~` combinator removed).
pub(crate) fn parse_relative_selector(item: &str) -> (HasScope, String) {
    let trimmed = item.trim();
    let (scope, rest) = match trimmed.strip_prefix('>') {
        Some(r) => (HasScope::Child, r),
        None => match trimmed.strip_prefix('+') {
            Some(r) => (HasScope::NextSibling, r),
            None => match trimmed.strip_prefix('~') {
                Some(r) => (HasScope::LaterSibling, r),
                None => (HasScope::Descendant, trimmed),
            },
        },
    };
    (scope, rest.trim().to_string())
}

fn find_ascii_ci(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || from > h.len().saturating_sub(n.len()) {
        return None;
    }
    let mut i = from;
    while i + n.len() <= h.len() {
        if h[i..i + n.len()].eq_ignore_ascii_case(n) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Byte index of the `)` matching the `(` at `open`, skipping quoted spans
/// and bracketed attribute selectors. Inputs are CSS text; all delimiter
/// bytes are ASCII so byte slicing at returned indices is boundary-safe.
fn matching_paren(s: &str, open: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut depth = 0i32;
    let mut bracket = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut i = open;
    while i < b.len() {
        let c = b[i] as char;
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match c {
                '[' => bracket += 1,
                ']' => bracket -= 1,
                '(' if bracket <= 0 => depth += 1,
                ')' if bracket <= 0 => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// Function parens enclosing byte `pos`, outermost first:
/// `(lowercase-name, colon-start-byte, open-paren-byte)`.
fn enclosing_functions(s: &str, pos: usize) -> Vec<(String, usize, usize)> {
    let b = s.as_bytes();
    let mut stack: Vec<(String, usize, usize)> = Vec::new();
    let mut bracket = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < pos && i < b.len() {
        let c = b[i] as char;
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match c {
                '[' => bracket += 1,
                ']' => bracket -= 1,
                '(' if bracket <= 0 => {
                    let mut j = i;
                    while j > 0 {
                        let p = b[j - 1] as char;
                        if p.is_ascii_alphanumeric() || p == '-' || p == '_' {
                            j -= 1;
                        } else {
                            break;
                        }
                    }
                    let name = s[j..i].to_ascii_lowercase();
                    let start = if j > 0 && b[j - 1] == b':' { j - 1 } else { j };
                    stack.push((name, start, i));
                }
                ')' if bracket <= 0 => {
                    stack.pop();
                }
                _ => {}
            }
        }
        i += 1;
    }
    stack
}

fn split_nth_of(inner: &str) -> Option<(String, String)> {
    let b = inner.as_bytes();
    let mut depth = 0i32;
    let mut bracket = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0usize;
    while i + 1 < b.len() {
        let c = b[i] as char;
        if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                '[' => bracket += 1,
                ']' => bracket -= 1,
                'o' | 'O' if depth <= 0 && bracket <= 0 => {
                    let prev_ok = i == 0 || (b[i - 1] as char).is_whitespace();
                    let is_of = (b[i + 1] as char).eq_ignore_ascii_case(&'f');
                    let next_ok = i + 2 >= b.len() || (b[i + 2] as char).is_whitespace();
                    if prev_ok && is_of && next_ok {
                        return Some((
                            inner[..i].trim().to_string(),
                            inner[i + 2..].trim().to_string(),
                        ));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn parse_an_plus_b(text: &str) -> Option<(i32, i32)> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    match t.as_str() {
        "odd" => Some((2, 1)),
        "even" => Some((2, 0)),
        _ if !t.contains('n') => t.parse::<i32>().ok().map(|b| (0, b)),
        _ => {
            let (lhs, rhs) = t.split_once('n')?;
            let a = match lhs {
                "" | "+" => 1,
                "-" => -1,
                _ => lhs.parse::<i32>().ok()?,
            };
            let b = if rhs.is_empty() { 0 } else { rhs.parse::<i32>().ok()? };
            Some((a, b))
        }
    }
}

struct RelationalOccurrence {
    /// Removal span (the `:has(...)` itself, or its sole-arg wrapper).
    start: usize,
    end: usize,
    is_last_nth: bool,
    is_has: bool,
    inner: String,
    negated: bool,
    in_where: bool,
}

fn find_relational(s: &str) -> Option<RelationalOccurrence> {
    let mut from = 0usize;
    loop {
        // Earliest actionable candidate among the three pseudo-classes.
        let mut best: Option<(usize, bool, bool, usize)> = None; // (colon, is_has, is_last, open)
        for (name, is_has, is_last) in [
            (":has(", true, false),
            (":nth-child(", false, false),
            (":nth-last-child(", false, true),
        ] {
            if let Some(pos) = find_ascii_ci(s, name, from) {
                let open = pos + name.len() - 1;
                if best.map_or(true, |(b, _, _, _)| pos < b) {
                    best = Some((pos, is_has, is_last, open));
                }
            }
        }
        let (colon, is_has, is_last, open) = best?;
        let close = matching_paren(s, open)?;
        let inner = s[open + 1..close].to_string();
        if !is_has && split_nth_of(&inner).is_none() {
            // Plain An+B: `parcel_selectors` handles it natively.
            from = close + 1;
            if from >= s.len() {
                return None;
            }
            continue;
        }
        let stack = enclosing_functions(s, colon);
        let in_where = stack.iter().any(|(name, _, _)| name == "where");
        let mut start = colon;
        let mut end = close + 1;
        let mut negated = false;
        if let Some((wname, wstart, wopen)) = stack.last() {
            if matches!(wname.as_str(), "not" | "where" | "is") {
                if let Some(wclose) = matching_paren(s, *wopen) {
                    let sole = s[wopen + 1..colon].trim().is_empty()
                        && s[close + 1..wclose].trim().is_empty();
                    if sole {
                        start = *wstart;
                        end = wclose + 1;
                        negated = wname == "not";
                    }
                }
            }
        }
        return Some(RelationalOccurrence {
            start,
            end,
            is_last_nth: is_last,
            is_has,
            inner,
            negated,
            in_where: in_where || (negated == false && start != colon && stack.last().is_some_and(|(n, _, _)| n == "where")),
        });
    }
}

fn cleanup_selector_text(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        let mut changed = false;
        for name in [":not(", ":where(", ":is(", ":has("] {
            if let Some(start) = find_ascii_ci(&s, name, 0) {
                let open = start + name.len() - 1;
                if let Some(close) = matching_paren(&s, open) {
                    if s[open + 1..close].trim().is_empty() {
                        s.replace_range(start..=close, "");
                        changed = true;
                        break;
                    }
                }
            }
        }
        if changed {
            continue;
        }
        for pat in [",)", "(,", ", ,", ",,"] {
            if s.contains(pat) {
                let repl = match pat {
                    ",)" => ")",
                    "(," => "(",
                    _ => ",",
                };
                s = s.replace(pat, repl);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut t = s.trim().to_string();
    while t.ends_with(['>', '+', '~']) {
        t.pop();
        t = t.trim_end().to_string();
    }
    if t.is_empty() {
        "*".to_string()
    } else {
        t
    }
}

fn relational_inner_specificity(inner: &str) -> u32 {
    let mut best = 0u32;
    for item in split_selector_list_top(inner) {
        let (_, text) = parse_relative_selector(&item);
        let item_best = {
            let mut item_best = 0u32;
            if let Ok(list) = SelectorList::parse_string_with_options(&text, ParserOptions::default()) {
                for sel in &list.0 {
                    let raw = sel.to_css_string(PrinterOptions::default()).unwrap_or_default();
                    let spec = sel.specificity().saturating_add(extract_relational(&raw).3);
                    item_best = item_best.max(spec);
                }
            }
            item_best
        };
        best = best.max(item_best);
    }
    best
}

/// Extracts every `:has(...)` / `:nth-*(... of S)` clause from a selector
/// string, returning `(base_selector, has_clauses, nth_of_clauses,
/// extra_specificity)`. `parcel_selectors` parses both constructs but its
/// matcher panics/`todo!()`s on them, so cascade matching must never see
/// them in the base selector. The extra specificity is the Selectors-4
/// `:has` contribution (max inner specificity; `parcel_selectors` counts
/// `:has` itself as zero), suppressed inside `:where(...)`; `:nth-of`
/// specificity is already counted by `parcel_selectors`.
pub(crate) fn extract_relational(raw: &str) -> (String, Vec<HasClause>, Vec<NthOfClause>, u32) {
    let mut text = raw.to_string();
    let mut has_clauses = Vec::new();
    let mut nth_of_clauses = Vec::new();
    let mut extra_spec = 0u32;
    for _ in 0..64 {
        let Some(occ) = find_relational(&text) else { break };
        if occ.is_has {
            let (scope, _) = split_selector_list_top(&occ.inner)
                .first()
                .map(|first| parse_relative_selector(first))
                .unwrap_or((HasScope::Descendant, String::new()));
            if !occ.in_where {
                extra_spec = extra_spec.saturating_add(relational_inner_specificity(&occ.inner));
            }
            has_clauses.push(HasClause {
                scope,
                inner_raw: occ.inner.trim().to_string(),
                negated: occ.negated,
            });
        } else if let Some((anb, selectors)) = split_nth_of(&occ.inner) {
            let (a, b) = parse_an_plus_b(&anb).unwrap_or((0, -1));
            nth_of_clauses.push(NthOfClause {
                is_last: occ.is_last_nth,
                a,
                b,
                selectors_raw: selectors,
                negated: occ.negated,
            });
        } else {
            // Unreachable: find_relational only returns actionable nth.
            break;
        }
        text.replace_range(occ.start..occ.end, "");
    }
    (cleanup_selector_text(&text), has_clauses, nth_of_clauses, extra_spec)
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
    fn extracts_has_and_nth_of_clauses_with_specificity() {
        let (sels, warnings) = compile_selector_list_str(".card:has(> .icon)");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(sels.len(), 1);
        assert_eq!(sels[0].raw, ".card");
        assert_eq!(sels[0].has_clauses.len(), 1);
        assert_eq!(sels[0].has_clauses[0].scope, HasScope::Child);
        assert_eq!(sels[0].has_clauses[0].inner_raw, "> .icon");
        assert!(!sels[0].has_clauses[0].negated);
        // .card (0,1,0) + max inner .icon (0,1,0).
        assert_eq!(sels[0].specificity, 2 << 10);

        let (sels, _) = compile_selector_list_str("div:not(:has(.b))");
        assert_eq!(sels[0].raw, "div");
        assert!(sels[0].has_clauses[0].negated);
        assert_eq!(sels[0].specificity, 1 + (1 << 10));

        // Inside :where the :has contribution is zero.
        let (sels, _) = compile_selector_list_str(":where(.card:has(> .icon))");
        assert_eq!(sels[0].specificity, 0, "{sels:?}");
        assert_eq!(sels[0].has_clauses.len(), 1);

        let (sels, _) = compile_selector_list_str("li:nth-child(2n+1 of .item)");
        assert_eq!(sels[0].raw, "li");
        assert_eq!(sels[0].nth_of_clauses.len(), 1);
        let clause = &sels[0].nth_of_clauses[0];
        assert_eq!((clause.a, clause.b, clause.is_last), (2, 1, false));
        assert_eq!(clause.selectors_raw, ".item");
        // li (0,0,1) + nth pseudo-class (0,1,0) + max(.item) (0,1,0).
        assert_eq!(sels[0].specificity, (2 << 10) | 1);

        // Plain :nth-child stays in raw for parcel_selectors.
        let (sels, _) = compile_selector_list_str("li:nth-child(2n)");
        assert!(sels[0].nth_of_clauses.is_empty());
        assert_eq!(sels[0].raw, "li:nth-child(2n)");

        for (sel, scope) in [
            (".a:has(+ .b)", HasScope::NextSibling),
            (".a:has(~ .b)", HasScope::LaterSibling),
            (".a:has(.b)", HasScope::Descendant),
        ] {
            let (sels, _) = compile_selector_list_str(sel);
            assert_eq!(sels[0].has_clauses[0].scope, scope, "{sel}");
        }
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
