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

/// Compiles raw stylesheet sources. Each entry may contain multiple rules.
/// Never panics; unparsable rules become diagnostics.
pub fn compile_stylesheets(styles: &[String]) -> CompiledSheet {
    let mut sheet = CompiledSheet::default();
    let mut order = 0usize;
    for (idx, src) in styles.iter().enumerate() {
        // Strip `/* … */` comments first: an unstripped comment would parse
        // as a descendant selector chain that can never match (and would take
        // the following rule down with it).
        let src = strip_css_comments(src);
        for chunk in split_rules(&src, idx, &mut sheet.diagnostics) {
            let (sel_part, decl_part) = match chunk.text.split_once('{') {
                Some(v) => v,
                None => {
                    sheet.diagnostics.push(CssDiagnostic {
                        sheet_index: idx,
                        message: format!("missing '{{' in rule: '{}'", chunk.text.trim()),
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

/// A top-level rule chunk with byte offsets into the (comment-stripped) source.
struct RuleChunk<'a> {
    text: &'a str,
}

/// Splits top-level `selector { ... }` rules using byte offsets from
/// `char_indices`, so non-ASCII text can never shift a slice boundary.
/// `@`-rules (`@media`, `@keyframes`, …) are skipped with a diagnostic —
/// v1 supports plain selector rules only.
fn split_rules<'a>(
    src: &'a str,
    sheet_idx: usize,
    diagnostics: &mut Vec<CssDiagnostic>,
) -> Vec<RuleChunk<'a>> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut in_s = false;
    let mut in_d = false;
    let mut skip_at: Option<usize> = None;
    let mut skip_depth = 0i32;
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // Fast path for ASCII; decode only when needed for quote tracking
        // (quotes are ASCII so byte comparison is exact).
        let c = bytes[i];
        if skip_at.is_some() {
            if !in_s && !in_d {
                if c == b'{' {
                    skip_depth += 1;
                } else if c == b'}' {
                    if skip_depth == 0 {
                        // `@import …;`-style rule without a block: ends here.
                        // (Block form is handled below.)
                    } else {
                        skip_depth -= 1;
                        if skip_depth == 0 {
                            start = i + 1;
                            skip_at = None;
                        }
                    }
                } else if c == b';' && skip_depth == 0 {
                    start = i + 1;
                    skip_at = None;
                }
            }
            if c == b'\'' && !in_d {
                in_s = !in_s;
            } else if c == b'"' && !in_s {
                in_d = !in_d;
            }
            i += 1;
            continue;
        }
        if c == b'\'' && !in_d {
            in_s = !in_s;
        } else if c == b'"' && !in_s {
            in_d = !in_d;
        } else if !in_s && !in_d {
            if c == b'@' && depth == 0 {
                // Preserve any non-rule text before the at-rule so it still
                // hits the missing-'{' diagnostic instead of vanishing.
                if !src[start..i].trim().is_empty() {
                    out.push(RuleChunk { text: &src[start..i] });
                }
                // Skip the whole at-rule; record what it was.
                let prelude_end = src[i..]
                    .find(|ch| ch == '{' || ch == ';')
                    .map(|o| i + o)
                    .unwrap_or(bytes.len());
                diagnostics.push(CssDiagnostic {
                    sheet_index: sheet_idx,
                    message: format!(
                        "unsupported at-rule skipped: '{}'",
                        src[i..prelude_end].trim()
                    ),
                    pointer: format!("/styles/{sheet_idx}"),
                });
                if src[prelude_end..].starts_with('{') {
                    skip_at = Some(i);
                    skip_depth = 1;
                    i = prelude_end + 1;
                    continue;
                }
                start = prelude_end + 1;
                i = start;
                continue;
            } else if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    out.push(RuleChunk { text: &src[start..=i] });
                    start = i + 1;
                } else if depth < 0 {
                    depth = 0;
                    start = i + 1;
                }
            }
        }
        i += 1;
    }
    if start < bytes.len() {
        let rest = src[start..].trim();
        if !rest.is_empty() {
            out.push(RuleChunk { text: rest });
        }
    }
    out
}

/// Removes `/* … */` comments, preserving quoted string contents.
/// Unterminated comments are dropped with the remainder of the source.
fn strip_css_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut in_s = false;
    let mut in_d = false;
    while i < bytes.len() {
        let c = bytes[i];
        if !in_s && !in_d && c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            // Skip to the closing `*/`, if any.
            let mut j = i + 2;
            let mut closed = false;
            while j < bytes.len() {
                if bytes[j] == b'*' && bytes.get(j + 1) == Some(&b'/') {
                    closed = true;
                    j += 2;
                    break;
                }
                j += 1;
            }
            if !closed {
                break;
            }
            out.push(' ');
            i = j;
            continue;
        }
        if c == b'\'' && !in_d {
            in_s = !in_s;
        } else if c == b'"' && !in_s {
            in_d = !in_d;
        }
        // Copy one full UTF-8 char (ASCII fast path).
        if c < 0x80 {
            out.push(c as char);
            i += 1;
        } else {
            let ch_len = src[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1);
            out.push_str(&src[i..i + ch_len]);
            i += ch_len;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_do_not_kill_following_rules() {
        let sheet = compile_stylesheets(&[
            "/* palette: café — brand colors */\n.card { color: #ff0000; }".to_string(),
        ]);
        assert!(sheet.diagnostics.is_empty(), "{:?}", sheet.diagnostics);
        assert_eq!(sheet.rules.len(), 1);
    }

    #[test]
    fn non_ascii_content_never_panics() {
        // Previously split_rules mixed char indices with byte slicing and
        // panicked on non-ASCII input.
        let sheet = compile_stylesheets(&[".title { content: \"→\"; padding: 21px; }".to_string()]);
        assert_eq!(sheet.rules.len(), 1);
        let sheet = compile_stylesheets(&["a{color:red}→".to_string()]);
        let _ = sheet;
    }

    #[test]
    fn at_rules_are_skipped_with_diagnostic() {
        let sheet = compile_stylesheets(&[
            "@media (min-width: 100px) { .card { color: red; } } .ok { color: #00ff00; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 1);
        assert!(sheet.diagnostics.iter().any(|d| d.message.contains("@media")));
    }

    #[test]
    fn comment_inside_string_is_preserved() {
        let sheet = compile_stylesheets(&[
            ".a { font-family: \"/* not a comment */\"; color: #fff; }".to_string(),
        ]);
        assert_eq!(sheet.rules.len(), 1);
    }
}
