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
    pub keyframes: std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>,
    pub diagnostics: Vec<CssDiagnostic>,
}

impl CompiledSheet {
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.keyframes.is_empty()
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
        for chunk in split_rules(&src, idx, &mut sheet.keyframes, &mut sheet.diagnostics) {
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
/// `@keyframes` rules are parsed and extracted into `keyframes`.
/// Other `@`-rules (`@media`, `@import`, …) are skipped with a diagnostic.
fn split_rules<'a>(
    src: &'a str,
    sheet_idx: usize,
    keyframes: &mut std::collections::BTreeMap<String, j2v_types::animation::KeyframesRule>,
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
                let prelude_end = src[i..]
                    .find(|ch| ch == '{' || ch == ';')
                    .map(|o| i + o)
                    .unwrap_or(bytes.len());
                let prelude = src[i..prelude_end].trim();
                let lower_prelude = prelude.to_ascii_lowercase();

                // Check for @keyframes or @-webkit-keyframes. Match the
                // at-keyword boundary explicitly so `@keyframesfoo` is not
                // mistaken for a keyframes rule.
                let kf_prefix_len = if lower_prelude.starts_with("@-webkit-keyframes") {
                    Some(18usize)
                } else if lower_prelude.starts_with("@keyframes") {
                    Some(10usize)
                } else {
                    None
                };
                let kf_name = kf_prefix_len.and_then(|prefix_len| {
                    let after = &prelude[prefix_len..];
                    let trimmed = after.trim_start();
                    let has_separator = after.is_empty()
                        || trimmed.len() != after.len()
                        || after.starts_with('"')
                        || after.starts_with('\'');
                    if !has_separator {
                        return None;
                    }
                    Some(
                        trimmed
                            .trim_matches(|c| c == '\'' || c == '"')
                            .trim()
                            .to_string(),
                    )
                });
                if let Some(kf_name) = kf_name {
                    if !src[prelude_end..].starts_with('{') {
                        diagnostics.push(CssDiagnostic {
                            sheet_index: sheet_idx,
                            message: format!(
                                "invalid @keyframes rule '{}': missing '{{'",
                                kf_name
                            ),
                            pointer: format!("/styles/{sheet_idx}"),
                        });
                        start = prelude_end.saturating_add(1);
                        i = start;
                        continue;
                    }
                    if kf_name.is_empty() {
                        diagnostics.push(CssDiagnostic {
                            sheet_index: sheet_idx,
                            message: "invalid @keyframes rule: missing animation name".to_string(),
                            pointer: format!("/styles/{sheet_idx}"),
                        });
                        start = prelude_end + 1;
                        i = start;
                        continue;
                    }
                    // Scan to the matching closing brace of the keyframes block
                    let mut kf_depth = 1;
                    let mut j = prelude_end + 1;
                    let mut in_kf_s = false;
                    let mut in_kf_d = false;
                    let mut escaped = false;
                    while j < bytes.len() {
                        let kc = bytes[j];
                        if escaped {
                            escaped = false;
                        } else if in_kf_s {
                            if kc == b'\\' {
                                escaped = true;
                            } else if kc == b'\'' {
                                in_kf_s = false;
                            }
                        } else if in_kf_d {
                            if kc == b'\\' {
                                escaped = true;
                            } else if kc == b'"' {
                                in_kf_d = false;
                            }
                        } else if kc == b'\'' {
                            in_kf_s = true;
                        } else if kc == b'"' {
                            in_kf_d = true;
                        } else {
                            if kc == b'{' {
                                kf_depth += 1;
                            } else if kc == b'}' {
                                kf_depth -= 1;
                                if kf_depth == 0 {
                                    break;
                                }
                            }
                        }
                        j += 1;
                    }

                    let closed = j < bytes.len();
                    let body = if closed {
                        &src[prelude_end + 1..j]
                    } else {
                        diagnostics.push(CssDiagnostic {
                            sheet_index: sheet_idx,
                            message: format!("unterminated @keyframes rule: '{kf_name}'"),
                            pointer: format!("/styles/{sheet_idx}"),
                        });
                        &src[prelude_end + 1..]
                    };

                    match parse_keyframes_body(&kf_name, body) {
                        Some(rule) => {
                            keyframes.insert(rule.name.clone(), rule);
                        }
                        None => diagnostics.push(CssDiagnostic {
                            sheet_index: sheet_idx,
                            message: format!("@keyframes rule '{kf_name}' has no valid stops"),
                            pointer: format!("/styles/{sheet_idx}"),
                        }),
                    }

                    start = if closed { j + 1 } else { bytes.len() };
                    // Tolerate an optional semicolon after the block; without
                    // this it becomes part of the following selector chunk.
                    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
                        start += 1;
                    }
                    if start < bytes.len() && bytes[start] == b';' {
                        start += 1;
                    }
                    i = start;
                    continue;
                }

