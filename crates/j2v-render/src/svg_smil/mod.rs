pub mod dom;
pub mod eval;
pub mod motion;
pub mod timing;
pub mod values;

#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use eval::AnimatedSvg;

/// Compiled SVG representation (`Send + Sync`), dispatching between Tier 0
/// static `usvg::Tree` (0 µs per-frame cost) and Tier 2 DOM-animated SMIL evaluation.
#[derive(Debug)]
pub enum CompiledSvg {
    Static(Arc<usvg::Tree>),
    DomAnimated(Arc<AnimatedSvg>),
}

impl CompiledSvg {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Self::compile_with_isolation(bytes, false)
    }

    pub fn from_bytes_isolated(bytes: &[u8]) -> Result<Self, String> {
        Self::compile_with_isolation(bytes, true)
    }

    fn compile_with_isolation(bytes: &[u8], isolated: bool) -> Result<Self, String> {
        if !has_smil_markup(bytes) {
            let tree = if isolated {
                crate::svg::parse_svg_isolated(bytes)?
            } else {
                crate::svg::parse_svg(bytes)?
            };
            return Ok(Self::Static(Arc::new(tree)));
        }

        let animated = AnimatedSvg::from_bytes(bytes)?;
        if !animated.has_any_tracks() {
            let tree = if isolated {
                crate::svg::parse_svg_isolated(bytes)?
            } else {
                crate::svg::parse_svg(bytes)?
            };
            return Ok(Self::Static(Arc::new(tree)));
        }
        Ok(Self::DomAnimated(Arc::new(animated)))
    }

    pub fn is_static(&self) -> bool {
        matches!(self, Self::Static(_))
    }

    /// Evaluates the SVG document at `time_secs` into a `usvg::Tree`.
    pub fn tree_at(&self, time_secs: f64, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        match self {
            Self::Static(tree) => Ok(tree.clone()),
            Self::DomAnimated(animated) => animated.tree_at(time_secs, isolated),
        }
    }

    /// Evaluates the static base SVG document without SMIL overrides.
    pub fn base_tree(&self, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        match self {
            Self::Static(tree) => Ok(tree.clone()),
            Self::DomAnimated(animated) => animated.base_tree(isolated),
        }
    }

    /// Evaluates the SVG document at `smil_time`, or returns the static base tree
    /// without SMIL overrides when `smil_time` is `None` (`smil: false`).
    pub fn resolve_tree(
        &self,
        smil_time: Option<f64>,
        isolated: bool,
    ) -> Result<Arc<usvg::Tree>, String> {
        match smil_time {
            Some(t) => self.tree_at(t, isolated),
            None => self.base_tree(isolated),
        }
    }
}

/// Fast O(n) pre-scan detecting SMIL animation elements without allocating or
/// invoking `roxmltree`. Handles `<animate>`, `<animateColor>`,
/// `<animateTransform>`, `<animateMotion>`, `<set>`, and namespace-prefixed
/// variants such as `<svg:animate*>` / `<svg:set>`.
pub fn has_smil_markup(bytes: &[u8]) -> bool {
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i] == b'<' {
            let mut k = i + 1;
            // Skip optional namespace prefix (e.g. `svg:`).
            let mut p = k;
            while p < len && is_xml_name_char(bytes[p]) {
                p += 1;
            }
            if p > k && p < len && bytes[p] == b':' {
                k = p + 1;
            }

            let rest = &bytes[k..];
            if matches_smil_local_name(rest) {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_xml_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.'
}

fn is_tag_delim(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')
}

fn matches_smil_local_name(rest: &[u8]) -> bool {
    if let Some(after_animate) = rest.strip_prefix(b"animate") {
        if let Some(&next) = after_animate.first() {
            if is_tag_delim(next) {
                return true;
            }
        }
        for suffix in [b"Color".as_slice(), b"Transform".as_slice(), b"Motion".as_slice()] {
            if let Some(after_kind) = after_animate.strip_prefix(suffix) {
                if after_kind.first().copied().is_some_and(is_tag_delim) {
                    return true;
                }
            }
        }
        return false;
    }
    if let Some(after_set) = rest.strip_prefix(b"set") {
        return after_set.first().copied().is_some_and(is_tag_delim);
    }
    false
}
