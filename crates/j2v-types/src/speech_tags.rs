//! Speech Audio Tags parser and normalization utilities.
//!
//! Speech audio tags are inline English words or short phrases in square
//! brackets inside `narrator` `attrs.text` (for example `[laugh]`, `[sigh]`,
//! `[excited]`, or `[clears throat]`). They instruct tag-capable TTS models to
//! alter vocal delivery or insert non-speech sounds.
//!
//! Escaped brackets (`\[` / `\]`) represent literal bracket text and are not
//! treated as audio tags. Numeric or symbolic brackets such as `[1]` or `[2024]`
//! are also ignored so citations/years are never misclassified.

/// Maximum character length of the trimmed content inside `[...]`.
const MAX_TAG_LEN: usize = 64;

/// One parsed `[tag]` occurrence inside a narrator script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechTagOccurrence {
    /// Canonical normalized tag name (trimmed, internal whitespace collapsed, lowercased).
    pub tag: String,
    /// Raw trimmed inner text inside `[...]`.
    pub raw: String,
    /// Byte offset of `[` in the source string.
    pub byte_start: usize,
    /// Byte offset immediately after `]` in the source string.
    pub byte_end: usize,
}

/// Normalizes a tag name or `[tag]` literal into its canonical form:
/// strips optional surrounding `[` `]`, trims whitespace, collapses internal
/// whitespace to single spaces, and lowercases ASCII characters.
pub fn normalize_speech_tag(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed)
        .trim();
    collapse_ascii_spaces_lower(inner)
}

fn collapse_ascii_spaces_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Returns `true` when `inner` is a valid speech audio tag payload:
/// non-empty, <= `MAX_TAG_LEN` chars, starts with an ASCII letter, and
/// contains only ASCII letters, digits, spaces, `-`, `_`, `'`, or `,`.
fn is_valid_tag_inner(inner: &str) -> bool {
    let trimmed = inner.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_TAG_LEN {
        return false;
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\'' | ','))
}

/// Unescapes `\[` -> `[` and `\]` -> `]` in literal text.
pub fn unescape_speech_brackets(text: &str) -> String {
    if !text.contains("\\[") && !text.contains("\\]") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() && matches!(bytes[i + 1], b'[' | b']') {
            out.push(bytes[i + 1] as char);
            i += 2;
        } else {
            let Some(ch) = text[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Extracts all valid `[tag]` occurrences from `text` in source order.
pub fn extract_speech_tags(text: &str) -> Vec<SpeechTagOccurrence> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next_ch = text[i + 1..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            i += 1 + next_ch;
            continue;
        }
        if bytes[i] == b'[' {
            let start = i;
            let mut j = i + 1;
            let mut closed = None;
            while j < bytes.len() {
                if bytes[j] == b'\\' && j + 1 < bytes.len() {
                    let next_ch = text[j + 1..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                    j += 1 + next_ch;
                    continue;
                }
                if bytes[j] == b'\n' || bytes[j] == b'\r' || bytes[j] == b'[' {
                    break;
                }
                if bytes[j] == b']' {
                    closed = Some(j);
                    break;
                }
                let Some(ch) = text[j..].chars().next() else {
                    break;
                };
                j += ch.len_utf8();
            }
            if let Some(end_bracket) = closed {
                let inner = &text[start + 1..end_bracket];
                if is_valid_tag_inner(inner) {
                    let raw = inner.trim().to_string();
                    let tag = collapse_ascii_spaces_lower(&raw);
                    out.push(SpeechTagOccurrence {
                        tag,
                        raw,
                        byte_start: start,
                        byte_end: end_bracket + 1,
                    });
                    i = end_bracket + 1;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        let Some(ch) = text[i..].chars().next() else {
            break;
        };
        i += ch.len_utf8();
    }
    out
}

/// Removes all `[tag]` occurrences from `text`, cleans up surrounding spacing
/// and punctuation gaps (e.g. `"Hello [laugh], world"` -> `"Hello, world"`),
/// and unescapes `\[` / `\]` into literal `[` / `]`.
pub fn strip_speech_tags(text: &str) -> String {
    let tags = extract_speech_tags(text);
    if tags.is_empty() {
        return unescape_speech_brackets(text).trim().to_string();
    }

    let mut stripped = String::with_capacity(text.len());
    let mut cursor = 0;
    for occ in &tags {
        if occ.byte_start > cursor {
            stripped.push_str(&text[cursor..occ.byte_start]);
        }
        cursor = occ.byte_end;
    }
    if cursor < text.len() {
        stripped.push_str(&text[cursor..]);
    }

    let unescaped = unescape_speech_brackets(&stripped);
    clean_post_strip_whitespace(&unescaped)
}

fn clean_post_strip_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                let is_closing_punct = matches!(
                    ch,
                    ',' | '.' | '!' | '?' | ';' | ':' | ')' | ']' | '…'
                );
                if !is_closing_punct {
                    out.push(' ');
                }
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_normalizes_tags() {
        let text = "[Excited] Welcome! [Clears   Throat] Wait [deadpan, dry humor] — really?";
        let tags = extract_speech_tags(text);
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0].tag, "excited");
        assert_eq!(tags[0].raw, "Excited");
        assert_eq!(tags[1].tag, "clears throat");
        assert_eq!(tags[2].tag, "deadpan, dry humor");
    }

    #[test]
    fn ignores_numeric_and_escaped_brackets() {
        let text = r"In [2024] see \[note\] and [1] before [sigh].";
        let tags = extract_speech_tags(text);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].tag, "sigh");
    }

    #[test]
    fn strip_handles_spacing_and_punctuation() {
        assert_eq!(
            strip_speech_tags("[excited] Welcome to [laugh] J2V!"),
            "Welcome to J2V!"
        );
        assert_eq!(
            strip_speech_tags("Hello [laugh], world [sigh]."),
            "Hello, world."
        );
        assert_eq!(
            strip_speech_tags(r"Say \[hello\] [whisper] quietly."),
            "Say [hello] quietly."
        );
        assert_eq!(strip_speech_tags("  [laugh]  "), "");
    }

    #[test]
    fn normalize_accepts_bare_and_bracketed_forms() {
        assert_eq!(normalize_speech_tag("[Laugh]"), "laugh");
        assert_eq!(normalize_speech_tag("  Clears   Throat "), "clears throat");
        assert_eq!(normalize_speech_tag("[clears throat]"), "clears throat");
    }
}
