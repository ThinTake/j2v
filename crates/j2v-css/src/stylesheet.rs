//! Stylesheet compilation: `project.styles` → ordered rules.

use crate::declarations::style_from_declaration_str;
use crate::selector::{parse_selector_list, ParsedSelector};
use j2v_types::style::Style;

#[derive(Debug, Clone)]
pub struct CssDiagnostic {
    pub sheet_index: usize,
    pub message: String,
    pub pointer: String,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub selectors: Vec<ParsedSelector>,
    pub style: Style,
    pub order: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CompiledSheet {
    pub rules: Vec<CompiledRule>,
    pub diagnostics: Vec<CssDiagnostic>,
}

impl CompiledSheet {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

/// Compile raw stylesheet sources. Each entry may contain multiple rules.
/// Never panics; unparsable rules become diagnostics.
pub fn compile_stylesheets(styles: &[String]) -> CompiledSheet {
    let mut sheet = CompiledSheet::default();
    let mut order = 0usize;
    for (idx, src) in styles.iter().enumerate() {
        for rule_text in split_rules(src) {
            let rule_text = rule_text.trim();
            if rule_text.is_empty() {
                continue;
            }
            let (sel_part, decl_part) = match rule_text.split_once('{') {
                Some(v) => v,
                None => {
                    sheet.diagnostics.push(CssDiagnostic {
                        sheet_index: idx,
                        message: format!("missing '{{' in rule: '{rule_text}'"),
                        pointer: format!("/styles/{idx}"),
                    });
                    continue;
                }
            };
            let decl_part = decl_part.trim().trim_end_matches('}').trim();
            let (selectors, warnings) = parse_selector_list(sel_part);
            for w in warnings {
                sheet.diagnostics.push(CssDiagnostic {
                    sheet_index: idx,
                    message: w,
                    pointer: format!("/styles/{idx}"),
                });
            }
            if selectors.is_empty() {
                continue;
            }
            let (style, decl_warnings) = style_from_declaration_str(decl_part);
            for w in decl_warnings {
                sheet.diagnostics.push(CssDiagnostic {
                    sheet_index: idx,
                    message: w,
                    pointer: format!("/styles/{idx}"),
                });
            }
            if style.is_empty() {
                continue;
            }
            sheet.rules.push(CompiledRule { selectors, style, order });
            order += 1;
        }
    }
    sheet
}

fn split_rules(src: &str) -> Vec<&str> {
    // Split top-level `selector { ... }` rules. Skips `@media`/`@keyframes`
    // (warned as unsupported by caller via selector parse).
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut in_s = false;
    let mut in_d = false;
    let bytes: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == '\'' && !in_d {
            in_s = !in_s;
        } else if c == '"' && !in_s {
            in_d = !in_d;
        } else if !in_s && !in_d {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    out.push(&src[start..=i]);
                    start = i + 1;
                } else if depth < 0 {
                    depth = 0;
                    start = i + 1;
                }
            }
        }
        i += 1;
    }
    if start < src.len() {
        let rest = src[start..].trim();
        if !rest.is_empty() {
            out.push(rest);
        }
    }
    out
}
