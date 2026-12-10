pub mod dom;
pub mod eval;
pub mod fast_path;
pub mod motion;
pub mod timing;
pub mod values;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

pub use eval::AnimatedSvg;
pub use fast_path::{FastAnimatedSvg, FastNodeOverride, FastPaintOverride, FastTransformOverride};

/// Compiled SVG representation (`Send + Sync`), dispatching between Tier 0
/// static `usvg::Tree` (0 µs per-frame cost), Tier 1 single-parse `FastAnimatedSvg`,
/// and Tier 2 DOM-animated SMIL evaluation.
#[derive(Debug)]
pub enum CompiledSvg {
    Static(Arc<usvg::Tree>),
    FastAnimated(Arc<FastAnimatedSvg>),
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

        let animated = Arc::new(AnimatedSvg::from_bytes(bytes)?);
        if !animated.has_any_tracks() {
            let tree = if isolated {
                crate::svg::parse_svg_isolated(bytes)?
            } else {
                crate::svg::parse_svg(bytes)?
            };
            return Ok(Self::Static(Arc::new(tree)));
        }
        if let Some(fast) = FastAnimatedSvg::try_compile(&animated, isolated) {
            return Ok(Self::FastAnimated(Arc::new(fast)));
        }
        Ok(Self::DomAnimated(animated))
    }

    pub fn is_static(&self) -> bool {
        matches!(self, Self::Static(_))
    }

    pub fn is_fast_animated(&self) -> bool {
        matches!(self, Self::FastAnimated(_))
    }

    /// Evaluates the SVG document at `time_secs` into a `usvg::Tree`.
    pub fn tree_at(&self, time_secs: f64, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        match self {
            Self::Static(tree) => Ok(tree.clone()),
            Self::FastAnimated(fast) => fast.fallback_animated().tree_at(time_secs, isolated),
            Self::DomAnimated(animated) => animated.tree_at(time_secs, isolated),
        }
    }

    /// Evaluates the static base SVG document without SMIL overrides.
    pub fn base_tree(&self, isolated: bool) -> Result<Arc<usvg::Tree>, String> {
        match self {
            Self::Static(tree) => Ok(tree.clone()),
            Self::FastAnimated(fast) => {
                if fast.isolated() == isolated {
                    Ok(fast.tree().clone())
                } else {
                    fast.fallback_animated().base_tree(isolated)
                }
            }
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

    /// Resolves `(tree, optional_fast_overrides)` for rendering at `smil_time`.
    /// Tier-0 (`Static`) and Tier-1 (`FastAnimated`) avoid all per-frame XML
    /// serialization and `usvg` re-parsing.
    pub fn resolve_render(
        &self,
        smil_time: Option<f64>,
        isolated: bool,
    ) -> Result<(Arc<usvg::Tree>, Option<HashMap<String, FastNodeOverride>>), String> {
        match self {
            Self::Static(tree) => Ok((tree.clone(), None)),
            Self::FastAnimated(fast) => {
                if fast.isolated() == isolated {
                    let overrides = smil_time.map(|t| fast.evaluate_overrides(t));
                    Ok((fast.tree().clone(), overrides))
                } else {
                    let tree = self.resolve_tree(smil_time, isolated)?;
                    Ok((tree, None))
                }
            }
            Self::DomAnimated(animated) => {
                let tree = match smil_time {
                    Some(t) => animated.tree_at(t, isolated)?,
                    None => animated.base_tree(isolated)?,
                };
                Ok((tree, None))
            }
        }
    }

    /// Resolves `(svg_w, svg_h, x, y, width, height)` in SVG root coordinates for
    /// `svg_id` at `smil_time`, using zero-reparse transform composition on Tier 1.
    pub fn resolve_sub_bounds(
        &self,
        svg_id: &str,
        smil_time: Option<f64>,
        isolated: bool,
    ) -> Option<(f32, f32, f32, f32, f32, f32)> {
        if let Self::FastAnimated(fast) = self {
            if fast.isolated() == isolated {
                return fast.node_abs_bounds(smil_time, svg_id);
            }
        }
        let tree = self.resolve_tree(smil_time, isolated).ok()?;
        let target = tree.node_by_id(svg_id)?;
        let bbox = target.abs_bounding_box();
        if bbox.width() <= 0.0 || bbox.height() <= 0.0 {
            return None;
        }
        Some((
            tree.size().width(),
            tree.size().height(),
            bbox.x(),
            bbox.y(),
            bbox.width(),
            bbox.height(),
        ))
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
