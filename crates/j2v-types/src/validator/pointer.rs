/// RFC 6901 / RFC 6902 JSON Pointer builder.
///
/// Converts a stack of tokens or dot/bracket strings into standard JSON pointer paths.
/// Escapes `~` to `~0` and `/` to `~1`.
#[derive(Debug, Clone, Default)]
pub struct JsonPointer {
    segments: Vec<String>,
}

impl JsonPointer {
    pub fn root() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    pub fn push(&mut self, token: impl Into<String>) {
        self.segments.push(token.into());
    }

    pub fn push_index(&mut self, index: usize) {
        self.segments.push(index.to_string());
    }

    pub fn pop(&mut self) -> Option<String> {
        self.segments.pop()
    }

    pub fn join(&self, token: &str) -> String {
        let mut cloned = self.clone();
        cloned.push(token);
        cloned.to_rfc6902()
    }

    pub fn join_index(&self, index: usize) -> String {
        let mut cloned = self.clone();
        cloned.push_index(index);
        cloned.to_rfc6902()
    }

    /// Formats the current path as an RFC 6901/6902 JSON Pointer (e.g. `/scenes/0/nodes/1/attrs/src`).
    pub fn to_rfc6902(&self) -> String {
        if self.segments.is_empty() {
            return "/".to_string();
        }

        let mut out = String::new();
        for seg in &self.segments {
            out.push('/');
            // RFC 6901 escaping: ~ -> ~0, / -> ~1
            for c in seg.chars() {
                match c {
                    '~' => out.push_str("~0"),
                    '/' => out.push_str("~1"),
                    _ => out.push(c),
                }
            }
        }
        out
    }

    /// Converts legacy dot/bracket notation ("scenes[0].nodes[1].attrs.src") into RFC 6902.
    pub fn from_legacy_path(path: &str) -> String {
        if path.is_empty() || path == "root" {
            return "/".to_string();
        }

        if path.starts_with('/') {
            return path.to_string();
        }

        let mut segments = Vec::new();
        let mut cur = String::new();
        let mut in_bracket = false;

        for c in path.chars() {
            match c {
                '[' => {
                    if !cur.is_empty() {
                        segments.push(cur.clone());
                        cur.clear();
                    }
                    in_bracket = true;
                }
                ']' => {
                    if in_bracket && !cur.is_empty() {
                        segments.push(cur.clone());
                        cur.clear();
                    }
                    in_bracket = false;
                }
                '.' => {
                    if !in_bracket && !cur.is_empty() {
                        segments.push(cur.clone());
                        cur.clear();
                    }
                }
                _ => cur.push(c),
            }
        }

        if !cur.is_empty() {
            segments.push(cur);
        }

        let ptr = Self { segments };
        ptr.to_rfc6902()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pointer_formatting() {
        let mut ptr = JsonPointer::root();
        assert_eq!(ptr.to_rfc6902(), "/");

        ptr.push("scenes");
        ptr.push_index(0);
        ptr.push("nodes");
        ptr.push_index(2);
        ptr.push("attrs");
        ptr.push("src");
        assert_eq!(ptr.to_rfc6902(), "/scenes/0/nodes/2/attrs/src");
    }

    #[test]
    fn test_legacy_conversion() {
        assert_eq!(
            JsonPointer::from_legacy_path("scenes[0].nodes[1].attrs.src"),
            "/scenes/0/nodes/1/attrs/src"
        );
        assert_eq!(JsonPointer::from_legacy_path("meta.title"), "/meta/title");
    }
}
