//! Shared runtime clock / element bounds data types and helpers.
//!
//! These pure-data types are used by `j2v-types` (CSS runtime expression
//! evaluation), `j2v-animation` (animation keyframe resolution),
//! `j2v-template` (Rhai clock/bounds functions + frame pre-baking) and
//! `j2v-render` (layout-backed bounds provider).

/// Pure-data canvas rectangle (scene/canvas absolute px + parent-relative origin).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ElementBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub local_x: f64,
    pub local_y: f64,
}

impl ElementBounds {
    pub fn right(self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }
    pub fn cx(self) -> f64 {
        self.x + self.width * 0.5
    }
    pub fn cy(self) -> f64 {
        self.y + self.height * 0.5
    }

    pub fn field(self, name: &str) -> Option<f64> {
        match name.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "x" | "left" => Some(self.x),
            "y" | "top" => Some(self.y),
            "right" => Some(self.right()),
            "bottom" => Some(self.bottom()),
            "width" | "w" => Some(self.width),
            "height" | "h" => Some(self.height),
            "cx" | "center-x" | "centerx" => Some(self.cx()),
            "cy" | "center-y" | "centery" => Some(self.cy()),
            "local-x" | "localx" => Some(self.local_x),
            "local-y" | "localy" => Some(self.local_y),
            _ => None,
        }
    }
}

/// Deterministic clock snapshot shared across Rhai baking, CSS vars, and animations.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameClock {
    /// Node-local elapsed seconds.
    pub time: f64,
    /// Node-local 0-based frame index.
    pub frame: i64,
    /// `1.0 / fps`.
    pub dt: f64,
    /// Node lifespan progress (`0.0..=1.0`).
    pub progress: f64,
    /// Node lifespan in seconds.
    pub duration: f64,
    /// Scene-local elapsed seconds.
    pub scene_time: f64,
    /// Scene-local 0-based frame index.
    pub scene_frame: i64,
    /// Scene duration in seconds.
    pub scene_duration: f64,
    /// Video-wide timestamp in seconds.
    pub global_time: f64,
    /// Video-wide 0-based frame index.
    pub global_frame: i64,
    /// Total project duration in seconds.
    pub total_duration: f64,
    /// Total project frames.
    pub total_frames: i64,
    pub fps: f64,
}

/// Built-in CSS custom properties populated from the frame clock.
pub const BUILTIN_TIME_VARS: &[&str] = &[
    "--j2v-time",
    "--j2v-frame",
    "--j2v-node-time",
    "--j2v-node-frame",
    "--j2v-dt",
    "--j2v-progress",
    "--j2v-duration",
    "--j2v-scene-time",
    "--j2v-scene-frame",
    "--j2v-scene-duration",
    "--j2v-global-time",
    "--j2v-global-frame",
    "--j2v-total-duration",
    "--j2v-total-frames",
    "--j2v-fps",
];

pub fn is_builtin_time_var_name(name: &str) -> bool {
    BUILTIN_TIME_VARS
        .iter()
        .any(|v| v.eq_ignore_ascii_case(name.trim()))
}