                // Skip other at-rules; record what it was.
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

/// Parses the interior of an `@keyframes <name> { ... }` block into a `KeyframesRule`.
pub fn parse_keyframes_body(name: &str, body: &str) -> Option<j2v_types::animation::KeyframesRule> {
    use j2v_types::animation::{KeyframeStop, KeyframesRule};
    let mut stops = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut in_s = false;
    let mut in_d = false;
    let mut escaped = false;
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if escaped {
            escaped = false;
        } else if in_s {
            if c == b'\\' {
                escaped = true;
            } else if c == b'\'' {
                in_s = false;
            }
        } else if in_d {
            if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                in_d = false;
            }
        } else if c == b'\'' {
            in_s = true;
        } else if c == b'"' {
            in_d = true;
        } else {
            if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    let chunk = &body[start..=i];
                    start = i + 1;
                    if let Some((sel_part, decl_part)) = chunk.split_once('{') {
                        let decl_part = decl_part.trim().trim_end_matches('}').trim();
                        let (style, _) = style_from_declaration_str(decl_part);
                        let easing = style.animation_timing_function.clone();
                        for sel in sel_part.split(',') {
                            let sel = sel.trim();
                            let offset = if sel.eq_ignore_ascii_case("from") {
                                Some(0.0)
                            } else if sel.eq_ignore_ascii_case("to") {
                                Some(1.0)
                            } else if let Some(pct) = sel.strip_suffix('%') {
                                pct.trim().parse::<f32>().ok().map(|p| (p / 100.0).clamp(0.0, 1.0))
                            } else if let Ok(val) = sel.parse::<f32>() {
                                Some(val.clamp(0.0, 1.0))
                            } else {
                                None
                            };
                            if let Some(off) = offset {
                                stops.push(KeyframeStop {
                                    offset: off,
                                    style: style.clone(),
                                    easing: easing.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    if stops.is_empty() {
        None
    } else {
        Some(KeyframesRule::new(name, stops))
    }
}

pub const BUILTIN_ANIMATION_CSS: &str = r#"
@keyframes spin {
  0% { transform: rotate(0deg); }
  100% { transform: rotate(360deg); }
}

@keyframes ping {
  0% { transform: scale(1); opacity: 1; }
  75%, 100% { transform: scale(2); opacity: 0; }
}

@keyframes pulse {
  0%, 100% { transform: scale(1); opacity: 1; }
  50% { transform: scale(1.05); opacity: 0.7; }
}

@keyframes bounce {
  0%, 100% {
    transform: translateY(0%);
    animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
  }
  50% {
    transform: translateY(-25%);
    animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
  }
}

@keyframes float {
  0%, 100% { transform: translateY(0px); }
  50% { transform: translateY(-16px); }
}

@keyframes wiggle {
  0%, 100% { transform: rotate(-3deg); }
  50% { transform: rotate(3deg); }
}

@keyframes shake {
  0%, 100% { transform: translateX(0); }
  20%, 60% { transform: translateX(-10px); }
  40%, 80% { transform: translateX(10px); }
}

@keyframes glow-pulse {
  0%, 100% { box-shadow: 0 0 10px rgba(56, 189, 248, 0.3); }
  50% { box-shadow: 0 0 30px rgba(56, 189, 248, 0.9); }
}

@keyframes shimmer {
  0% { opacity: 0.4; }
  50% { opacity: 1; }
  100% { opacity: 0.4; }
}

@keyframes fadeIn {
  0% { opacity: 0; }
  100% { opacity: 1; }
}

@keyframes fadeOut {
  0% { opacity: 1; }
  100% { opacity: 0; }
}

@keyframes popIn {
  0% { opacity: 0; transform: scale(0.6); }
  100% { opacity: 1; transform: scale(1); }
}

.animate-spin {
  animation: spin 1s linear infinite;
}
.animate-ping {
  animation: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
}
.animate-pulse {
  animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
}
.animate-bounce {
  animation: bounce 1s ease-in-out infinite;
}
.animate-float {
  animation: float 3s ease-in-out infinite;
}
.animate-wiggle {
  animation: wiggle 1s ease-in-out infinite;
}
.animate-shake {
  animation: shake 0.8s ease-in-out infinite;
}
.animate-glow {
  animation: glow-pulse 2s ease-in-out infinite;
}
.animate-shimmer {
  animation: shimmer 2s linear infinite;
}
.animate-fade-in {
  animation: fadeIn 0.6s ease-out forwards;
}
.animate-fade-out {
  animation: fadeOut 0.6s ease-in forwards;
}
.animate-pop-in {
  animation: popIn 0.5s ease-out forwards;
}
"#;

static BUILTIN_ANIMATION_SHEET: std::sync::OnceLock<CompiledSheet> = std::sync::OnceLock::new();

/// Returns the compiled standard CSS animation library and utility classes.
pub fn get_builtin_animation_sheet() -> &'static CompiledSheet {
    BUILTIN_ANIMATION_SHEET.get_or_init(|| {
        compile_stylesheets(&[BUILTIN_ANIMATION_CSS.to_string()])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keyframes_rule() {
        let css = r#"
            @keyframes pulse {
                0% { transform: scale(1); opacity: 1; }
                50% { transform: scale(1.1); opacity: 0.8; }
                100% { transform: scale(1); opacity: 1; }
            }
            .card { color: red; }
        "#;
        let sheet = compile_stylesheets(&[css.to_string()]);
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.keyframes.len(), 1);
        let pulse = sheet.keyframes.get("pulse").expect("pulse keyframes should exist");
        assert_eq!(pulse.stops.len(), 3);
        assert_eq!(pulse.stops[0].offset, 0.0);
        assert_eq!(pulse.stops[1].offset, 0.5);
        assert_eq!(pulse.stops[2].offset, 1.0);
        assert_eq!(pulse.stops[1].style.opacity, Some(0.8));
    }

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

    #[test]
    fn builtin_utility_classes_are_documented() {
        let agent_docs = include_str!("../../../docs/agent/css-styles.md");
        let reference_docs = include_str!("../../../docs/reference/css-styles.md");
        for class in [
            "animate-spin",
            "animate-ping",
            "animate-pulse",
            "animate-bounce",
            "animate-float",
            "animate-wiggle",
            "animate-shake",
            "animate-glow",
            "animate-shimmer",
            "animate-fade-in",
            "animate-fade-out",
            "animate-pop-in",
        ] {
            let needle = format!(".{class}");
            assert!(
                agent_docs.contains(&needle),
                "agent css-styles docs are missing {needle}"
            );
            assert!(
                reference_docs.contains(&needle),
                "reference css-styles docs are missing {needle}"
            );
        }
    }

    #[test]
    fn keyframes_followed_by_semicolon_keeps_next_rule() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes spin {
                0% { transform: rotate(0deg); }
                100% { transform: rotate(360deg); }
            };
            .card { color: red; }
        "#
        .to_string()]);
        assert!(sheet.keyframes.contains_key("spin"));
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.rules[0].selectors[0].raw, ".card");
    }

    #[test]
    fn keyframes_prefix_requires_token_boundary() {
        let sheet = compile_stylesheets(&[r#"
            @keyframesfoo {
                0% { transform: rotate(0deg); }
                100% { transform: rotate(360deg); }
            }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("unsupported at-rule")));
    }

    #[test]
    fn keyframes_without_name_reports_diagnostic() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes {
                0% { opacity: 0; }
                100% { opacity: 1; }
            }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("missing animation name")));
    }

    #[test]
    fn keyframes_with_escaped_quotes_are_scanned_correctly() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes quoted {
                0% { content: "\"}\""; }
                100% { opacity: 1; }
            }
        "#
        .to_string()]);
        let rule = sheet
            .keyframes
            .get("quoted")
            .expect("escaped quote should not terminate the block");
        assert_eq!(rule.stops.len(), 2);
        assert_eq!(rule.stops[1].offset, 1.0);
    }

    #[test]
    fn keyframes_without_stops_reports_diagnostic() {
        let sheet = compile_stylesheets(&[r#"
            @keyframes empty { }
        "#
        .to_string()]);
        assert!(sheet.keyframes.is_empty());
        assert!(sheet
            .diagnostics
            .iter()
            .any(|d| d.message.contains("has no valid stops")));
    }

    #[test]
    fn test_builtin_animation_sheet_contains_keyframes_and_utilities() {
        let sheet = get_builtin_animation_sheet();
        assert!(sheet.keyframes.contains_key("spin"));
        assert!(sheet.keyframes.contains_key("ping"));
        assert!(sheet.keyframes.contains_key("pulse"));
        assert!(sheet.keyframes.contains_key("bounce"));
        assert!(sheet.keyframes.contains_key("float"));
        assert!(sheet.keyframes.contains_key("wiggle"));
        assert!(sheet.keyframes.contains_key("shake"));
        assert!(sheet.keyframes.contains_key("glow-pulse"));
        assert!(sheet.keyframes.contains_key("shimmer"));
        assert!(sheet.keyframes.contains_key("fadeIn"));
        assert!(sheet.keyframes.contains_key("fadeOut"));
        assert!(sheet.keyframes.contains_key("popIn"));

        assert!(sheet.rules.iter().any(|r| r.selectors.iter().any(|s| s.raw == ".animate-spin")));
        assert!(sheet.rules.iter().any(|r| r.selectors.iter().any(|s| s.raw == ".animate-bounce")));
    }
}
