//! Native RaTeX equation rendering and equation-state animation.
//!
//! The optional `j2v_math` plugin returns a flat, em-based DisplayList. Settled
//! equations are recorded once as immutable Skia pictures. Transitions match
//! glyphs and primitives between two cached lists and interpolate them directly
//! on the canvas, keeping RaTeX and all scripting out of render workers.

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;
use skia_safe::{
    Canvas, Color4f, Data, Font, FontMgr, GlyphId, Paint, PaintStyle, Path, PathBuilder,
    PathEffect, Picture, PictureRecorder, Point, Rect, Typeface,
};

use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::math::{
    parse_math_transition, sample_math_state, state_formulas, static_formula, MathDirection,
    MathTransitionKind,
};
use j2v_types::style::{ObjectFit, Style};

use crate::fonts::font_lock;
use crate::math_plugin::get_math_plugin;

const MAX_ITEMS: usize = 65_536;
const LCS_CELL_LIMIT: usize = 4_000_000;

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct MathColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl MathColor {
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    fn to_color4f(self, alpha: f32) -> Color4f {
        Color4f::new(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            (self.a * alpha).clamp(0.0, 1.0),
        )
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum MathPathCommand {
    #[serde(rename = "MoveTo")]
    MoveTo { x: f64, y: f64 },
    #[serde(rename = "LineTo")]
    LineTo { x: f64, y: f64 },
    #[serde(rename = "QuadTo")]
    QuadTo { x1: f64, y1: f64, x: f64, y: f64 },
    #[serde(rename = "CubicTo")]
    CubicTo {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x: f64,
        y: f64,
    },
    #[serde(rename = "Close")]
    Close,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum MathDisplayItem {
    #[serde(rename = "GlyphPath")]
    GlyphPath {
        x: f64,
        y: f64,
        scale: f64,
        font: String,
        #[serde(rename = "char_code")]
        char_code: u32,
        #[serde(rename = "glyph_code", default)]
        glyph_code: Option<u32>,
        color: MathColor,
    },
    #[serde(rename = "Line")]
    Line {
        x: f64,
        y: f64,
        width: f64,
        thickness: f64,
        color: MathColor,
        #[serde(default)]
        dashed: bool,
    },
    #[serde(rename = "Rect")]
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        color: MathColor,
    },
    #[serde(rename = "Path")]
    Path {
        x: f64,
        y: f64,
        commands: Vec<MathPathCommand>,
        fill: bool,
        color: MathColor,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MathDisplayList {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub items: Vec<MathDisplayItem>,
}

impl MathDisplayList {
    fn total_height(&self) -> f64 {
        self.height + self.depth
    }

    fn validate(&self) -> Result<(), String> {
        if !self.width.is_finite()
            || !self.height.is_finite()
            || !self.depth.is_finite()
            || self.width <= 0.0
            || self.total_height() <= 0.0
        {
            return Err("RaTeX returned invalid DisplayList dimensions".to_string());
        }
        if self.items.len() > MAX_ITEMS {
            return Err(format!(
                "RaTeX returned {} display items (limit {})",
                self.items.len(),
                MAX_ITEMS
            ));
        }
        for item in &self.items {
            match item {
                MathDisplayItem::GlyphPath {
                    x, y, scale, color, ..
                } => {
                    if !x.is_finite() || !y.is_finite() || !scale.is_finite() || *scale <= 0.0 {
                        return Err("RaTeX returned invalid glyph geometry".to_string());
                    }
                    validate_color(*color)?;
                }
                MathDisplayItem::Line {
                    x,
                    y,
                    width,
                    thickness,
                    color,
                    ..
                } => {
                    if !x.is_finite()
                        || !y.is_finite()
                        || !width.is_finite()
                        || !thickness.is_finite()
                        || *width < 0.0
                        || *thickness < 0.0
                    {
                        return Err("RaTeX returned invalid line geometry".to_string());
                    }
                    validate_color(*color)?;
                }
                MathDisplayItem::Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                } => {
                    if !x.is_finite()
                        || !y.is_finite()
                        || !width.is_finite()
                        || !height.is_finite()
                        || *width < 0.0
                        || *height < 0.0
                    {
                        return Err("RaTeX returned invalid rectangle geometry".to_string());
                    }
                    validate_color(*color)?;
                }
                MathDisplayItem::Path {
                    x,
                    y,
                    commands,
                    color,
                    ..
                } => {
                    if !x.is_finite() || !y.is_finite() || commands.len() > MAX_ITEMS {
                        return Err("RaTeX returned invalid path geometry".to_string());
                    }
                    for command in commands {
                        let all_finite =
                            |values: &[f64]| values.iter().all(|value| value.is_finite());
                        let valid = match command {
                            MathPathCommand::MoveTo { x, y } | MathPathCommand::LineTo { x, y } => {
                                all_finite(&[*x, *y])
                            }
                            MathPathCommand::QuadTo { x1, y1, x, y } => {
                                all_finite(&[*x1, *y1, *x, *y])
                            }
                            MathPathCommand::CubicTo {
                                x1,
                                y1,
                                x2,
                                y2,
                                x,
                                y,
                            } => all_finite(&[*x1, *y1, *x2, *y2, *x, *y]),
                            MathPathCommand::Close => true,
                            MathPathCommand::Unknown => {
                                return Err("RaTeX returned an unknown path command".to_string())
                            }
                        };
                        if !valid {
                            return Err("RaTeX returned a non-finite path coordinate".to_string());
                        }
                    }
                    validate_color(*color)?;
                }
                MathDisplayItem::Unknown => {}
            }
        }
        Ok(())
    }
}

fn validate_color(color: MathColor) -> Result<(), String> {
    if [color.r, color.g, color.b, color.a]
        .iter()
        .any(|value| !value.is_finite())
    {
        Err("RaTeX returned a non-finite color".to_string())
    } else {
        Ok(())
    }
}

#[derive(Debug)]
struct MathFontSet {
    faces: HashMap<String, Typeface>,
    fallback: Typeface,
}

impl MathFontSet {
    fn load() -> Self {
        let fallback = {
            let _guard = font_lock();
            Font::default().typeface()
        };
        let plugin = match get_math_plugin() {
            Ok(plugin) => plugin,
            Err(_) => {
                return Self {
                    faces: HashMap::new(),
                    fallback,
                }
            }
        };
        let ids = [
            "AMS-Regular",
            "Caligraphic-Regular",
            "Fraktur-Regular",
            "Fraktur-Bold",
            "Main-Regular",
            "Main-Bold",
            "Main-Italic",
            "Main-BoldItalic",
            "Math-Italic",
            "Math-BoldItalic",
            "SansSerif-Regular",
            "SansSerif-Bold",
            "SansSerif-Italic",
            "Script-Regular",
            "Typewriter-Regular",
            "Size1-Regular",
            "Size2-Regular",
            "Size3-Regular",
            "Size4-Regular",
        ];
        let mut faces = HashMap::new();
        let _guard = font_lock();
        let font_mgr = FontMgr::default();
        for id in ids {
            match plugin.font_data(id) {
                Ok(bytes) => match font_mgr.new_from_data(Data::new_copy(bytes), None) {
                    Some(typeface) => {
                        faces.insert(id.to_string(), typeface);
                    }
                    None => eprintln!("[j2v] warning: failed to parse embedded KaTeX font '{id}'"),
                },
                Err(err) => eprintln!("[j2v] warning: {err}"),
            }
        }
        Self { faces, fallback }
    }

    fn typeface(&self, id: &str) -> Option<&Typeface> {
        self.faces
            .get(id)
            .or_else(|| self.faces.get("Main-Regular"))
    }
}

static MATH_FONTS: OnceLock<Arc<MathFontSet>> = OnceLock::new();

fn math_fonts() -> &'static Arc<MathFontSet> {
    MATH_FONTS.get_or_init(|| Arc::new(MathFontSet::load()))
}

/// Cached compiled equation. Geometry is stored in em units; `unit_scale` is
/// the node font size used for the cached Skia picture.
#[derive(Debug)]
pub struct CachedMath {
    pub list: Arc<MathDisplayList>,
    pub width: f32,
    pub height: f32,
    pub unit_scale: f32,
    picture: OnceLock<Result<Arc<Picture>, String>>,
}

impl CachedMath {
    fn picture(&self, fonts: &MathFontSet) -> Result<&Arc<Picture>, String> {
        self.picture
            .get_or_init(|| {
                let bounds = Rect::from_wh(self.width, self.height);
                let mut recorder = PictureRecorder::new();
                let picture = {
                    let _guard = font_lock();
                    let canvas = recorder.begin_recording(bounds, false);
                    canvas.clip_rect(bounds, skia_safe::ClipOp::Intersect, true);
                    render_display_list(canvas, &self.list, self.unit_scale, 0.0, 0.0, 1.0, fonts);
                    recorder.finish_recording_as_picture(Some(&bounds))
                };
                picture
                    .map(Arc::new)
                    .ok_or_else(|| "Failed to record RaTeX equation picture".to_string())
            })
            .as_ref()
            .map_err(|err| err.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MathCacheKey {
    formula: String,
    font_size_bits: u32,
    color_rgba: u32,
    display_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct MathEnvelopeKey {
    formula_hash_a: u64,
    formula_hash_b: u64,
    formula_count: usize,
    font_size_bits: u32,
    display_mode: bool,
}

impl MathEnvelopeKey {
    fn from_formulas(formulas: &[&str], font_size: f32, display_mode: bool) -> Self {
        let mut h1 = std::collections::hash_map::DefaultHasher::new();
        let mut h2: u64 = 0xcbf29ce484222325;
        for formula in formulas {
            formula.hash(&mut h1);
            for byte in formula.as_bytes() {
                h2 ^= u64::from(*byte);
                h2 = h2.wrapping_mul(0x100000001b3);
            }
            h2 ^= 0xff;
            h2 = h2.wrapping_mul(0x100000001b3);
        }
        Self {
            formula_hash_a: h1.finish(),
            formula_hash_b: h2,
            formula_count: formulas.len(),
            font_size_bits: font_size.to_bits(),
            display_mode,
        }
    }
}

/// Cache for compiled equations, state envelopes, and adjacent-state morph plans.
#[derive(Clone)]
pub struct MathCache {
    cache: Arc<Mutex<HashMap<MathCacheKey, Result<Arc<CachedMath>, String>>>>,
    envelopes: Arc<Mutex<HashMap<MathEnvelopeKey, (f32, f32)>>>,
    morphs: Arc<Mutex<HashMap<(String, String, bool), Arc<MorphPlan>>>>,
    fonts: &'static Arc<MathFontSet>,
}

impl Default for MathCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MathCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            envelopes: Arc::new(Mutex::new(HashMap::new())),
            morphs: Arc::new(Mutex::new(HashMap::new())),
            fonts: math_fonts(),
        }
    }

    /// Retrieve or compile one equation. Plugin work happens outside the mutex;
    /// project prewarm ensures workers normally see only cache hits.
    pub fn get_or_compile(
        &self,
        formula: &str,
        font_size: f32,
        color_rgba: u32,
        display_mode: bool,
    ) -> Result<Arc<CachedMath>, String> {
        let key = MathCacheKey {
            formula: formula.to_string(),
            font_size_bits: font_size.to_bits(),
            color_rgba,
            display_mode,
        };
        if let Ok(map) = self.cache.lock() {
            if let Some(result) = map.get(&key) {
                return result.clone();
            }
        }

        let compiled = Self::compile_uncached(formula, font_size, color_rgba, display_mode);
        if let Ok(mut map) = self.cache.lock() {
            map.insert(key, compiled.clone());
        }
        compiled
    }

    fn compile_uncached(
        formula: &str,
        font_size: f32,
        color_rgba: u32,
        display_mode: bool,
    ) -> Result<Arc<CachedMath>, String> {
        let plugin = get_math_plugin().map_err(|err| err.to_string())?;
        let (json, width, height) = plugin.compile(formula, font_size, color_rgba, display_mode)?;
        let list: MathDisplayList =
            serde_json::from_str(&json).map_err(|err| format!("DisplayList JSON error: {err}"))?;
        list.validate()?;
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            list.width as f32 * font_size
        };
        let height = if height.is_finite() && height > 0.0 {
            height
        } else {
            list.total_height() as f32 * font_size
        };
        Ok(Arc::new(CachedMath {
            list: Arc::new(list),
            width,
            height,
            unit_scale: font_size,
            picture: OnceLock::new(),
        }))
    }

    fn morph_plan(
        &self,
        from_formula: &str,
        to_formula: &str,
        from: &Arc<CachedMath>,
        to: &Arc<CachedMath>,
        display_mode: bool,
    ) -> Arc<MorphPlan> {
        let key = (
            from_formula.to_string(),
            to_formula.to_string(),
            display_mode,
        );
        if let Ok(map) = self.morphs.lock() {
            if let Some(plan) = map.get(&key) {
                return plan.clone();
            }
        }
        let plan = Arc::new(MorphPlan::build(&from.list, &to.list));
        if let Ok(mut map) = self.morphs.lock() {
            map.insert(key, plan.clone());
        }
        plan
    }

    /// Return the dimension envelope across `formulas` for `(font_size, display_mode)`.
    ///
    /// Keyed independently of `color_rgba` so color animations never recompile
    /// inactive states, and using a `Copy` fingerprint so cache hits allocate nothing.
    pub fn envelope_size(&self, formulas: &[&str], font_size: f32, display_mode: bool) -> (f32, f32) {
        let key = MathEnvelopeKey::from_formulas(formulas, font_size, display_mode);
        if let Ok(map) = self.envelopes.lock() {
            if let Some(&dims) = map.get(&key) {
                return dims;
            }
        }

        let mut max_w = 0.0f32;
        let mut max_h = 0.0f32;
        for &formula in formulas {
            if let Ok(cached) = self.get_or_compile(formula, font_size, 0xffffffff, display_mode) {
                max_w = max_w.max(cached.width);
                max_h = max_h.max(cached.height);
            }
        }
        let dims = (max_w, max_h);
        if let Ok(mut map) = self.envelopes.lock() {
            map.insert(key, dims);
        }
        dims
    }

    /// Compile every discrete equation and adjacent morph plan before parallel
    /// workers start. Static `content`, aliases, and `mathStates` are supported.
    pub fn prewarm_project(&self, project: &ResolvedProject) {
        for scene in &project.scenes {
            for node in &scene.nodes {
                self.prewarm_node(node);
            }
        }
        for node in &project.overlays {
            self.prewarm_node(node);
        }
    }

    fn prewarm_node(&self, node: &ResolvedNode) {
        if matches!(node.node.tag.as_str(), "math" | "typst") {
            let formulas = formulas_for(node.node.content.as_deref(), &node.node.attrs);
            let font_size = extract_font_size(node.node.style.as_ref());
            let color = extract_color_rgba(node.node.style.as_ref());
            let display = extract_display_mode(&node.node.attrs);
            let mut compiled = Vec::with_capacity(formulas.len());
            let mut max_w = 0.0f32;
            let mut max_h = 0.0f32;
            for formula in &formulas {
                if let Ok(cached) = self.get_or_compile(formula, font_size, color, display) {
                    max_w = max_w.max(cached.width);
                    max_h = max_h.max(cached.height);
                    compiled.push(((*formula).to_string(), cached));
                }
            }
            if formulas.len() > 1 && max_w > 0.0 && max_h > 0.0 {
                let key = MathEnvelopeKey::from_formulas(&formulas, font_size, display);
                if let Ok(mut map) = self.envelopes.lock() {
                    map.insert(key, (max_w, max_h));
                }
            }
            for pair in compiled.windows(2) {
                let (from_formula, from) = &pair[0];
                let (to_formula, to) = &pair[1];
                let _ = self.morph_plan(from_formula, to_formula, from, to, display);
            }
        }
        for child in &node.children {
            self.prewarm_node(child);
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum MorphPair {
    Glyph {
        from: usize,
        to: usize,
        fade_scale: bool,
    },
    Line {
        from: usize,
        to: usize,
    },
    Rect {
        from: usize,
        to: usize,
    },
    Path {
        from: usize,
        to: usize,
    },
    Out(usize),
    In(usize),
}

#[derive(Debug, Clone, Default)]
pub struct MorphPlan {
    pairs: Vec<MorphPair>,
}

impl MorphPlan {
    fn build(from: &MathDisplayList, to: &MathDisplayList) -> Self {
        let mut from_pairs: Vec<Option<MorphPair>> = vec![None; from.items.len()];
        let mut to_matched = vec![false; to.items.len()];

        let from_glyphs: Vec<usize> = from
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                matches!(item, MathDisplayItem::GlyphPath { .. }).then_some(index)
            })
            .collect();
        let to_glyphs: Vec<usize> = to
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                matches!(item, MathDisplayItem::GlyphPath { .. }).then_some(index)
            })
            .collect();
        let from_keys: Vec<(&str, u32, u32)> = from_glyphs
            .iter()
            .map(|index| glyph_exact_key(&from.items[*index]))
            .collect();
        let to_keys: Vec<(&str, u32, u32)> = to_glyphs
            .iter()
            .map(|index| glyph_exact_key(&to.items[*index]))
            .collect();
        for (a, b) in sequence_matches(&from_keys, &to_keys) {
            let from_index = from_glyphs[a];
            let to_index = to_glyphs[b];
            from_pairs[from_index] = Some(MorphPair::Glyph {
                from: from_index,
                to: to_index,
                fade_scale: false,
            });
            to_matched[to_index] = true;
        }

        // Second pass: same glyph at a different scale (scripts, delimiters,
        // size commands). These move but crossfade instead of stretching.
        let mut available: HashMap<(&str, u32), VecDeque<usize>> = HashMap::new();
        for (position, index) in to_glyphs.iter().copied().enumerate() {
            if to_matched[index] {
                continue;
            }
            let MathDisplayItem::GlyphPath {
                font, char_code, ..
            } = &to.items[index]
            else {
                continue;
            };
            available
                .entry((font.as_str(), *char_code))
                .or_default()
                .push_back(position);
        }
        for index in from_glyphs.iter().copied() {
            if from_pairs[index].is_some() {
                continue;
            }
            let MathDisplayItem::GlyphPath {
                font, char_code, ..
            } = &from.items[index]
            else {
                continue;
            };
            let Some(to_position) = available
                .get_mut(&(font.as_str(), *char_code))
                .and_then(VecDeque::pop_front)
            else {
                continue;
            };
            let to_index = to_glyphs[to_position];
            if to_matched[to_index] {
                continue;
            }
            let from_scale = glyph_scale(&from.items[index]);
            let to_scale = glyph_scale(&to.items[to_index]);
            from_pairs[index] = Some(MorphPair::Glyph {
                from: index,
                to: to_index,
                fade_scale: (from_scale - to_scale).abs() > 0.05,
            });
            to_matched[to_index] = true;
        }

        match_nearest_by_position(
            &from.items,
            &to.items,
            &mut from_pairs,
            &mut to_matched,
            MorphPair::Line { from: 0, to: 0 },
            |item| matches!(item, MathDisplayItem::Line { .. }),
            |item| match item {
                MathDisplayItem::Line { y, .. } => *y,
                _ => 0.0,
            },
        );
        match_nearest_by_position(
            &from.items,
            &to.items,
            &mut from_pairs,
            &mut to_matched,
            MorphPair::Rect { from: 0, to: 0 },
            |item| matches!(item, MathDisplayItem::Rect { .. }),
            |item| match item {
                MathDisplayItem::Rect { y, .. } => *y,
                _ => 0.0,
            },
        );

        let mut available_paths: HashMap<Vec<u8>, VecDeque<usize>> = HashMap::new();
        for (index, item) in to.items.iter().enumerate() {
            if let Some(shape) = path_shape_signature(item) {
                available_paths.entry(shape).or_default().push_back(index);
            }
        }
        for (from_index, item) in from.items.iter().enumerate() {
            if from_pairs[from_index].is_some() {
                continue;
            }
            let Some(shape) = path_shape_signature(item) else {
                continue;
            };
            if let Some(to_index) = available_paths
                .get_mut(&shape)
                .and_then(VecDeque::pop_front)
            {
                from_pairs[from_index] = Some(MorphPair::Path {
                    from: from_index,
                    to: to_index,
                });
                to_matched[to_index] = true;
            }
        }

        let mut pairs = Vec::with_capacity(from.items.len() + to.items.len());
        for (index, pair) in from_pairs.into_iter().enumerate() {
            pairs.push(pair.unwrap_or(MorphPair::Out(index)));
        }
        for (index, matched) in to_matched.into_iter().enumerate() {
            if !matched {
                pairs.push(MorphPair::In(index));
            }
        }
        Self { pairs }
    }
}

fn glyph_exact_key(item: &MathDisplayItem) -> (&str, u32, u32) {
    match item {
        MathDisplayItem::GlyphPath {
            font,
            glyph_code,
            char_code,
            scale,
            ..
        } => (
            font.as_str(),
            glyph_code.unwrap_or(*char_code),
            (scale * 1000.0).round().max(0.0) as u32,
        ),
        _ => ("", 0, 0),
    }
}

fn glyph_scale(item: &MathDisplayItem) -> f64 {
    match item {
        MathDisplayItem::GlyphPath { scale, .. } => *scale,
        _ => 1.0,
    }
}

fn sequence_matches<T: Eq + Hash>(from: &[T], to: &[T]) -> Vec<(usize, usize)> {
    if from.is_empty() || to.is_empty() {
        return Vec::new();
    }
    if from.len().saturating_mul(to.len()) <= LCS_CELL_LIMIT {
        let n = from.len();
        let m = to.len();
        let mut dp = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i][j] = if from[i] == to[j] {
                    dp[i + 1][j + 1] + 1
                } else {
                    dp[i + 1][j].max(dp[i][j + 1])
                };
            }
        }
        let mut matches = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if from[i] == to[j] {
                matches.push((i, j));
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
        matches
    } else {
        let mut available: HashMap<&T, VecDeque<usize>> = HashMap::new();
        for (index, key) in to.iter().enumerate() {
            available.entry(key).or_default().push_back(index);
        }
        let mut matches = Vec::new();
        for (from_index, key) in from.iter().enumerate() {
            if let Some(to_index) = available.get_mut(key).and_then(VecDeque::pop_front) {
                matches.push((from_index, to_index));
            }
        }
        matches
    }
}