pub(crate) fn format_clock_number(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let rounded = (v * 10_000.0).round() / 10_000.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{}", rounded.round() as i64)
    } else {
        let text = format!("{rounded:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Returns the CSS value string for a built-in `--j2v-*` custom property.
pub fn clock_var_value(name: &str, clock: &FrameClock) -> Option<String> {
    let lower = name.trim().to_ascii_lowercase();
    let v = match lower.as_str() {
        // Global defaults.
        "--j2v-time" | "--j2v-global-time" => clock.global_time,
        "--j2v-frame" | "--j2v-global-frame" => clock.global_frame as f64,
        "--j2v-node-time" => clock.time,
        "--j2v-node-frame" => clock.frame as f64,
        "--j2v-dt" => clock.dt,
        "--j2v-progress" => clock.progress,
        "--j2v-duration" => clock.duration,
        "--j2v-scene-time" => clock.scene_time,
        "--j2v-scene-frame" => clock.scene_frame as f64,
        "--j2v-scene-duration" => clock.scene_duration,
        "--j2v-total-duration" => clock.total_duration,
        "--j2v-total-frames" => clock.total_frames as f64,
        "--j2v-fps" => clock.fps,
        _ => return None,
    };
    Some(format_clock_number(v))
}

/// Scans a CSS value for `var(...)` calls (including nested fallbacks),
/// invoking `f(name)` for each variable name (trimmed). Quotes are respected.
pub(crate) fn for_each_var_name(s: &str, mut f: impl FnMut(&str)) {
    fn inner(s: &str, f: &mut impl FnMut(&str)) {
        let bytes = s.as_bytes();
        let mut i = 0usize;
        let mut quote: Option<u8> = None;
        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            if b == b'\'' || b == b'"' {
                quote = Some(b);
                i += 1;
                continue;
            }
            if i + 4 <= bytes.len() && bytes[i..i + 4].eq_ignore_ascii_case(b"var(") {
                let prev_ident = i > 0
                    && (bytes[i - 1].is_ascii_alphanumeric()
                        || bytes[i - 1] == b'-'
                        || bytes[i - 1] == b'_');
                if !prev_ident {
                    let open = i + 3; // '('
                    if let Some(close) = find_matching_paren(s, open) {
                        let interior = &s[open + 1..close];
                        let parts = split_top_level_args(interior);
                        let name = parts.first().copied().unwrap_or("").trim();
                        f(name);
                        if parts.len() > 1 {
                            let fb_start = parts[0].len() + 1;
                            if fb_start < interior.len() {
                                inner(&interior[fb_start..], f);
                            }
                        }
                        i = close + 1;
                        continue;
                    }
                }
            }
            i += 1;
        }
    }
    inner(s, &mut f);
}

/// Returns true when a CSS value references any built-in `var(--j2v-*)` clock var.
pub fn contains_time_var(s: &str) -> bool {
    if s.len() < 12 || !s.as_bytes().windows(4).any(|w| w.eq_ignore_ascii_case(b"var(")) {
        return false;
    }
    let mut found = false;
    for_each_var_name(s, |name| {
        if is_builtin_time_var_name(name) {
            found = true;
        }
    });
    found
}

pub(crate) fn find_matching_paren(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.get(open_idx) != Some(&b'(') {
        return None;
    }
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate().skip(open_idx) {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits `s` on top-level commas (respecting quotes and nested parens).
pub fn split_top_level_args(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

pub(crate) fn strip_css_quotes(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 {
        let b = t.as_bytes();
        if (b[0] == b'\'' && b[t.len() - 1] == b'\'')
            || (b[0] == b'"' && b[t.len() - 1] == b'"')
        {
            return &t[1..t.len() - 1];
        }
    }
    t
}

/// Enumerates `el(...)` / `el-visual(...)` function calls in `s` outside quotes
/// (including nested calls inside fallback arguments).
/// Calls `f(visual, args)` where `args` is the raw argument text inside the parens.
pub(crate) fn for_each_el_call(s: &str, mut f: impl FnMut(bool, &str)) {
    fn inner(s: &str, f: &mut impl FnMut(bool, &str)) {
        let bytes = s.as_bytes();
        let mut i = 0usize;
        let mut quote: Option<u8> = None;
        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            if b == b'\'' || b == b'"' {
                quote = Some(b);
                i += 1;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                let prev_ident = start > 0
                    && (bytes[start - 1].is_ascii_alphanumeric()
                        || bytes[start - 1] == b'-'
                        || bytes[start - 1] == b'_');
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
                {
                    i += 1;
                }
                if !prev_ident {
                    let ident = &s[start..i];
                    let lower = ident.to_ascii_lowercase();
                    let visual = match lower.as_str() {
                        "el" => Some(false),
                        "el-visual" => Some(true),
                        _ => None,
                    };
                    if let Some(visual) = visual {
                        let mut j = i;
                        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if bytes.get(j) == Some(&b'(') {
                            if let Some(close) = find_matching_paren(s, j) {
                                let args = &s[j + 1..close];
                                f(visual, args);
                                for fb in split_top_level_args(args).into_iter().skip(2) {
                                    inner(fb, f);
                                }
                                i = close + 1;
                                continue;
                            }
                        }
                    }
                }
                continue;
            }
            i += 1;
        }
    }
    inner(s, &mut f);
}

/// Returns true when a CSS value calls `el(...)` or `el-visual(...)`.
pub fn contains_el_fn(s: &str) -> bool {
    if s.len() < 4 || !s.as_bytes().windows(2).any(|w| w.eq_ignore_ascii_case(b"el")) {
        return false;
    }
    let mut found = false;
    for_each_el_call(s, |_, _| found = true);
    found
}

/// Extracts referenced target IDs from `el(...)` / `el-visual(...)` calls.
pub fn extract_el_refs(s: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for_each_el_call(s, |_, args| {
        let parts = split_top_level_args(args);
        if let Some(id_raw) = parts.first() {
            let id = strip_css_quotes(id_raw).trim().trim_start_matches('#');
            if !id.is_empty() && !id.to_ascii_lowercase().starts_with("var(") {
                refs.push(id.to_string());
            }
        }
    });
    refs
}

/// Provider of resolved element bounds for Rhai / CSS runtime expressions.
pub trait BoundsLookup {
    /// Layout (`visual == false`) or post-transform AABB (`visual == true`)
    /// bounds for a `#id` / `#id:subtarget` selector.
    fn get_bounds(&self, selector: &str, visual: bool) -> Option<ElementBounds>;
    fn self_bounds(&self) -> Option<ElementBounds>;
    fn parent_bounds(&self) -> Option<ElementBounds>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBounds;
    impl BoundsLookup for MockBounds {
        fn get_bounds(&self, selector: &str, visual: bool) -> Option<ElementBounds> {
            match selector.trim_start_matches('#') {
                "card" => Some(if visual {
                    ElementBounds { x: 80.0, y: 20.0, width: 120.0, height: 60.0, local_x: 10.0, local_y: 20.0 }
                } else {
                    ElementBounds { x: 100.0, y: 50.0, width: 200.0, height: 100.0, local_x: 10.0, local_y: 20.0 }
                }),
                _ => None,
            }
        }
        fn self_bounds(&self) -> Option<ElementBounds> { None }
        fn parent_bounds(&self) -> Option<ElementBounds> { None }
    }

    #[test]
    fn element_bounds_fields() {
        let b = ElementBounds { x: 10.0, y: 20.0, width: 100.0, height: 50.0, local_x: 5.0, local_y: 6.0 };
        assert_eq!(b.right(), 110.0);
        assert_eq!(b.bottom(), 70.0);
        assert_eq!(b.cx(), 60.0);
        assert_eq!(b.cy(), 45.0);
        assert_eq!(b.field("right"), Some(110.0));
        assert_eq!(b.field("w"), Some(100.0));
        assert_eq!(b.field("center-x"), Some(60.0));
        assert_eq!(b.field("local_x"), Some(5.0));
        assert_eq!(b.field("nope"), None);
    }

    #[test]
    fn clock_vars_global_default_and_node_values() {
        let c = FrameClock {
            time: 1.25, frame: 37, dt: 1.0 / 30.0, progress: 0.4, duration: 3.0,
            scene_time: 2.0, scene_frame: 60, scene_duration: 5.0,
            global_time: 4.0, global_frame: 120, total_duration: 10.0,
            total_frames: 300, fps: 30.0,
        };
        assert_eq!(clock_var_value("--j2v-time", &c).as_deref(), Some("4"));
        assert_eq!(clock_var_value("--j2v-frame", &c).as_deref(), Some("120"));
        assert_eq!(clock_var_value("--j2v-node-time", &c).as_deref(), Some("1.25"));
        assert_eq!(clock_var_value("--j2v-node-frame", &c).as_deref(), Some("37"));
        assert_eq!(clock_var_value("--j2v-progress", &c).as_deref(), Some("0.4"));
        assert_eq!(clock_var_value("--j2v-scene-frame", &c).as_deref(), Some("60"));
        assert_eq!(clock_var_value("--j2v-total-frames", &c).as_deref(), Some("300"));
        assert_eq!(clock_var_value("--j2v-fps", &c).as_deref(), Some("30"));
        assert_eq!(clock_var_value("--other", &c), None);
    }

    #[test]
    fn detects_time_vars_and_el_calls() {
        assert!(contains_time_var("calc(var(--j2v-time) * 100px)"));
        assert!(contains_time_var("var( --j2v-progress )"));
        assert!(!contains_time_var("var(--brand)"));
        assert!(!contains_time_var("var(--j2v-custom)"));
        assert!(contains_el_fn("calc(el('card', 'right') + 20px)"));
        assert!(contains_el_fn("translateX(el-visual(\"card\", \"cx\"))"));
        assert!(!contains_el_fn("label(\"x\")"));
        assert_eq!(extract_el_refs("calc(el('card', 'right') + el(\"target:line(2)\", \"x\"))"),
            vec!["card".to_string(), "target:line(2)".to_string()]);
        // Nested fallbacks inside var(...) and el(...).
        assert!(contains_time_var("var(--custom, var(--j2v-time))"));
        assert!(contains_el_fn("el('a', 'width', el('b', 'width'))"));
        assert_eq!(
            extract_el_refs("el('a', 'width', el('b', 'width'))"),
            vec!["a".to_string(), "b".to_string()]
        );
        let _ = MockBounds;
    }
}