#[allow(clippy::too_many_arguments)]
fn match_nearest_by_position<F, K>(
    from: &[MathDisplayItem],
    to: &[MathDisplayItem],
    from_pairs: &mut [Option<MorphPair>],
    to_matched: &mut [bool],
    prototype: MorphPair,
    predicate: F,
    position: K,
) where
    F: Fn(&MathDisplayItem) -> bool,
    K: Fn(&MathDisplayItem) -> f64,
{
    let mut from_indices: Vec<usize> = from
        .iter()
        .enumerate()
        .filter_map(|(index, item)| predicate(item).then_some(index))
        .collect();
    let mut to_indices: Vec<usize> = to
        .iter()
        .enumerate()
        .filter_map(|(index, item)| predicate(item).then_some(index))
        .collect();
    from_indices.sort_by(|a, b| {
        position(&from[*a])
            .partial_cmp(&position(&from[*b]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    to_indices.sort_by(|a, b| {
        position(&to[*a])
            .partial_cmp(&position(&to[*b]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (from_index, to_index) in from_indices.into_iter().zip(to_indices) {
        if from_pairs[from_index].is_some() || to_matched[to_index] {
            continue;
        }
        let pair = match prototype {
            MorphPair::Line { .. } => MorphPair::Line {
                from: from_index,
                to: to_index,
            },
            MorphPair::Rect { .. } => MorphPair::Rect {
                from: from_index,
                to: to_index,
            },
            _ => return,
        };
        from_pairs[from_index] = Some(pair);
        to_matched[to_index] = true;
    }
}

fn path_shape_signature(item: &MathDisplayItem) -> Option<Vec<u8>> {
    let MathDisplayItem::Path { commands, .. } = item else {
        return None;
    };
    Some(
        commands
            .iter()
            .map(|cmd| match cmd {
                MathPathCommand::MoveTo { .. } => 0,
                MathPathCommand::LineTo { .. } => 1,
                MathPathCommand::QuadTo { .. } => 2,
                MathPathCommand::CubicTo { .. } => 3,
                MathPathCommand::Close => 4,
                MathPathCommand::Unknown => 5,
            })
            .collect(),
    )
}

/// Measure the stable envelope of every discrete equation state.
pub fn measure_math_node(node: &ResolvedNode) -> (f32, f32) {
    let formulas = formulas_for(node.node.content.as_deref(), &node.node.attrs);
    if formulas.is_empty() {
        return (0.0, 0.0);
    }
    let font_size = extract_font_size(node.node.style.as_ref());
    let display_mode = extract_display_mode(&node.node.attrs);
    static MEASURE_CACHE: OnceLock<MathCache> = OnceLock::new();
    let cache = MEASURE_CACHE.get_or_init(MathCache::new);

    let mut width = 0.0f32;
    let mut height = 0.0f32;
    let mut longest = 0usize;
    for formula in formulas {
        longest = longest.max(formula.len());
        match cache.get_or_compile(formula, font_size, 0xffffffff, display_mode) {
            Ok(cached) => {
                width = width.max(cached.width);
                height = height.max(cached.height);
            }
            Err(_) => {
                width = width.max((font_size * (formula.len() as f32 * 0.55)).max(160.0));
                height = height.max((font_size * 1.5).max(48.0));
            }
        }
    }
    if width <= 0.0 {
        width = (font_size * (longest as f32 * 0.55)).max(160.0);
    }
    if height <= 0.0 {
        height = (font_size * 1.5).max(48.0);
    }
    (width, height)
}

fn formulas_for<'a>(
    content: Option<&'a str>,
    attrs: &'a HashMap<String, serde_json::Value>,
) -> Vec<&'a str> {
    let states = state_formulas(attrs);
    if !states.is_empty() {
        states
    } else {
        static_formula(content, attrs).into_iter().collect()
    }
}

pub fn extract_font_size(style: Option<&Style>) -> f32 {
    style
        .and_then(|style| style.font_size.clone())
        .map(|size| match size {
            j2v_types::values::LengthPercentage::Points(points) => points,
            _ => 32.0,
        })
        .filter(|size| size.is_finite() && *size > 0.0)
        .unwrap_or(32.0)
}

pub fn extract_display_mode(attrs: &HashMap<String, serde_json::Value>) -> bool {
    attrs
        .get("display")
        .or_else(|| attrs.get("block"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true)
}

pub fn extract_color_rgba(style: Option<&Style>) -> u32 {
    style
        .and_then(|style| style.color)
        .map(|color| {
            let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u32;
            let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u32;
            let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u32;
            let a = (color.a.clamp(0.0, 1.0) * 255.0).round() as u32;
            (r << 24) | (g << 16) | (b << 8) | a
        })
        .unwrap_or(0xffffffff)
}

fn compute_content_rect(local_rect: Rect, style: Option<&Style>) -> Rect {
    // CSS percentage padding (all 4 sides) resolves against inline size (width).
    let inline_basis = local_rect.width().max(0.0);
    let padding = crate::painter::resolve_padding_px(style, inline_basis, inline_basis);
    let borders = crate::borders::resolve_borders(style);
    let border_inset = |side: crate::borders::BorderSide| {
        if side.is_visible() {
            side.width.max(0.0)
        } else {
            0.0
        }
    };
    let left_inset = border_inset(borders.left) + padding[3].max(0.0);
    let top_inset = border_inset(borders.top) + padding[0].max(0.0);
    let right_inset = border_inset(borders.right) + padding[1].max(0.0);
    let bottom_inset = border_inset(borders.bottom) + padding[2].max(0.0);

    let content_left = local_rect.left() + left_inset;
    let content_top = local_rect.top() + top_inset;
    let content_right = (local_rect.right() - right_inset).max(content_left);
    let content_bottom = (local_rect.bottom() - bottom_inset).max(content_top);
    Rect::from_ltrb(content_left, content_top, content_right, content_bottom)
}

/// Render a `<math>` node using effective animated/baked values.
#[allow(clippy::too_many_arguments)]
pub fn render_math_node(
    canvas: &Canvas,
    node: &ResolvedNode,
    content: Option<&str>,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    local_rect: Rect,
    border_radius: f32,
    math_cache: &MathCache,
) {
    canvas.save();
    if border_radius > 0.0 {
        let rrect = skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
    }

    let content_rect = compute_content_rect(local_rect, style);

    let result = render_math_inner(canvas, content, attrs, style, content_rect, math_cache);
    if let Err((formula, err)) = result {
        static WARN_COUNT: std::sync::atomic::AtomicUsize =
            std::sync::atomic::AtomicUsize::new(0);
        let count = WARN_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if count < 5 {
            eprintln!(
                "[j2v] warning: 'math' node '{}' failed to compile formula '{}': {}",
                node.id.as_deref().unwrap_or(""),
                formula,
                err
            );
        } else if count == 5 {
            eprintln!(
                "[j2v] warning: 'math' node '{}' failed to compile formula '{}': {} (suppressing further math warning logs)",
                node.id.as_deref().unwrap_or(""),
                formula,
                err
            );
        }
        render_fallback_card(canvas, &formula, local_rect, border_radius);
    }
    canvas.restore();
}

#[allow(clippy::too_many_arguments)]
fn render_math_inner(
    canvas: &Canvas,
    content: Option<&str>,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    local_rect: Rect,
    math_cache: &MathCache,
) -> Result<(), (String, String)> {
    let formulas = formulas_for(content, attrs);
    let Some(first_formula) = formulas.first().copied() else {
        return Ok(());
    };
    let font_size = extract_font_size(style);
    let color_rgba = extract_color_rgba(style);
    let display_mode = extract_display_mode(attrs);
    let fit = style
        .and_then(|style| style.object_fit)
        .unwrap_or(ObjectFit::Contain);
    let object_position = style.and_then(|style| style.object_position.as_deref());

    let compile = |formula: &str| {
        math_cache
            .get_or_compile(formula, font_size, color_rgba, display_mode)
            .map_err(|err| (formula.to_string(), err))
    };

    if formulas.len() == 1 {
        let cached = compile(first_formula)?;
        render_cached_math(
            canvas,
            &cached,
            cached.width,
            cached.height,
            local_rect,
            fit,
            object_position,
            math_cache.fonts,
        )
        .map_err(|err| (first_formula.to_string(), err))?;
        return Ok(());
    }

    let sample = sample_math_state(j2v_types::math::state_value(attrs), formulas.len())
        .ok_or_else(|| (first_formula.to_string(), "No equation states".to_string()))?;
    let from_formula = formulas[sample.from];
    let to_formula = formulas[sample.to];
    let from = compile(from_formula)?;
    let to = compile(to_formula)?;
    let transition = parse_math_transition(attrs.get("mathTransition"));

    // Use a single cached envelope across all states so objectFit scaling never
    // snaps when a transition begins or ends, without recompiling inactive states.
    let (cached_env_w, cached_env_h) = math_cache.envelope_size(&formulas, font_size, display_mode);
    let envelope_w = cached_env_w.max(from.width).max(to.width);
    let envelope_h = cached_env_h.max(from.height).max(to.height);

    if sample.from == sample.to
        || sample.progress <= 0.0001
        || transition.kind == MathTransitionKind::None
    {
        let (selected, selected_formula) =
            if transition.kind == MathTransitionKind::None && sample.progress >= 0.5 {
                (&to, to_formula)
            } else {
                (&from, from_formula)
            };
        render_cached_math(
            canvas,
            selected,
            envelope_w,
            envelope_h,
            local_rect,
            fit,
            object_position,
            math_cache.fonts,
        )
        .map_err(|err| (selected_formula.to_string(), err))?;
        return Ok(());
    }
    if sample.progress >= 0.9999 {
        render_cached_math(
            canvas,
            &to,
            envelope_w,
            envelope_h,
            local_rect,
            fit,
            object_position,
            math_cache.fonts,
        )
        .map_err(|err| (to_formula.to_string(), err))?;
        return Ok(());
    }

    let placement = compute_placement(envelope_w, envelope_h, local_rect, fit, object_position);
    canvas.save();
    if placement.clip {
        canvas.clip_rect(local_rect, skia_safe::ClipOp::Intersect, true);
    }
    canvas.translate((placement.x, placement.y));
    canvas.scale((placement.scale_x, placement.scale_y));
    canvas.clip_rect(
        Rect::from_wh(envelope_w, envelope_h),
        skia_safe::ClipOp::Intersect,
        true,
    );

    let from_offset = (
        (envelope_w - from.width) * 0.5,
        (envelope_h - from.height) * 0.5,
    );
    let to_offset = (
        (envelope_w - to.width) * 0.5,
        (envelope_h - to.height) * 0.5,
    );
    let t = sample.progress;
    match transition.kind {
        MathTransitionKind::Morph => {
            let plan = math_cache.morph_plan(from_formula, to_formula, &from, &to, display_mode);
            render_morph_plan(
                canvas,
                &plan,
                &from.list,
                &to.list,
                from.unit_scale,
                from_offset,
                to_offset,
                t,
                math_cache.fonts,
            );
        }
        MathTransitionKind::Crossfade => {
            render_display_list(
                canvas,
                &from.list,
                from.unit_scale,
                from_offset.0,
                from_offset.1,
                1.0 - t,
                math_cache.fonts,
            );
            render_display_list(
                canvas,
                &to.list,
                to.unit_scale,
                to_offset.0,
                to_offset.1,
                t,
                math_cache.fonts,
            );
        }
        MathTransitionKind::Slide => {
            let (dx, dy) = direction_vector(transition.direction, transition.distance);
            render_display_list(
                canvas,
                &from.list,
                from.unit_scale,
                from_offset.0 - dx * t,
                from_offset.1 - dy * t,
                1.0 - t,
                math_cache.fonts,
            );
            render_display_list(
                canvas,
                &to.list,
                to.unit_scale,
                to_offset.0 + dx * (1.0 - t),
                to_offset.1 + dy * (1.0 - t),
                t,
                math_cache.fonts,
            );
        }
        MathTransitionKind::None => {}
    }
    canvas.restore();
    Ok(())
}

struct Placement {
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    clip: bool,
}

fn compute_placement(
    source_w: f32,
    source_h: f32,
    dest: Rect,
    fit: ObjectFit,
    object_position: Option<&str>,
) -> Placement {
    if source_w <= 0.0 || source_h <= 0.0 || dest.width() <= 0.0 || dest.height() <= 0.0 {
        return Placement {
            x: dest.left(),
            y: dest.top(),
            scale_x: 0.0,
            scale_y: 0.0,
            clip: false,
        };
    }
    let (pos_x, pos_y) = crate::image_node::parse_object_position(object_position);
    let (scale_x, scale_y, drawn_w, drawn_h, clip) = match fit {
        ObjectFit::Fill => (
            dest.width() / source_w,
            dest.height() / source_h,
            dest.width(),
            dest.height(),
            false,
        ),
        ObjectFit::Contain => {
            let scale = (dest.width() / source_w).min(dest.height() / source_h);
            (scale, scale, source_w * scale, source_h * scale, false)
        }
        ObjectFit::Cover => {
            let scale = (dest.width() / source_w).max(dest.height() / source_h);
            (scale, scale, source_w * scale, source_h * scale, true)
        }
        ObjectFit::None => (
            1.0,
            1.0,
            source_w,
            source_h,
            source_w > dest.width() + 0.01 || source_h > dest.height() + 0.01,
        ),
        ObjectFit::ScaleDown => {
            let scale = (dest.width() / source_w)
                .min(dest.height() / source_h)
                .min(1.0);
            (scale, scale, source_w * scale, source_h * scale, false)
        }
    };
    let x = if matches!(fit, ObjectFit::Fill) {
        dest.left()
    } else {
        dest.left() + (dest.width() - drawn_w) * pos_x
    };
    let y = if matches!(fit, ObjectFit::Fill) {
        dest.top()
    } else {
        dest.top() + (dest.height() - drawn_h) * pos_y
    };
    Placement {
        x,
        y,
        scale_x,
        scale_y,
        clip,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_cached_math(
    canvas: &Canvas,
    cached: &CachedMath,
    envelope_w: f32,
    envelope_h: f32,
    dest: Rect,
    fit: ObjectFit,
    object_position: Option<&str>,
    fonts: &MathFontSet,
) -> Result<(), String> {
    let placement = compute_placement(envelope_w, envelope_h, dest, fit, object_position);
    if placement.scale_x <= 0.0 || placement.scale_y <= 0.0 {
        return Ok(());
    }
    let picture = cached.picture(fonts)?;
    canvas.save();
    if placement.clip {
        canvas.clip_rect(dest, skia_safe::ClipOp::Intersect, true);
    }
    canvas.translate((placement.x, placement.y));
    canvas.scale((placement.scale_x, placement.scale_y));
    canvas.translate((
        (envelope_w - cached.width) * 0.5,
        (envelope_h - cached.height) * 0.5,
    ));
    picture.playback(canvas);
    canvas.restore();
    Ok(())
}

fn direction_vector(direction: MathDirection, distance: f32) -> (f32, f32) {
    match direction {
        MathDirection::Left => (-distance, 0.0),
        MathDirection::Right => (distance, 0.0),
        MathDirection::Up => (0.0, -distance),
        MathDirection::Down => (0.0, distance),
    }
}

fn render_display_list(
    canvas: &Canvas,
    list: &MathDisplayList,
    unit_scale: f32,
    offset_x: f32,
    offset_y: f32,
    alpha: f32,
    fonts: &MathFontSet,
) {
    for item in &list.items {
        draw_item(canvas, item, unit_scale, offset_x, offset_y, alpha, fonts);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_morph_plan(
    canvas: &Canvas,
    plan: &MorphPlan,
    from: &MathDisplayList,
    to: &MathDisplayList,
    unit_scale: f32,
    from_offset: (f32, f32),
    to_offset: (f32, f32),
    t: f32,
    fonts: &MathFontSet,
) {
    for pair in &plan.pairs {
        match *pair {
            MorphPair::Glyph {
                from: from_index,
                to: to_index,
                fade_scale,
            } => {
                let (
                    MathDisplayItem::GlyphPath {
                        x: from_x,
                        y: from_y,
                        scale: from_scale,
                        font: from_font,
                        char_code: from_char,
                        glyph_code: from_glyph,
                        color: from_color,
                    },
                    MathDisplayItem::GlyphPath {
                        x: to_x,
                        y: to_y,
                        scale: to_scale,
                        font: to_font,
                        char_code: to_char,
                        glyph_code: to_glyph,
                        color: to_color,
                    },
                ) = (&from.items[from_index], &to.items[to_index])
                else {
                    continue;
                };
                let x = lerp(
                    (*from_x as f32 * unit_scale) + from_offset.0,
                    (*to_x as f32 * unit_scale) + to_offset.0,
                    t,
                );
                let y = lerp(
                    (*from_y as f32 * unit_scale) + from_offset.1,
                    (*to_y as f32 * unit_scale) + to_offset.1,
                    t,
                );
                if fade_scale {
                    draw_glyph_values(
                        canvas,
                        from_font,
                        *from_char,
                        from_glyph.unwrap_or(*from_char),
                        x,
                        y,
                        *from_scale as f32 * unit_scale,
                        *from_color,
                        1.0 - t,
                        fonts,
                    );
                    draw_glyph_values(
                        canvas,
                        to_font,
                        *to_char,
                        to_glyph.unwrap_or(*to_char),
                        x,
                        y,
                        *to_scale as f32 * unit_scale,
                        *to_color,
                        t,
                        fonts,
                    );
                } else {
                    draw_glyph_values(
                        canvas,
                        if t < 0.5 { from_font } else { to_font },
                        if t < 0.5 { *from_char } else { *to_char },
                        if t < 0.5 {
                            from_glyph.unwrap_or(*from_char)
                        } else {
                            to_glyph.unwrap_or(*to_char)
                        },
                        x,
                        y,
                        lerp(*from_scale as f32, *to_scale as f32, t) * unit_scale,
                        from_color.lerp(*to_color, t),
                        1.0,
                        fonts,
                    );
                }
            }
            MorphPair::Line {
                from: from_index,
                to: to_index,
            } => {
                let (
                    MathDisplayItem::Line {
                        x: ax,
                        y: ay,
                        width: aw,
                        thickness: at,
                        color: ac,
                        dashed: ad,
                    },
                    MathDisplayItem::Line {
                        x: bx,
                        y: by,
                        width: bw,
                        thickness: bt,
                        color: bc,
                        dashed: bd,
                    },
                ) = (&from.items[from_index], &to.items[to_index])
                else {
                    continue;
                };
                draw_line_values(
                    canvas,
                    lerp(
                        (*ax as f32 * unit_scale) + from_offset.0,
                        (*bx as f32 * unit_scale) + to_offset.0,
                        t,
                    ),
                    lerp(
                        (*ay as f32 * unit_scale) + from_offset.1,
                        (*by as f32 * unit_scale) + to_offset.1,
                        t,
                    ),
                    lerp(*aw as f32, *bw as f32, t) * unit_scale,
                    lerp(*at as f32, *bt as f32, t) * unit_scale,
                    *ad || *bd,
                    ac.lerp(*bc, t),
                    1.0,
                );
            }
            MorphPair::Rect {
                from: from_index,
                to: to_index,
            } => {
                let (
                    MathDisplayItem::Rect {
                        x: ax,
                        y: ay,
                        width: aw,
                        height: ah,
                        color: ac,
                    },
                    MathDisplayItem::Rect {
                        x: bx,
                        y: by,
                        width: bw,
                        height: bh,
                        color: bc,
                    },
                ) = (&from.items[from_index], &to.items[to_index])
                else {
                    continue;
                };
                draw_rect_values(
                    canvas,
                    lerp(
                        (*ax as f32 * unit_scale) + from_offset.0,
                        (*bx as f32 * unit_scale) + to_offset.0,
                        t,
                    ),
                    lerp(
                        (*ay as f32 * unit_scale) + from_offset.1,
                        (*by as f32 * unit_scale) + to_offset.1,
                        t,
                    ),
                    lerp(*aw as f32, *bw as f32, t) * unit_scale,
                    lerp(*ah as f32, *bh as f32, t) * unit_scale,
                    ac.lerp(*bc, t),
                    1.0,
                );
            }
            MorphPair::Path {
                from: from_index,
                to: to_index,
            } => {
                let (
                    MathDisplayItem::Path {
                        x: ax,
                        y: ay,
                        commands: ac,
                        fill: af,
                        color: av,
                    },
                    MathDisplayItem::Path {
                        x: bx,
                        y: by,
                        commands: bc,
                        fill: bf,
                        color: bv,
                    },
                ) = (&from.items[from_index], &to.items[to_index])
                else {
                    continue;
                };
                let mut builder = PathBuilder::new();
                for (a, b) in ac.iter().zip(bc) {
                    append_interpolated_command(
                        &mut builder,
                        a,
                        b,
                        t,
                        unit_scale,
                        lerp(
                            (*ax as f32 * unit_scale) + from_offset.0,
                            (*bx as f32 * unit_scale) + to_offset.0,
                            t,
                        ),
                        lerp(
                            (*ay as f32 * unit_scale) + from_offset.1,
                            (*by as f32 * unit_scale) + to_offset.1,
                            t,
                        ),
                    );
                }
                let path = builder.detach();
                draw_path(canvas, &path, *af || *bf, av.lerp(*bv, t), 1.0, unit_scale);
            }
            MorphPair::Out(index) => draw_item(
                canvas,
                &from.items[index],
                unit_scale,
                from_offset.0,
                from_offset.1,
                1.0 - t,
                fonts,
            ),
            MorphPair::In(index) => draw_item(
                canvas,
                &to.items[index],
                unit_scale,
                to_offset.0,
                to_offset.1,
                t,
                fonts,
            ),
        }
    }
}

fn append_interpolated_command(
    path: &mut PathBuilder,
    from: &MathPathCommand,
    to: &MathPathCommand,
    t: f32,
    unit_scale: f32,
    offset_x: f32,
    offset_y: f32,
) {
    let point = |x: f64, y: f64| {
        (
            x as f32 * unit_scale + offset_x,
            y as f32 * unit_scale + offset_y,
        )
    };
    match (from, to) {
        (MathPathCommand::MoveTo { x: ax, y: ay }, MathPathCommand::MoveTo { x: bx, y: by }) => {
            let (x, y) = point(lerp(*ax, *bx, t as f64), lerp(*ay, *by, t as f64));
            path.move_to((x, y));
        }
        (MathPathCommand::LineTo { x: ax, y: ay }, MathPathCommand::LineTo { x: bx, y: by }) => {
            let (x, y) = point(lerp(*ax, *bx, t as f64), lerp(*ay, *by, t as f64));
            path.line_to((x, y));
        }
        (
            MathPathCommand::QuadTo {
                x1: ax1,
                y1: ay1,
                x: ax,
                y: ay,
            },
            MathPathCommand::QuadTo {
                x1: bx1,
                y1: by1,
                x: bx,
                y: by,
            },
        ) => {
            let (x1, y1) = point(lerp(*ax1, *bx1, t as f64), lerp(*ay1, *by1, t as f64));
            let (x, y) = point(lerp(*ax, *bx, t as f64), lerp(*ay, *by, t as f64));
            path.quad_to((x1, y1), (x, y));
        }
        (
            MathPathCommand::CubicTo {
                x1: ax1,
                y1: ay1,
                x2: ax2,
                y2: ay2,
                x: ax,
                y: ay,
            },
            MathPathCommand::CubicTo {
                x1: bx1,
                y1: by1,
                x2: bx2,
                y2: by2,
                x: bx,
                y: by,
            },
        ) => {
            let (x1, y1) = point(lerp(*ax1, *bx1, t as f64), lerp(*ay1, *by1, t as f64));
            let (x2, y2) = point(lerp(*ax2, *bx2, t as f64), lerp(*ay2, *by2, t as f64));
            let (x, y) = point(lerp(*ax, *bx, t as f64), lerp(*ay, *by, t as f64));
            path.cubic_to((x1, y1), (x2, y2), (x, y));
        }
        (MathPathCommand::Close, MathPathCommand::Close) => {
            path.close();
        }
        _ => {}
    }
}

fn draw_item(
    canvas: &Canvas,
    item: &MathDisplayItem,
    unit_scale: f32,
    offset_x: f32,
    offset_y: f32,
    alpha: f32,
    fonts: &MathFontSet,
) {
    match item {
        MathDisplayItem::GlyphPath {
            x,
            y,
            scale,
            font,
            char_code,
            glyph_code,
            color,
        } => draw_glyph_values(
            canvas,
            font,
            *char_code,
            glyph_code.unwrap_or(*char_code),
            *x as f32 * unit_scale + offset_x,
            *y as f32 * unit_scale + offset_y,
            *scale as f32 * unit_scale,
            *color,
            alpha,
            fonts,
        ),
        MathDisplayItem::Line {
            x,
            y,
            width,
            thickness,
            color,
            dashed,
        } => draw_line_values(
            canvas,
            *x as f32 * unit_scale + offset_x,
            *y as f32 * unit_scale + offset_y,
            *width as f32 * unit_scale,
            *thickness as f32 * unit_scale,
            *dashed,
            *color,
            alpha,
        ),
        MathDisplayItem::Rect {
            x,
            y,
            width,
            height,
            color,
        } => draw_rect_values(
            canvas,
            *x as f32 * unit_scale + offset_x,
            *y as f32 * unit_scale + offset_y,
            *width as f32 * unit_scale,
            *height as f32 * unit_scale,
            *color,
            alpha,
        ),
        MathDisplayItem::Path {
            x,
            y,
            commands,
            fill,
            color,
        } => {
            let mut builder = PathBuilder::new();
            for command in commands {
                append_path_command(
                    &mut builder,
                    command,
                    unit_scale,
                    *x as f32 * unit_scale + offset_x,
                    *y as f32 * unit_scale + offset_y,
                );
            }
            let path = builder.detach();
            draw_path(canvas, &path, *fill, *color, alpha, unit_scale);
        }
        MathDisplayItem::Unknown => {}
    }
}

fn append_path_command(
    path: &mut PathBuilder,
    command: &MathPathCommand,
    unit_scale: f32,
    offset_x: f32,
    offset_y: f32,
) {
    let point = |x: f64, y: f64| {
        (
            x as f32 * unit_scale + offset_x,
            y as f32 * unit_scale + offset_y,
        )
    };
    match command {
        MathPathCommand::MoveTo { x, y } => {
            path.move_to(point(*x, *y));
        }
        MathPathCommand::LineTo { x, y } => {
            path.line_to(point(*x, *y));
        }
        MathPathCommand::QuadTo { x1, y1, x, y } => {
            path.quad_to(point(*x1, *y1), point(*x, *y));
        }
        MathPathCommand::CubicTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => {
            path.cubic_to(point(*x1, *y1), point(*x2, *y2), point(*x, *y));
        }
        MathPathCommand::Close => {
            path.close();
        }
        MathPathCommand::Unknown => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph_values(
    canvas: &Canvas,
    font_id: &str,
    char_code: u32,
    glyph_code: u32,
    x: f32,
    y: f32,
    font_size: f32,
    color: MathColor,
    alpha: f32,
    fonts: &MathFontSet,
) {
    if alpha <= 0.001 || font_size <= 0.0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(color.to_color4f(alpha), None);

    let mut drew = false;
    if let Some(typeface) = fonts.typeface(font_id) {
        let mut glyph = GlyphId::default();
        let unichar = i32::try_from(glyph_code).unwrap_or(0xfffd);
        typeface.unichars_to_glyphs(&[unichar], std::slice::from_mut(&mut glyph));
        if glyph != GlyphId::default() {
            let font = Font::new(typeface.clone(), font_size);
            let mut buffer = [0u8; 4];
            if let Some(ch) = char::from_u32(glyph_code) {
                let text = ch.encode_utf8(&mut buffer);
                canvas.draw_str(text, Point::new(x, y), &font, &paint);
                drew = true;
            }
        }
    }
    if drew {
        return;
    }

    // CJK, emoji, and missing KaTeX glyphs use the platform fallback face.
    let font = Font::new(fonts.fallback.clone(), font_size);
    let mut buffer = [0u8; 4];
    if let Some(ch) = char::from_u32(char_code) {
        let text = ch.encode_utf8(&mut buffer);
        canvas.draw_str(text, Point::new(x, y), &font, &paint);
    }
}

fn draw_line_values(
    canvas: &Canvas,
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    dashed: bool,
    color: MathColor,
    alpha: f32,
) {
    if alpha <= 0.001 || width <= 0.0 || thickness <= 0.0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(color.to_color4f(alpha), None);
    if dashed {
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(thickness);
        if let Some(effect) = PathEffect::dash(&[thickness * 4.0, thickness * 4.0], 0.0) {
            paint.set_path_effect(effect);
        }
        let mut builder = PathBuilder::new();
        builder.move_to((x, y));
        builder.line_to((x + width, y));
        let path = builder.detach();
        canvas.draw_path(&path, &paint);
    } else {
        paint.set_style(PaintStyle::Fill);
        canvas.draw_rect(
            Rect::from_xywh(x, y - thickness * 0.5, width, thickness),
            &paint,
        );
    }
}

fn draw_rect_values(
    canvas: &Canvas,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: MathColor,
    alpha: f32,
) {
    if alpha <= 0.001 || width <= 0.0 || height <= 0.0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Fill);
    paint.set_color4f(color.to_color4f(alpha), None);
    canvas.draw_rect(Rect::from_xywh(x, y, width, height), &paint);
}

fn draw_path(
    canvas: &Canvas,
    path: &Path,
    fill: bool,
    color: MathColor,
    alpha: f32,
    unit_scale: f32,
) {
    if alpha <= 0.001 || path.is_empty() {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(color.to_color4f(alpha), None);
    if fill {
        paint.set_style(PaintStyle::Fill);
    } else {
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width((unit_scale * 0.04).max(0.75));
    }
    canvas.draw_path(path, &paint);
}

fn lerp<T>(from: T, to: T, t: T) -> T
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<Output = T>,
{
    from + (to - from) * t
}

/// Draw a stylized error card when the RaTeX plugin is absent or a formula is invalid.
fn render_fallback_card(canvas: &Canvas, formula: &str, rect: Rect, border_radius: f32) {
    let radius = border_radius.max(8.0);
    let draw_rect = Rect::from_xywh(
        rect.left(),
        rect.top(),
        rect.width().max(120.0),
        rect.height().max(40.0),
    );
    let rrect = skia_safe::RRect::new_rect_xy(draw_rect, radius, radius);

    let mut background = Paint::default();
    background.set_style(PaintStyle::Fill);
    background.set_color4f(Color4f::new(0.22, 0.08, 0.08, 0.92), None);
    canvas.draw_rrect(rrect, &background);

    let mut border = Paint::default();
    border.set_style(PaintStyle::Stroke);
    border.set_stroke_width(2.0);
    border.set_color4f(Color4f::new(0.92, 0.28, 0.28, 0.9), None);
    canvas.draw_rrect(rrect, &border);

    let font_size = 14.0f32;
    let mut text_paint = Paint::default();
    text_paint.set_color4f(Color4f::new(0.98, 0.85, 0.85, 1.0), None);
    text_paint.set_anti_alias(true);
    let mut font = Font::default();
    font.set_size(font_size);

    let preview: String = formula.chars().take(26).collect();
    let label = if formula.chars().count() > 30 {
        format!("⚠ RaTeX Math: {preview}...")
    } else {
        format!("⚠ RaTeX Math: {formula}")
    };
    let x = draw_rect.left() + 12.0;
    let y = draw_rect.top() + (draw_rect.height() + font_size * 0.7) / 2.0;
    let _guard = font_lock();
    canvas.draw_str(&label, Point::new(x, y), &font, &text_paint);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(x: f64, scale: f64, char_code: u32) -> MathDisplayItem {
        MathDisplayItem::GlyphPath {
            x,
            y: 1.0,
            scale,
            font: "Main-Regular".to_string(),
            char_code,
            glyph_code: Some(char_code),
            color: MathColor {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
        }
    }

    #[test]
    fn morph_plan_matches_same_size_glyphs_and_fraction_bars() {
        let from = MathDisplayList {
            width: 2.0,
            height: 1.0,
            depth: 0.2,
            items: vec![
                glyph(0.0, 1.0, b'a' as u32),
                glyph(0.5, 1.0, b'b' as u32),
                MathDisplayItem::Line {
                    x: 0.0,
                    y: 0.5,
                    width: 1.0,
                    thickness: 0.04,
                    color: MathColor {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    },
                    dashed: false,
                },
                glyph(0.0, 0.7, b'2' as u32),
            ],
        };
        let to = MathDisplayList {
            width: 4.0,
            height: 1.0,
            depth: 0.2,
            items: vec![
                glyph(1.0, 1.0, b'a' as u32),
                glyph(1.5, 1.0, b'b' as u32),
                MathDisplayItem::Line {
                    x: 0.0,
                    y: 0.5,
                    width: 3.0,
                    thickness: 0.06,
                    color: MathColor {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    },
                    dashed: false,
                },
                glyph(2.0, 1.0, b'2' as u32),
            ],
        };
        let plan = MorphPlan::build(&from, &to);
        assert!(plan.pairs.iter().any(|pair| matches!(
            pair,
            MorphPair::Glyph {
                from: 0,
                to: 0,
                fade_scale: false
            }
        )));
        assert!(plan
            .pairs
            .iter()
            .any(|pair| matches!(pair, MorphPair::Line { .. })));
        assert!(plan.pairs.iter().any(|pair| matches!(
            pair,
            MorphPair::Glyph {
                from: 3,
                to: 3,
                fade_scale: true
            }
        )));
    }

    #[test]
    fn morph_plan_matches_compatible_paths_past_inserted_path() {
        let two_seg = MathDisplayItem::Path {
            x: 0.0,
            y: 0.0,
            commands: vec![
                MathPathCommand::MoveTo { x: 0.0, y: 0.0 },
                MathPathCommand::LineTo { x: 1.0, y: 0.0 },
            ],
            fill: false,
            color: MathColor { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
        };
        let three_seg = MathDisplayItem::Path {
            x: 0.0,
            y: 0.0,
            commands: vec![
                MathPathCommand::MoveTo { x: 0.0, y: 0.0 },
                MathPathCommand::LineTo { x: 1.0, y: 0.0 },
                MathPathCommand::Close,
            ],
            fill: true,
            color: MathColor { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
        };
        let from = MathDisplayList {
            width: 2.0,
            height: 1.0,
            depth: 0.0,
            items: vec![two_seg.clone()],
        };
        let to = MathDisplayList {
            width: 2.0,
            height: 1.0,
            depth: 0.0,
            items: vec![three_seg, two_seg],
        };
        let plan = MorphPlan::build(&from, &to);
        assert!(plan.pairs.iter().any(|pair| matches!(
            pair,
            MorphPair::Path { from: 0, to: 1 }
        )));
    }

    #[test]
    fn math_cache_and_measure_remain_safe_without_plugin() {
        let node = ResolvedNode {
            id: Some("eq1".to_string()),
            tag: "math".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "math".to_string(),
                content: Some(r"\frac{a}{b}".to_string()),
                style: Some(j2v_types::style::Style {
                    font_size: Some(j2v_types::values::LengthPercentage::Points(32.0)),
                    ..Default::default()
                }),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let (width, height) = measure_math_node(&node);
        assert!(width > 0.0);
        assert!(height > 0.0);

        let cache = MathCache::new();
        let mut surface = skia_safe::surfaces::raster_n32_premul((400, 200)).expect("surface");
        render_math_node(
            surface.canvas(),
            &node,
            node.node.content.as_deref(),
            &node.node.attrs,
            node.node.style.as_ref(),
            Rect::from_wh(400.0, 200.0),
            0.0,
            &cache,
        );
    }

    #[test]
    fn content_rect_insets_borders_and_uses_inline_size_for_percent_padding() {
        let style = Style {
            border_width: Some(j2v_types::values::LengthPercentage::Points(10.0)),
            border_color: Some(j2v_types::values::Color::WHITE),
            padding_top: Some(j2v_types::values::LengthPercentage::Percent(0.1)),
            padding_right: Some(j2v_types::values::LengthPercentage::Points(20.0)),
            padding_bottom: Some(j2v_types::values::LengthPercentage::Percent(0.1)),
            padding_left: Some(j2v_types::values::LengthPercentage::Points(15.0)),
            ..Default::default()
        };
        // 400x200 box: 10% vertical padding resolves against 400 (inline size) = 40px.
        let rect = compute_content_rect(Rect::from_wh(400.0, 200.0), Some(&style));
        assert!((rect.left() - 25.0).abs() < 0.01);
        assert!((rect.top() - 50.0).abs() < 0.01);
        assert!((rect.right() - 370.0).abs() < 0.01);
        assert!((rect.bottom() - 150.0).abs() < 0.01);
    }

    #[test]
    fn envelope_cache_reuses_color_independent_dimensions() {
        let cache = MathCache::new();
        let formulas = ["x=1", "x=2"];
        for (formula, width, height) in [("x=1", 100.0, 40.0), ("x=2", 240.0, 80.0)] {
            cache.cache.lock().unwrap().insert(
                MathCacheKey {
                    formula: formula.to_string(),
                    font_size_bits: 32.0f32.to_bits(),
                    color_rgba: 0xffffffff,
                    display_mode: true,
                },
                Ok(Arc::new(CachedMath {
                    list: Arc::new(MathDisplayList {
                        width: (width / 32.0) as f64,
                        height: (height / 32.0) as f64,
                        depth: 0.0,
                        items: vec![glyph(0.0, 1.0, b'x' as u32)],
                    }),
                    width,
                    height,
                    unit_scale: 32.0,
                    picture: OnceLock::new(),
                })),
            );
        }

        assert_eq!(cache.envelope_size(&formulas, 32.0, true), (240.0, 80.0));
        // Mutating underlying formula cache proves subsequent lookups hit `envelopes` directly.
        cache.cache.lock().unwrap().clear();
        assert_eq!(cache.envelope_size(&formulas, 32.0, true), (240.0, 80.0));
    }
}
