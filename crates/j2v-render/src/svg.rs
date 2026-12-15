use j2v_types::data_uri;
use j2v_types::style::ObjectFit;
use skia_safe::{
    canvas::SaveLayerRec,
    gradient::{self, Colors, Gradient, Interpolation},
    surfaces, BlendMode, Canvas, Color4f, CubicResampler, Data, FilterMode, Image, Matrix,
    MipmapMode, Paint, PaintCap, PaintJoin, PaintStyle, Path as SkiaPath,
    PathBuilder as SkiaPathBuilder, PathEffect, PathFillType, PathOp, Point, Rect,
    SamplingOptions, TileMode,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Cache for parsed SVG document trees to avoid re-parsing on every frame.
///
/// Keys are stable (`src` string for files/URLs, caller key for inline
/// content) but every entry also stores a content hash and — for files — the
/// modification time. A lookup with a mismatched hash/mtime re-parses and
/// replaces the entry instead of returning stale pixels. This is what makes
/// per-frame `onFrame → #{attrs: #{src: "<svg…>"}}` rewrites correct.
///
/// Inline SVG strings are additionally content-addressed internally so two
/// different markups never collide, and the whole map is LRU-bounded
/// (`MAX_SVG_CACHE_ENTRIES`) so animated rewrites cannot grow memory
/// without bound. The param-driven path (`step`/`progress`/`draw`, see
/// [`SvgAnim`]) keeps a single entry and never re-parses.
#[derive(Clone)]
pub struct SvgCache {
    cache: Arc<Mutex<SvgCacheInner>>,
    base_dir: Option<PathBuf>,
}

#[derive(Default)]
struct SvgCacheInner {
    entries: HashMap<String, SvgCacheEntry>,
    order: VecDeque<String>,
    content: HashMap<u64, SvgContentEntry>,
    content_order: VecDeque<u64>,
}

struct SvgCacheEntry {
    compiled: Arc<crate::svg_smil::CompiledSvg>,
    content_hash: u64,
    file_mtime: Option<SystemTime>,
}

struct SvgContentEntry {
    tree: Arc<usvg::Tree>,
    content_hash: u64,
}

/// Upper bound for distinct SVG documents held in memory. Static projects
/// hold 1-3 entries; per-frame string rewrites churn through this cap
/// instead of growing forever (prefer param-driven [`SvgAnim`] animation,
/// which holds exactly one entry).
pub const MAX_SVG_CACHE_ENTRIES: usize = 32;

/// Upper bound for content-addressed icon markup (`<icon>` nodes).
/// Icon grids hold <100 distinct markups; 512 × ~20-60KB stays under ~30MB
/// worst case and never evicts the 32-entry text cache above.
pub const MAX_SVG_CONTENT_ENTRIES: usize = 512;

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

impl SvgCacheInner {
    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }

    fn insert_bounded(&mut self, key: String, entry: SvgCacheEntry) {
        if self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), entry);
            self.touch(&key);
            return;
        }
        while self.entries.len() >= MAX_SVG_CACHE_ENTRIES {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
        self.entries.insert(key.clone(), entry);
        self.order.push_back(key);
    }
}

impl Default for SvgCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SvgCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(SvgCacheInner::default())),
            base_dir: None,
        }
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            cache: Arc::new(Mutex::new(SvgCacheInner::default())),
            base_dir: Some(base_dir.as_ref().to_path_buf()),
        }
    }

    pub fn set_base_dir(&mut self, base_dir: impl AsRef<Path>) {
        self.base_dir = Some(base_dir.as_ref().to_path_buf());
    }

    /// Compile `svg_bytes` into a [`crate::svg_smil::CompiledSvg`] under `key`,
    /// invalidating when the content hash differs from the cached entry.
    pub fn get_or_parse_compiled(
        &self,
        key: &str,
        svg_bytes: &[u8],
    ) -> Result<Arc<crate::svg_smil::CompiledSvg>, String> {
        let content_hash = hash_bytes(svg_bytes);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            if let Some(entry) = inner.entries.get(key) {
                if entry.content_hash == content_hash {
                    let compiled = entry.compiled.clone();
                    inner.touch(key);
                    return Ok(compiled);
                }
            }
        }

        // Compile without holding the lock (XML parse + fontdb can take ms;
        // parallel render workers must not serialize on it).
        let compiled = Arc::new(crate::svg_smil::CompiledSvg::from_bytes(svg_bytes)?);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            inner.insert_bounded(
                key.to_string(),
                SvgCacheEntry {
                    compiled: compiled.clone(),
                    content_hash,
                    file_mtime: None,
                },
            );
        }
        Ok(compiled)
    }

    pub fn get_or_parse_str_compiled(
        &self,
        key: &str,
        svg_str: &str,
    ) -> Result<Arc<crate::svg_smil::CompiledSvg>, String> {
        self.get_or_parse_compiled(key, svg_str.as_bytes())
    }

    /// Parse `svg_bytes` under `key`, but invalidate when the content hash
    /// differs from the cached entry (fixes the stale-first-frame bug where
    /// a stable node `id` key returned outdated pixels after a per-frame
    /// `content`/`src` rewrite).
    pub fn get_or_parse(&self, key: &str, svg_bytes: &[u8]) -> Result<Arc<usvg::Tree>, String> {
        self.get_or_parse_compiled(key, svg_bytes)?
            .tree_at(0.0, false)
    }

    pub fn get_or_parse_str(&self, key: &str, svg_str: &str) -> Result<Arc<usvg::Tree>, String> {
        self.get_or_parse(key, svg_str.as_bytes())
    }

    /// Content-addressed parse cache for synthesized markup (`<icon>` nodes).
    /// Keyed by content hash only — no `format!` in the steady state, and the
    /// 32-entry text cache is never evicted by icon grids.
    pub fn get_or_parse_content(&self, svg_str: &str) -> Result<Arc<usvg::Tree>, String> {
        let bytes = svg_str.as_bytes();
        let content_hash = hash_bytes(bytes);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            if let Some(entry) = inner.content.get(&content_hash) {
                if entry.content_hash == content_hash {
                    let tree = entry.tree.clone();
                    if let Some(pos) = inner.content_order.iter().position(|k| *k == content_hash) {
                        inner.content_order.remove(pos);
                    }
                    inner.content_order.push_back(content_hash);
                    return Ok(tree);
                }
            }
        }
        let tree = parse_svg(bytes)?;
        let arc_tree = Arc::new(tree);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            if inner.content.contains_key(&content_hash) {
                inner.content.insert(
                    content_hash,
                    SvgContentEntry { tree: arc_tree.clone(), content_hash },
                );
            } else {
                while inner.content.len() >= MAX_SVG_CONTENT_ENTRIES {
                    if let Some(oldest) = inner.content_order.pop_front() {
                        inner.content.remove(&oldest);
                    } else {
                        break;
                    }
                }
                inner.content.insert(
                    content_hash,
                    SvgContentEntry { tree: arc_tree.clone(), content_hash },
                );
                inner.content_order.push_back(content_hash);
            }
        }
        Ok(arc_tree)
    }

    /// Number of distinct SVG documents currently cached (for tests/debug).
    pub fn len(&self) -> usize {
        self.cache.lock().map(|i| i.entries.len()).unwrap_or(0)
    }

    /// Number of content-addressed (icon) entries currently cached.
    pub fn content_len(&self) -> usize {
        self.cache.lock().map(|i| i.content.len()).unwrap_or(0)
    }

    pub fn get_or_load_compiled(
        &self,
        src: &str,
    ) -> Result<Arc<crate::svg_smil::CompiledSvg>, String> {
        let src = src.trim();
        let inline = src.trim_start_matches('\u{feff}').trim_start();

        // Inline markup and data URIs are content-addressed: identical
        // strings share one entry, differing per-frame rewrites get distinct
        // hash keys under the LRU cap instead of colliding on node id.
        if data_uri::is_data_uri(src) || inline.starts_with('<') {
            let bytes = if data_uri::is_data_uri(src) {
                data_uri::decode(src)
                    .map_err(|e| format!("Failed to decode SVG data URI: {}", e))?
            } else {
                inline.as_bytes().to_vec()
            };
            let content_hash = hash_bytes(&bytes);
            let key = format!("inline:{content_hash:016x}");
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                if let Some(entry) = inner.entries.get(&key) {
                    let compiled = entry.compiled.clone();
                    inner.touch(&key);
                    return Ok(compiled);
                }
            }
            let compiled = Arc::new(crate::svg_smil::CompiledSvg::from_bytes(&bytes)?);
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                inner.insert_bounded(
                    key,
                    SvgCacheEntry {
                        compiled: compiled.clone(),
                        content_hash,
                        file_mtime: None,
                    },
                );
            }
            return Ok(compiled);
        }

        if src.starts_with("http://") || src.starts_with("https://") {
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                if let Some(entry) = inner.entries.get(src) {
                    let compiled = entry.compiled.clone();
                    inner.touch(src);
                    return Ok(compiled);
                }
            }
            let client = reqwest::blocking::Client::builder()
                .user_agent("J2V-Engine/1.0 (https://thintake.in)")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| format!("Failed to create HTTP client: {}", e))?;
            let bytes = client
                .get(src)
                .send()
                .map_err(|e| format!("Failed to fetch SVG '{}': {}", src, e))?
                .error_for_status()
                .map_err(|e| format!("HTTP error fetching SVG '{}': {}", src, e))?
                .bytes()
                .map_err(|e| format!("Failed to read response body for SVG '{}': {}", src, e))?
                .to_vec();
            let content_hash = hash_bytes(&bytes);
            let compiled = Arc::new(crate::svg_smil::CompiledSvg::from_bytes(&bytes)?);
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                inner.insert_bounded(
                    src.to_string(),
                    SvgCacheEntry {
                        compiled: compiled.clone(),
                        content_hash,
                        file_mtime: None,
                    },
                );
            }
            return Ok(compiled);
        }

        // File path: validate freshness via mtime so edited assets during
        // long sessions don't render stale; unchanged files stay cached.
        let path = if let Some(ref base) = self.base_dir {
            let candidate = base.join(src);
            if candidate.exists() {
                candidate
            } else {
                PathBuf::from(src)
            }
        } else {
            PathBuf::from(src)
        };

        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            if let Some(entry) = inner.entries.get(src) {
                if entry.file_mtime == mtime && mtime.is_some() {
                    let compiled = entry.compiled.clone();
                    inner.touch(src);
                    return Ok(compiled);
                }
            }
        }
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed to read SVG file '{:?}': {}", path, e))?;
        let content_hash = hash_bytes(&bytes);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            // Same bytes under a new mtime (coarse clock) still hit.
            if let Some(entry) = inner.entries.get(src) {
                if entry.content_hash == content_hash {
                    let compiled = entry.compiled.clone();
                    inner.touch(src);
                    // Refresh stored mtime.
                    if let Some(e) = inner.entries.get_mut(src) {
                        e.file_mtime = mtime;
                    }
                    return Ok(compiled);
                }
            }
        }
        let compiled = Arc::new(crate::svg_smil::CompiledSvg::from_bytes(&bytes)?);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            inner.insert_bounded(
                src.to_string(),
                SvgCacheEntry {
                    compiled: compiled.clone(),
                    content_hash,
                    file_mtime: mtime,
                },
            );
        }
        Ok(compiled)
    }

    pub fn get_or_load(&self, src: &str) -> Result<Arc<usvg::Tree>, String> {
        self.get_or_load_compiled(src)?.tree_at(0.0, false)
    }
}

/// Detects SVG sources for `<img>`/`<image>` and `<svg>`:
///
/// - `data:` URIs with an `image/svg+xml` MIME type or a raw payload that starts
///   with `<`
/// - inline markup (`<svg`, `<?xml ...?><svg`, comments)
/// - paths/URLs whose extension is `.svg`, ignoring query strings/fragments and
///   letter case
pub fn is_svg_source(src: &str) -> bool {
    let src = src.trim();
    let src = src.strip_prefix('\u{feff}').unwrap_or(src).trim();
    if src.is_empty() {
        return false;
    }

    if data_uri::is_data_uri(src) {
        return match data_uri::DataUri::parse(src) {
            Ok(uri) => uri.mime_eq("image/svg+xml") || uri.payload.trim_start().starts_with('<'),
            Err(_) => false,
        };
    }

    if src.starts_with('<') {
        return true;
    }

    let cut = src.find(|c| c == '?' || c == '#').unwrap_or(src.len());
    src[..cut].to_ascii_lowercase().ends_with(".svg")
}

fn load_fonts_dir_recursive(db: &mut usvg::fontdb::Database, dir: &Path) {
    if !dir.is_dir() {
        return;
    }
    db.load_fonts_dir(dir);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                load_fonts_dir_recursive(db, &path);
            }
        }
    }
}

static SVG_FONTDB: std::sync::OnceLock<std::sync::RwLock<Arc<usvg::fontdb::Database>>> = std::sync::OnceLock::new();

fn init_svg_fontdb() -> std::sync::RwLock<Arc<usvg::fontdb::Database>> {
    let _guard = crate::fonts::font_lock();
    let mut db = usvg::fontdb::Database::new();
    db.load_system_fonts();
    let cache_dir = crate::fonts::default_font_cache_dir();
    if cache_dir.exists() {
        load_fonts_dir_recursive(&mut db, &cache_dir);
    }
    if let Some(bundled_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() {
        load_fonts_dir_recursive(&mut db, &bundled_dir);
    }

    if db
        .query(&usvg::fontdb::Query {
            families: &[usvg::fontdb::Family::Name("Google Sans")],
            ..Default::default()
        })
        .is_some()
    {
        db.set_sans_serif_family("Google Sans");
    } else if db
        .query(&usvg::fontdb::Query {
            families: &[usvg::fontdb::Family::Name("Inter")],
            ..Default::default()
        })
        .is_some()
    {
        db.set_sans_serif_family("Inter");
    } else {
        db.set_sans_serif_family("Arial");
    }

    db.set_serif_family("Georgia");
    if db
        .query(&usvg::fontdb::Query {
            families: &[usvg::fontdb::Family::Name("Noto Sans Mono")],
            ..Default::default()
        })
        .is_some()
    {
        db.set_monospace_family("Noto Sans Mono");
    } else if db
        .query(&usvg::fontdb::Query {
            families: &[usvg::fontdb::Family::Name("JetBrains Mono")],
            ..Default::default()
        })
        .is_some()
    {
        db.set_monospace_family("JetBrains Mono");
    } else {
        db.set_monospace_family("Consolas");
    }

    std::sync::RwLock::new(Arc::new(db))
}

pub fn shared_svg_fontdb() -> Arc<usvg::fontdb::Database> {
    let lock = SVG_FONTDB.get_or_init(init_svg_fontdb);
    lock.read().unwrap().clone()
}

pub fn register_svg_font_file(file: impl AsRef<Path>) {
    let lock = SVG_FONTDB.get_or_init(init_svg_fontdb);
    let _guard = crate::fonts::font_lock();
    if let Ok(mut write_guard) = lock.write() {
        let mut new_db = (**write_guard).clone();
        let _ = new_db.load_font_file(file);
        *write_guard = Arc::new(new_db);
    }
}

pub fn register_svg_font_data(data: Vec<u8>) {
    let lock = SVG_FONTDB.get_or_init(init_svg_fontdb);
    let _guard = crate::fonts::font_lock();
    if let Ok(mut write_guard) = lock.write() {
        let mut new_db = (**write_guard).clone();
        new_db.load_font_data(data);
        *write_guard = Arc::new(new_db);
    }
}

/// Parses raw SVG byte data into a normalized `usvg::Tree`.
pub fn parse_svg(svg_data: &[u8]) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.font_family = "sans-serif".to_string();
    opt.fontdb = shared_svg_fontdb();
    usvg::Tree::from_data(svg_data, &opt).map_err(|e| format!("Failed to parse SVG: {}", e))
}

/// Parses an SVG string into a normalized `usvg::Tree`.
pub fn parse_svg_str(svg_str: &str) -> Result<usvg::Tree, String> {
    parse_svg(svg_str.as_bytes())
}

/// Parses standalone preview SVG without allowing external local file reads.
///
/// Embedded data-URI assets still work. Arbitrary string `href` values are
/// ignored so untrusted inline SVG cannot pull server-side files into a PNG.
pub(crate) fn parse_svg_isolated(svg_data: &[u8]) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.font_family = "sans-serif".to_string();
    opt.fontdb = shared_svg_fontdb();
    opt.image_href_resolver = usvg::ImageHrefResolver {
        resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
        resolve_string: Box::new(|_, _| None),
    };
    usvg::Tree::from_data(svg_data, &opt).map_err(|e| format!("Failed to parse SVG: {}", e))
}

/// Injects CSS color into the root `<svg>` tag if `currentColor` is used,
/// allowing usvg to inherit the parent node's text color.
pub fn inject_current_color(svg_text: &str, color: &str) -> String {
    if !svg_text.contains("currentColor") {
        return svg_text.to_string();
    }
    if let Some(idx) = svg_text.find("<svg") {
        let after = idx + 4;
        let mut res = String::with_capacity(svg_text.len() + 48);
        res.push_str(&svg_text[..after]);
        res.push_str(&format!(" style=\"color: {};\" ", color));
        res.push_str(&svg_text[after..]);
        res
    } else {
        svg_text.to_string()
    }
}

/// Param-driven SVG animation state (single parse, zero string rebuilds).
///
/// Authors drive these via `attrs` (all bakeable through `onFrame`, so Rhai
/// only outputs numbers — never rebuilt SVG markup):
/// - `step`: integer count of visible top-level groups (`0` hides all).
/// - `progress`: `0..1` continuous reveal across top-level groups.
/// - `reveal`: `"cut"` (default) or `"fade"` (boundary group gets fractional opacity).
/// - `draw` / `drawProgress`: `0..1` stroke draw-on amount.
/// - `drawIds` / `drawId`: comma-separated ids (or JSON array) limiting draw-on
///   to matching `<g>`/`<path>` ids; empty = all stroked paths.
/// - `visibleIds`: explicit allowlist (comma-separated or array); overrides step/progress.
/// - `highlightIds` / `highlight`: ids to keep; everything else dims to `dimOpacity`.
/// - `dimOpacity`: dimmed opacity, default `0.25`.
///
/// Top-level = direct children of the SVG root in document order. Authors
/// building incremental diagrams should wrap each step in `<g id="step-N">`.
#[derive(Debug, Clone, Default)]
pub struct SvgAnim {
    pub step: Option<i64>,
    pub progress: Option<f32>,
    pub reveal_fade: bool,
    pub draw: Option<f32>,
    pub draw_ids: Vec<String>,
    pub visible_ids: Option<HashSet<String>>,
    pub highlight_ids: Option<HashSet<String>>,
    pub dim_opacity: f32,
}

impl SvgAnim {
    pub fn is_empty(&self) -> bool {
        self.step.is_none()
            && self.progress.is_none()
            && self.draw.is_none()
            && self.visible_ids.is_none()
            && self.highlight_ids.is_none()
    }

    /// Number of fully-visible top-level groups + fractional boundary opacity.
    fn visible_count(&self, total: usize) -> (usize, f32) {
        if let Some(ids) = self.visible_ids.as_ref() {
            let _ = ids;
            // Resolved per-child by id; count unused.
            return (total, 0.0);
        }
        if let Some(s) = self.step {
            return (s.clamp(0, total as i64) as usize, 0.0);
        }
        if let Some(p) = self.progress {
            let exact = (p.clamp(0.0, 1.0) as f64) * total as f64;
            let count = exact.floor() as usize;
            let frac = (exact - count as f64) as f32;
            return (count.min(total), frac);
        }
        (total, 0.0)
    }
}

fn anim_number(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse::<f64>().ok(),
        serde_json::Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn anim_id_set(v: &serde_json::Value) -> Option<HashSet<String>> {
    match v {
        serde_json::Value::Array(arr) => {
            let mut set = HashSet::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    let s = s.trim();
                    if !s.is_empty() {
                        set.insert(s.to_string());
                    }
                } else if let Some(n) = item.as_i64() {
                    set.insert(n.to_string());
                }
            }
            if set.is_empty() {
                None
            } else {
                Some(set)
            }
        }
        serde_json::Value::String(s) => {
            let set: HashSet<String> = s
                .split(|c| c == ',' || c == ' ' || c == '|')
                .map(|p| p.trim().trim_start_matches('#'))
                .filter(|p| !p.is_empty())
                .map(|p| p.to_string())
                .collect();
            if set.is_empty() {
                None
            } else {
                Some(set)
            }
        }
        _ => None,
    }
}

fn anim_id_list(v: &serde_json::Value) -> Vec<String> {
    match v {
        serde_json::Value::Array(arr) => arr
            .iter()
            .filter_map(|item| {
                if let Some(s) = item.as_str() {
                    let s = s.trim().trim_start_matches('#').trim();
                    if s.is_empty() {
                        None
                    } else {
                        Some(s.to_string())
                    }
                } else {
                    None
                }
            })
            .collect(),
        serde_json::Value::String(s) => s
            .split(|c| c == ',' || c == ' ' || c == '|')
            .map(|p| p.trim().trim_start_matches('#').trim().to_string())
            .filter(|p| !p.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Builds an [`SvgAnim`] from baked node attrs. Returns `None` for static
/// SVGs (zero render-path overhead).
pub fn parse_svg_anim(attrs: &HashMap<String, serde_json::Value>) -> Option<SvgAnim> {
    let has_anim_key = [
        "step",
        "progress",
        "draw",
        "drawProgress",
        "drawIds",
        "drawId",
        "visibleIds",
        "highlightIds",
        "highlight",
        "reveal",
    ]
    .iter()
    .any(|k| attrs.contains_key(*k));
    if !has_anim_key {
        return None;
    }
    let mut anim = SvgAnim {
        dim_opacity: 0.25,
        ..Default::default()
    };
    if let Some(v) = attrs.get("step").and_then(anim_number) {
        anim.step = Some(v.floor() as i64);
    }
    if let Some(v) = attrs.get("progress").and_then(anim_number) {
        anim.progress = Some(v as f32);
    }
    if let Some(v) = attrs.get("reveal").and_then(|v| v.as_str()) {
        anim.reveal_fade = v.trim().eq_ignore_ascii_case("fade");
    }
    if let Some(v) = attrs
        .get("draw")
        .and_then(anim_number)
        .or_else(|| attrs.get("drawProgress").and_then(anim_number))
    {
        anim.draw = Some(v.clamp(0.0, 1.0) as f32);
    }
    if let Some(v) = attrs.get("drawIds").or_else(|| attrs.get("drawId")) {
        anim.draw_ids = anim_id_list(v);
    }
    if let Some(set) = attrs.get("visibleIds").and_then(anim_id_set) {
        anim.visible_ids = Some(set);
    }
    if let Some(set) = attrs
        .get("highlightIds")
        .and_then(anim_id_set)
        .or_else(|| attrs.get("highlight").and_then(anim_id_set))
    {
        anim.highlight_ids = Some(set);
    }
    if let Some(v) = attrs.get("dimOpacity").and_then(anim_number) {
        anim.dim_opacity = v.clamp(0.0, 1.0) as f32;
    }
    if anim.is_empty() {
        return None;
    }
    Some(anim)
}

/// Resolves the effective SVG SMIL document timestamp (in seconds) from node `attrs`
/// and `local_time`.
///
/// - `attrs.smil == false` returns `None` (render static base document without SMIL overrides).
/// - `attrs.time` or `attrs.seek` (when finite) directly overrides calculated time.
/// - Otherwise computes `(local_time.max(0.0) * speed + timeOffset).max(0.0)`.
pub fn resolve_smil_time(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
) -> Option<f64> {
    let smil_enabled = match attrs.get("smil") {
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            !(trimmed.eq_ignore_ascii_case("false")
                || trimmed.eq_ignore_ascii_case("no")
                || trimmed == "0")
        }
        Some(serde_json::Value::Number(n)) => n.as_f64().is_none_or(|v| v != 0.0),
        _ => true,
    };
    if !smil_enabled {
        return None;
    }

    if let Some(explicit) = attrs
        .get("time")
        .and_then(anim_number)
        .filter(|v| v.is_finite())
        .or_else(|| {
            attrs
                .get("seek")
                .and_then(anim_number)
                .filter(|v| v.is_finite())
        })
    {
        return Some(explicit.max(0.0));
    }

    let speed = attrs
        .get("speed")
        .and_then(anim_number)
        .filter(|v| v.is_finite())
        .unwrap_or(1.0);
    let time_offset = attrs
        .get("timeOffset")
        .and_then(anim_number)
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let base_time = if local_time.is_finite() {
        local_time.max(0.0)
    } else {
        0.0
    };
    Some((base_time * speed + time_offset).max(0.0))
}

/// Attribute keys that animate SVG presentation without affecting layout.
/// `frame_baker` must NOT set `affects_layout` for these (keeps the Taffy
/// `SceneLayoutCache` hot during diagram builds).
pub fn is_paint_only_svg_anim_attr(key: &str) -> bool {
    matches!(
        key,
        "step"
            | "progress"
            | "reveal"
            | "draw"
            | "drawProgress"
            | "drawIds"
            | "drawId"
            | "visibleIds"
            | "highlightIds"
            | "highlight"
            | "dimOpacity"
            | "smil"
            | "speed"
            | "timeOffset"
            | "time"
            | "seek"
    )
}

fn node_subtree_has_id(node: &usvg::Node, ids: &HashSet<String>) -> bool {
    if ids.contains(node.id()) {
        return true;
    }
    match node {
        usvg::Node::Group(g) => g.children().iter().any(|c| node_subtree_has_id(c, ids)),
        _ => false,
    }
}

/// Directly renders a `usvg::Tree` vector scene onto a Skia `Canvas`.
///
/// This provides native vector rendering directly onto Skia surfaces with
/// infinite sharpness at any scale/3D transformation, zero intermediate pixmap
/// allocation, and direct GPU pipeline acceleration.
pub fn render_usvg_tree(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
) {
    render_usvg_tree_in_box(canvas, tree, dest_rect, object_fit, None);
}

/// Animated variant: `anim` filters top-level groups (`step`/`progress`/
/// `visibleIds`), dims non-highlighted groups, and applies stroke draw-on.
/// `None` renders the full static document (zero overhead).
pub fn render_usvg_tree_anim(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
    anim: Option<&SvgAnim>,
) {
    render_usvg_tree_in_box_anim(canvas, tree, dest_rect, object_fit, None, anim, None);
}

/// Renders a `usvg::Tree` inside `dest_rect`, honoring CSS `object-position`
/// exactly like the raster image path does.
///
/// `Contain` and `None` letterbox inside the box; `Cover` overflows and is
/// clipped to the box. `Fill` stretches to the full box and ignores position.
pub fn render_usvg_tree_in_box(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
    object_position: Option<&str>,
) {
    render_usvg_tree_in_box_anim(
        canvas,
        tree,
        dest_rect,
        object_fit,
        object_position,
        None,
        None,
    );
}

/// Animated variant of [`render_usvg_tree_in_box`] (see [`render_usvg_tree_anim`]),
/// optionally applying Tier-1 SMIL per-node runtime overrides (`smil_overrides`).
pub fn render_usvg_tree_in_box_anim(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
    object_position: Option<&str>,
    anim: Option<&SvgAnim>,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    let svg_w = tree.size().width();
    let svg_h = tree.size().height();

    if svg_w <= 0.0 || svg_h <= 0.0 || dest_rect.width() <= 0.0 || dest_rect.height() <= 0.0 {
        return;
    }

    let box_w = dest_rect.width();
    let box_h = dest_rect.height();
    let (pos_x, pos_y) = crate::image_node::parse_object_position(object_position);

    let (scale_x, scale_y, drawn_w, drawn_h, clip) = match object_fit {
        ObjectFit::Fill => (box_w / svg_w, box_h / svg_h, box_w, box_h, false),
        ObjectFit::Contain => {
            let scale = (box_w / svg_w).min(box_h / svg_h);
            (scale, scale, svg_w * scale, svg_h * scale, false)
        }
        ObjectFit::Cover => {
            let scale = (box_w / svg_w).max(box_h / svg_h);
            (scale, scale, svg_w * scale, svg_h * scale, true)
        }
        ObjectFit::None => (
            1.0,
            1.0,
            svg_w,
            svg_h,
            svg_w > box_w + 0.01 || svg_h > box_h + 0.01,
        ),
        ObjectFit::ScaleDown => {
            let scale = (box_w / svg_w).min(box_h / svg_h).min(1.0);
            (scale, scale, svg_w * scale, svg_h * scale, false)
        }
    };

    let offset_x = if matches!(object_fit, ObjectFit::Fill) {
        dest_rect.left()
    } else {
        dest_rect.left() + (box_w - drawn_w) * pos_x
    };
    let offset_y = if matches!(object_fit, ObjectFit::Fill) {
        dest_rect.top()
    } else {
        dest_rect.top() + (box_h - drawn_h) * pos_y
    };

    canvas.save();

    if clip {
        canvas.clip_rect(dest_rect, skia_safe::ClipOp::Intersect, true);
    }

    canvas.translate((offset_x, offset_y));
    canvas.scale((scale_x, scale_y));

    render_root_anim(canvas, tree.root(), anim, smil_overrides);

    canvas.restore();
}

fn render_root_anim(
    canvas: &Canvas,
    root: &usvg::Group,
    anim: Option<&SvgAnim>,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    let Some(anim) = anim else {
        render_group(canvas, root, None, false, 1.0, smil_overrides);
        return;
    };
    if anim.is_empty() {
        render_group(canvas, root, None, false, 1.0, smil_overrides);
        return;
    }

    let children = root.children();
    let total = children.len();
    if total == 0 {
        return;
    }

    // Explicit allowlist wins over step/progress counting. Empty-id nodes
    // cannot be addressed, so they stay visible.
    if let Some(ids) = anim.visible_ids.as_ref() {
        for child in children {
            if child.id().is_empty() || ids.contains(child.id()) {
                let dim = highlight_dim_for(child, anim);
                render_node_anim(canvas, child, anim, false, dim, smil_overrides);
            }
        }
        return;
    }

    let (count, frac) = anim.visible_count(total);
    let highlight = anim.highlight_ids.as_ref();
    for (idx, child) in children.iter().enumerate() {
        let dim = highlight
            .map(|ids| {
                if ids.contains(child.id()) || node_subtree_has_id(child, ids) {
                    1.0
                } else {
                    anim.dim_opacity
                }
            })
            .unwrap_or(1.0);
        if idx < count {
            render_node_anim(canvas, child, anim, false, dim, smil_overrides);
        } else if idx == count && anim.reveal_fade && frac > 0.001 && dim > 0.001 {
            render_node_anim(canvas, child, anim, false, dim * frac, smil_overrides);
        }
    }
}

fn highlight_dim_for(child: &usvg::Node, anim: &SvgAnim) -> f32 {
    match anim.highlight_ids.as_ref() {
        Some(ids) => {
            if child.id().is_empty() || ids.contains(child.id()) || node_subtree_has_id(child, ids)
            {
                1.0
            } else {
                anim.dim_opacity
            }
        }
        None => 1.0,
    }
}

fn render_node(
    canvas: &Canvas,
    node: &usvg::Node,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    match node {
        usvg::Node::Group(ref group) => {
            render_group(canvas, group, None, false, 1.0, smil_overrides)
        }
        usvg::Node::Path(ref path) => {
            render_path(canvas, path, None, false, 1.0, smil_overrides)
        }
        usvg::Node::Image(ref img) => render_image_node(canvas, img),
        usvg::Node::Text(ref text) => render_text_node(canvas, text),
    }
}

fn render_node_anim(
    canvas: &Canvas,
    node: &usvg::Node,
    anim: &SvgAnim,
    draw_scope: bool,
    opacity_mul: f32,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    match node {
        usvg::Node::Group(ref group) => {
            let child_draw_scope = draw_scope || anim.draw_ids.iter().any(|id| id == group.id());
            render_group(
                canvas,
                group,
                Some(anim),
                child_draw_scope,
                opacity_mul,
                smil_overrides,
            )
        }
        usvg::Node::Path(ref path) => render_path(
            canvas,
            path,
            Some(anim),
            draw_scope,
            opacity_mul,
            smil_overrides,
        ),
        usvg::Node::Image(ref img) => render_image_node(canvas, img),
        usvg::Node::Text(ref text) => render_text_node(canvas, text),
    }
}

pub(crate) fn to_skia_matrix(ts: usvg::Transform) -> Matrix {
    Matrix::new_all(ts.sx, ts.kx, ts.tx, ts.ky, ts.sy, ts.ty, 0.0, 0.0, 1.0)
}

pub(crate) fn usvg_path_to_skia(path: &usvg::Path) -> SkiaPath {
    let mut builder = SkiaPathBuilder::new();
    for seg in path.data().segments() {
        match seg {
            usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                builder.move_to((p.x, p.y));
            }
            usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                builder.line_to((p.x, p.y));
            }
            usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                builder.quad_to((p1.x, p1.y), (p2.x, p2.y));
            }
            usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                builder.cubic_to((p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
            }
            usvg::tiny_skia_path::PathSegment::Close => {
                builder.close();
            }
        }
    }
    builder.detach()
}

fn mask_chain_has_empty_root(mut mask: Option<&usvg::Mask>) -> bool {
    while let Some(m) = mask {
        if m.root().children().is_empty() {
            return true;
        }
        mask = m.mask();
    }
    false
}

fn group_has_nested_clip(group: &usvg::Group) -> bool {
    group.children().iter().any(|child| match child {
        usvg::Node::Group(g) => g.clip_path().is_some() || group_has_nested_clip(g),
        usvg::Node::Text(t) => group_has_nested_clip(t.flattened()),
        _ => false,
    })
}

fn clip_requires_layer(clip: &usvg::ClipPath) -> bool {
    if group_has_nested_clip(clip.root()) {
        return true;
    }
    clip.clip_path().is_some_and(clip_requires_layer)
}

fn render_group_children(
    canvas: &Canvas,
    group: &usvg::Group,
    anim: Option<&SvgAnim>,
    draw_scope: bool,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    for child in group.children() {
        match anim {
            Some(a) => {
                let child_draw_scope = draw_scope || a.draw_ids.iter().any(|id| id == group.id());
                // Nested highlight: dim only subtrees without any highlighted id.
                let child_mul = match a.highlight_ids.as_ref() {
                    Some(ids) => {
                        if node_subtree_has_id(child, ids) {
                            1.0
                        } else {
                            a.dim_opacity
                        }
                    }
                    None => 1.0,
                };
                render_node_anim(
                    canvas,
                    child,
                    a,
                    child_draw_scope,
                    child_mul,
                    smil_overrides,
                );
            }
            None => render_node(canvas, child, smil_overrides),
        }
    }
}

fn render_group(
    canvas: &Canvas,
    group: &usvg::Group,
    anim: Option<&SvgAnim>,
    draw_scope: bool,
    opacity_mul: f32,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    if mask_chain_has_empty_root(group.mask()) {
        return;
    }

    let ov = smil_overrides
        .and_then(|map| (!group.id().is_empty()).then(|| map.get(group.id())).flatten());
    if ov.is_some_and(crate::svg_smil::FastNodeOverride::is_hidden) {
        return;
    }

    canvas.save();

    // 1. Group Transform
    let base_matrix = to_skia_matrix(group.transform());
    let eff_matrix = match ov.and_then(|o| o.transform.as_ref()) {
        Some(tf) => tf.compose_group_matrix(&base_matrix),
        None => base_matrix,
    };
    if eff_matrix != *Matrix::i() {
        canvas.concat(&eff_matrix);
    }

    // 2. Determine isolation & compositing requirements.
    // SVG / resvg order: children -> filters -> clip_path -> mask -> opacity/blend_mode.
    let base_opacity = ov
        .and_then(|o| o.opacity)
        .unwrap_or_else(|| group.opacity().get());
    let opacity = (base_opacity * opacity_mul).clamp(0.0, 1.0);
    let blend_mode = convert_blend_mode(group.blend_mode());
    let has_mask = group.mask().is_some();
    let has_filters = !group.filters().is_empty();
    let clip = group.clip_path();
    let clip_after_layer = clip.is_some_and(|c| has_filters || clip_requires_layer(c));

    // Apply simple vector clip_path directly when no filters or nested clip layers are present.
    if let Some(c) = clip {
        if !clip_after_layer {
            apply_clip_path(canvas, c);
        }
    }

    let needs_outer_layer = opacity < 0.999
        || blend_mode != BlendMode::SrcOver
        || group.isolate()
        || has_mask
        || clip_after_layer;

    if needs_outer_layer {
        let mut layer_paint = Paint::default();
        layer_paint.set_alpha_f(opacity);
        layer_paint.set_blend_mode(blend_mode);
        let rec = SaveLayerRec::default().paint(&layer_paint);
        canvas.save_layer(&rec);
    }

    // 3. Filters (in group's local coordinates, before clip_path and mask)
    let compiled_filter = if has_filters {
        crate::svg_filter::build_image_filter(group.filters(), |c, g| {
            render_group(c, g, None, false, 1.0, None);
        })
    } else {
        None
    };

    if let Some(ref img_filter) = compiled_filter {
        let mut filter_paint = Paint::default();
        filter_paint.set_image_filter(img_filter.clone());
        let rec = SaveLayerRec::default().paint(&filter_paint);
        canvas.save_layer(&rec);
    }

    // 4. Render children in document order
    render_group_children(canvas, group, anim, draw_scope, smil_overrides);

    if compiled_filter.is_some() {
        canvas.restore();
    }

    // 5. Post-filter / complex clip_path via DstIn layer
    if clip_after_layer {
        if let Some(c) = clip {
            apply_clip_layer(canvas, c);
        }
    }

    // 6. Mask (luminance or alpha, including linked mask chains)
    if let Some(mask) = group.mask() {
        apply_mask(canvas, mask);
    }

    if needs_outer_layer {
        canvas.restore();
    }

    canvas.restore();
}

fn render_path(
    canvas: &Canvas,
    path: &usvg::Path,
    anim: Option<&SvgAnim>,
    draw_scope: bool,
    opacity_mul: f32,
    smil_overrides: Option<&HashMap<String, crate::svg_smil::FastNodeOverride>>,
) {
    let ov = smil_overrides
        .and_then(|map| (!path.id().is_empty()).then(|| map.get(path.id())).flatten());
    if ov.is_some_and(|o| o.displayed == Some(false)) {
        return;
    }
    let visible = ov
        .and_then(|o| o.visible)
        .unwrap_or_else(|| path.is_visible());
    if !visible {
        return;
    }

    let path_opacity = ov.and_then(|o| o.opacity);
    if path_opacity.is_some_and(|op| op <= 0.0) {
        return;
    }

    let mut skia_path = usvg_path_to_skia(path);
    let is_antialiased = path.rendering_mode().use_shape_antialiasing();

    // Stroke draw-on: reveal `draw` fraction of the path length via a dash
    // window. When a `drawIds` allowlist is present, only matching paths
    // (by own id or an ancestor group's id propagated as `draw_scope`)
    // animate; everything else renders normally.
    let draw_amount: Option<f32> = match anim.and_then(|a| a.draw) {
        Some(d) => {
            let applies = match anim {
                Some(a) if !a.draw_ids.is_empty() => {
                    draw_scope || a.draw_ids.iter().any(|id| id == path.id())
                }
                _ => true,
            };
            if applies {
                Some(d.clamp(0.0, 1.0))
            } else {
                None
            }
        }
        None => None,
    };

    let fill_override = ov.and_then(|o| o.fill.as_ref());
    let stroke_override = ov.and_then(|o| o.stroke.as_ref());
    let eff_stroke_width = path
        .stroke()
        .map(|s| ov.and_then(|o| o.stroke_width).unwrap_or_else(|| s.width().get()));
    let has_effective_fill = !matches!(fill_override, Some(crate::svg_smil::FastPaintOverride::None))
        && (path.fill().is_some() || fill_override.is_some())
        && {
            let b = path.data().bounds();
            b.width() != 0.0 && b.height() != 0.0
        };
    let has_effective_stroke = !matches!(
        stroke_override,
        Some(crate::svg_smil::FastPaintOverride::None)
    ) && path.stroke().is_some()
        && eff_stroke_width.is_some_and(|w| w.is_finite() && w > 0.0);

    let leaf_matrix = ov
        .and_then(|o| o.transform.as_ref())
        .map(crate::svg_smil::FastTransformOverride::compose_leaf_matrix)
        .filter(|m| *m != *Matrix::i());
    if let Some(ref m) = leaf_matrix {
        canvas.save();
        canvas.concat(m);
    }

    let (use_opacity_layer, leaf_opacity_mul) = match path_opacity {
        Some(op) if op < 0.999 && has_effective_fill && has_effective_stroke => {
            let mut layer_paint = Paint::default();
            layer_paint.set_alpha_f(op.clamp(0.0, 1.0));
            let rec = SaveLayerRec::default().paint(&layer_paint);
            canvas.save_layer(&rec);
            (true, opacity_mul)
        }
        Some(op) => (false, opacity_mul * op),
        None => (false, opacity_mul),
    };

    let draw_fill = |canvas: &Canvas, skia_path: &mut SkiaPath| {
        // Horizontal and vertical lines cannot be filled.
        let bounds = path.data().bounds();
        if bounds.width() == 0.0 || bounds.height() == 0.0 {
            return;
        }
        if matches!(
            fill_override,
            Some(crate::svg_smil::FastPaintOverride::None)
        ) {
            return;
        }
        if path.fill().is_none() && fill_override.is_none() {
            return;
        }
        // Fill-only shapes fade in with draw progress so draw-on does not
        // pop solid fills; stroked shapes keep their fill steady.
        let base_fill_opacity = ov
            .and_then(|o| o.fill_opacity)
            .unwrap_or_else(|| path.fill().map_or(1.0, |f| f.opacity().get()));
        let mut fill_opacity = base_fill_opacity * leaf_opacity_mul;
        if !has_effective_stroke {
            if let Some(d) = draw_amount {
                fill_opacity *= d;
                if fill_opacity < 0.003 {
                    return;
                }
            }
        }
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Fill);
        paint.set_anti_alias(is_antialiased);

        let rule = path.fill().map_or(usvg::FillRule::NonZero, |f| f.rule());
        match rule {
            usvg::FillRule::NonZero => {
                skia_path.set_fill_type(PathFillType::Winding);
            }
            usvg::FillRule::EvenOdd => {
                skia_path.set_fill_type(PathFillType::EvenOdd);
            }
        }

        let alpha = fill_opacity.clamp(0.0, 1.0);
        match fill_override {
            Some(crate::svg_smil::FastPaintOverride::Color(col)) => {
                paint.set_color4f(Color4f::new(col.r, col.g, col.b, alpha), None);
                canvas.draw_path(skia_path, &paint);
            }
            Some(crate::svg_smil::FastPaintOverride::None) => {}
            None => {
                if let Some(ref fill) = path.fill() {
                    apply_paint(canvas, &mut paint, fill.paint(), alpha);
                    canvas.draw_path(skia_path, &paint);
                }
            }
        }
    };

    let draw_stroke = |canvas: &Canvas, skia_path: &SkiaPath| {
        if let Some(ref stroke) = path.stroke() {
            if matches!(
                stroke_override,
                Some(crate::svg_smil::FastPaintOverride::None)
            ) {
                return;
            }
            let sw = ov
                .and_then(|o| o.stroke_width)
                .unwrap_or_else(|| stroke.width().get());
            if !sw.is_finite() || sw <= 0.0 {
                return;
            }
            if let Some(d) = draw_amount {
                if d <= 0.001 {
                    return;
                }
            }
            let mut paint = Paint::default();
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(sw);
            paint.set_stroke_miter(stroke.miterlimit().get());
            paint.set_anti_alias(is_antialiased);

            paint.set_stroke_cap(match stroke.linecap() {
                usvg::LineCap::Butt => PaintCap::Butt,
                usvg::LineCap::Round => PaintCap::Round,
                usvg::LineCap::Square => PaintCap::Square,
            });

            paint.set_stroke_join(match stroke.linejoin() {
                usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => PaintJoin::Miter,
                usvg::LineJoin::Round => PaintJoin::Round,
                usvg::LineJoin::Bevel => PaintJoin::Bevel,
            });

            if let Some(d) = draw_amount {
                if d < 0.999 {
                    let mut measure = skia_safe::PathMeasure::new(skia_path, false, None);
                    let len = measure.length().max(1.0);
                    let visible = (len * d).max(0.0);
                    let gap = (len - visible).max(1.0) + 10.0;
                    if let Some(pe) = PathEffect::dash(&[visible, gap], 0.0) {
                        paint.set_path_effect(pe);
                    }
                }
            } else if let Some(dashes) = stroke.dasharray() {
                let dashoffset = ov
                    .and_then(|o| o.stroke_dashoffset)
                    .unwrap_or_else(|| stroke.dashoffset());
                if let Some(pe) = PathEffect::dash(dashes, dashoffset) {
                    paint.set_path_effect(pe);
                }
            }

            let alpha = (ov
                .and_then(|o| o.stroke_opacity)
                .unwrap_or_else(|| stroke.opacity().get())
                * leaf_opacity_mul)
                .clamp(0.0, 1.0);
            match stroke_override {
                Some(crate::svg_smil::FastPaintOverride::Color(col)) => {
                    paint.set_color4f(Color4f::new(col.r, col.g, col.b, alpha), None);
                }
                _ => {
                    apply_paint(canvas, &mut paint, stroke.paint(), alpha);
                }
            }
            canvas.draw_path(skia_path, &paint);
        }
    };

    // Obey PaintOrder
    match path.paint_order() {
        usvg::PaintOrder::FillAndStroke => {
            draw_fill(canvas, &mut skia_path);
            draw_stroke(canvas, &skia_path);
        }
        usvg::PaintOrder::StrokeAndFill => {
            draw_stroke(canvas, &skia_path);
            draw_fill(canvas, &mut skia_path);
        }
    }

    if use_opacity_layer {
        canvas.restore();
    }
    if leaf_matrix.is_some() {
        canvas.restore();
    }
}

fn gradient_colors_and_mode(
    base: &usvg::BaseGradient,
    opacity: f32,
) -> (Vec<Color4f>, Vec<f32>, TileMode) {
    let colors: Vec<Color4f> = base
        .stops()
        .iter()
        .map(|s| {
            Color4f::new(
                s.color().red as f32 / 255.0,
                s.color().green as f32 / 255.0,
                s.color().blue as f32 / 255.0,
                s.opacity().get() * opacity,
            )
        })
        .collect();
    let positions: Vec<f32> = base.stops().iter().map(|s| s.offset().get()).collect();
    let tile_mode = match base.spread_method() {
        usvg::SpreadMethod::Pad => TileMode::Clamp,
        usvg::SpreadMethod::Reflect => TileMode::Mirror,
        usvg::SpreadMethod::Repeat => TileMode::Repeat,
    };
    (colors, positions, tile_mode)
}

fn matrix_scale(m: &Matrix) -> (f32, f32) {
    let sx = (m.scale_x() * m.scale_x() + m.skew_y() * m.skew_y()).sqrt();
    let sy = (m.skew_x() * m.skew_x() + m.scale_y() * m.scale_y()).sqrt();
    (sx, sy)
}

fn apply_paint(canvas: &Canvas, paint: &mut Paint, usvg_paint: &usvg::Paint, opacity: f32) {
    match usvg_paint {
        usvg::Paint::Color(c) => {
            let col = Color4f::new(
                c.red as f32 / 255.0,
                c.green as f32 / 255.0,
                c.blue as f32 / 255.0,
                opacity,
            );
            paint.set_color4f(col, None);
        }
        usvg::Paint::LinearGradient(ref lg) => {
            let pts = (Point::new(lg.x1(), lg.y1()), Point::new(lg.x2(), lg.y2()));
            let (colors, positions, tile_mode) = gradient_colors_and_mode(lg, opacity);
            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), tile_mode, None);
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let local_matrix = to_skia_matrix(lg.transform());
            let shader = gradient::shaders::linear_gradient(pts, &grad, Some(&local_matrix));
            paint.set_shader(shader);
        }
        usvg::Paint::RadialGradient(ref rg) => {
            let (colors, positions, tile_mode) = gradient_colors_and_mode(rg, opacity);
            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), tile_mode, None);
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let local_matrix = to_skia_matrix(rg.transform());
            let has_focal_offset = (rg.fx() - rg.cx()).abs() > 1e-5
                || (rg.fy() - rg.cy()).abs() > 1e-5
                || rg.fr().get() > 1e-5;
            let shader = if has_focal_offset {
                gradient::shaders::two_point_conical_gradient(
                    (Point::new(rg.fx(), rg.fy()), rg.fr().get()),
                    (Point::new(rg.cx(), rg.cy()), rg.r().get()),
                    &grad,
                    Some(&local_matrix),
                )
            } else {
                gradient::shaders::radial_gradient(
                    (Point::new(rg.cx(), rg.cy()), rg.r().get()),
                    &grad,
                    Some(&local_matrix),
                )
            };
            paint.set_shader(shader);
        }
        usvg::Paint::Pattern(ref patt) => {
            let rect = patt.rect();
            let patt_matrix = to_skia_matrix(patt.transform());
            let combined = Matrix::concat(&canvas.local_to_device_as_3x3(), &patt_matrix);
            let (raw_sx, raw_sy) = matrix_scale(&combined);
            let sx = if raw_sx.is_finite() && raw_sx > 0.0 { raw_sx } else { 1.0 };
            let sy = if raw_sy.is_finite() && raw_sy > 0.0 { raw_sy } else { 1.0 };

            const MAX_TILE_DIM: i32 = 4096;
            let tile_w = ((rect.width() * sx).round() as i32).clamp(1, MAX_TILE_DIM);
            let tile_h = ((rect.height() * sy).round() as i32).clamp(1, MAX_TILE_DIM);
            let eff_sx = tile_w as f32 / rect.width();
            let eff_sy = tile_h as f32 / rect.height();

            if let Some(mut tile_surface) = surfaces::raster_n32_premul((tile_w, tile_h)) {
                let tile_canvas = tile_surface.canvas();
                tile_canvas.clear(skia_safe::Color::TRANSPARENT);
                tile_canvas.scale((eff_sx, eff_sy));
                render_group(tile_canvas, patt.root(), None, false, 1.0, None);
                let tile_img = tile_surface.image_snapshot();

                let mut local_matrix = patt_matrix;
                local_matrix.pre_translate((rect.x(), rect.y()));
                local_matrix.pre_scale((1.0 / eff_sx, 1.0 / eff_sy), None);

                let sampling = SamplingOptions::from(CubicResampler::mitchell());
                if let Some(shader) =
                    tile_img.to_shader((TileMode::Repeat, TileMode::Repeat), sampling, Some(&local_matrix))
                {
                    paint.set_shader(shader);
                    paint.set_alpha_f(opacity);
                    return;
                }
            }
            paint.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.0), None);
        }
    }
}

fn collect_clip_paths_in_group(
    group: &usvg::Group,
    parent_ts: &Matrix,
    out: &mut Vec<SkiaPath>,
) {
    for child in group.children() {
        match child {
            usvg::Node::Path(ref path) => {
                if !path.is_visible() {
                    continue;
                }
                let mut skia_path = usvg_path_to_skia(path);
                if let Some(ref fill) = path.fill() {
                    skia_path.set_fill_type(match fill.rule() {
                        usvg::FillRule::NonZero => PathFillType::Winding,
                        usvg::FillRule::EvenOdd => PathFillType::EvenOdd,
                    });
                }
                if parent_ts != Matrix::i() {
                    skia_path = skia_path.with_transform(parent_ts);
                }
                out.push(skia_path);
            }
            usvg::Node::Text(ref text) => {
                collect_clip_paths_in_group(text.flattened(), parent_ts, out);
            }
            usvg::Node::Group(ref g) => {
                let child_ts = Matrix::concat(parent_ts, &to_skia_matrix(g.transform()));
                collect_clip_paths_in_group(g, &child_ts, out);
            }
            usvg::Node::Image(_) => {}
        }
    }
}

fn apply_clip_path(canvas: &Canvas, clip: &usvg::ClipPath) {
    if let Some(sub_clip) = clip.clip_path() {
        apply_clip_path(canvas, sub_clip);
    }

    let clip_ts = to_skia_matrix(clip.transform());
    let mut paths = Vec::new();
    collect_clip_paths_in_group(clip.root(), &clip_ts, &mut paths);

    let mut iter = paths.into_iter();
    let Some(mut combined) = iter.next() else {
        canvas.clip_rect(Rect::new_empty(), skia_safe::ClipOp::Intersect, true);
        return;
    };
    for p in iter {
        if let Some(unioned) = SkiaPath::op(&combined, &p, PathOp::Union) {
            combined = unioned;
        }
    }
    canvas.clip_path(&combined, skia_safe::ClipOp::Intersect, true);
}

fn draw_clip_mask_group(canvas: &Canvas, group: &usvg::Group) {
    for child in group.children() {
        match child {
            usvg::Node::Path(ref path) => {
                if !path.is_visible() {
                    continue;
                }
                let mut skia_path = usvg_path_to_skia(path);
                if let Some(ref fill) = path.fill() {
                    skia_path.set_fill_type(match fill.rule() {
                        usvg::FillRule::NonZero => PathFillType::Winding,
                        usvg::FillRule::EvenOdd => PathFillType::EvenOdd,
                    });
                }
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_anti_alias(path.rendering_mode().use_shape_antialiasing());
                paint.set_color(skia_safe::Color::BLACK);
                canvas.draw_path(&skia_path, &paint);
            }
            usvg::Node::Text(ref text) => {
                draw_clip_mask_group(canvas, text.flattened());
            }
            usvg::Node::Group(ref g) => {
                canvas.save();
                let ts = g.transform();
                if ts != usvg::Transform::identity() {
                    canvas.concat(&to_skia_matrix(ts));
                }
                if let Some(nested_clip) = g.clip_path() {
                    let rec = SaveLayerRec::default();
                    canvas.save_layer(&rec);
                    draw_clip_mask_group(canvas, g);
                    apply_clip_layer(canvas, nested_clip);
                    canvas.restore();
                } else {
                    draw_clip_mask_group(canvas, g);
                }
                canvas.restore();
            }
            usvg::Node::Image(_) => {}
        }
    }
}

fn apply_clip_layer(canvas: &Canvas, clip: &usvg::ClipPath) {
    if let Some(sub_clip) = clip.clip_path() {
        apply_clip_layer(canvas, sub_clip);
    }

    let mut mask_paint = Paint::default();
    mask_paint.set_blend_mode(BlendMode::DstIn);
    canvas.save_layer(&SaveLayerRec::default().paint(&mask_paint));
    canvas.save();
    let ts = clip.transform();
    if ts != usvg::Transform::identity() {
        canvas.concat(&to_skia_matrix(ts));
    }
    draw_clip_mask_group(canvas, clip.root());
    canvas.restore();
    canvas.restore();
}

fn apply_mask(canvas: &Canvas, mask: &usvg::Mask) {
    if mask.root().children().is_empty() {
        let mut clear_paint = Paint::default();
        clear_paint.set_blend_mode(BlendMode::Clear);
        canvas.draw_paint(&clear_paint);
        return;
    }

    if let Some(sub_mask) = mask.mask() {
        apply_mask(canvas, sub_mask);
    }

    let mut mask_layer_paint = Paint::default();
    mask_layer_paint.set_blend_mode(BlendMode::DstIn);
    if mask.kind() == usvg::MaskType::Luminance {
        mask_layer_paint.set_color_filter(skia_safe::luma_color_filter::new());
    }

    canvas.save_layer(&SaveLayerRec::default().paint(&mask_layer_paint));
    canvas.save();
    let mr = mask.rect();
    let clip_rect = Rect::from_xywh(mr.x(), mr.y(), mr.width(), mr.height());
    canvas.clip_rect(clip_rect, skia_safe::ClipOp::Intersect, true);
    render_group(canvas, mask.root(), None, false, 1.0, None);
    canvas.restore();
    canvas.restore();
}

fn render_image_node(canvas: &Canvas, img: &usvg::Image) {
    if !img.is_visible() {
        return;
    }
    match img.kind() {
        usvg::ImageKind::PNG(ref d)
        | usvg::ImageKind::JPEG(ref d)
        | usvg::ImageKind::GIF(ref d)
        | usvg::ImageKind::WEBP(ref d) => {
            if let Some(skia_img) = Image::from_encoded(Data::new_copy(d.as_slice())) {
                let dest = Rect::from_wh(img.size().width(), img.size().height());
                let sampling = match img.rendering_mode() {
                    usvg::ImageRendering::OptimizeSpeed
                    | usvg::ImageRendering::CrispEdges
                    | usvg::ImageRendering::Pixelated => SamplingOptions::from(FilterMode::Nearest),
                    usvg::ImageRendering::Smooth => {
                        SamplingOptions::new(FilterMode::Linear, MipmapMode::None)
                    }
                    usvg::ImageRendering::OptimizeQuality | usvg::ImageRendering::HighQuality => {
                        SamplingOptions::from(CubicResampler::mitchell())
                    }
                };
                canvas.draw_image_rect_with_sampling_options(
                    &skia_img,
                    None,
                    dest,
                    sampling,
                    &Paint::default(),
                );
            }
        }
        usvg::ImageKind::SVG(ref sub_tree) => {
            let dest = Rect::from_wh(img.size().width(), img.size().height());
            render_usvg_tree(canvas, sub_tree, dest, ObjectFit::Contain);
        }
    }
}

fn render_text_node(canvas: &Canvas, text: &usvg::Text) {
    render_group(canvas, text.flattened(), None, false, 1.0, None);
}

pub(crate) fn convert_blend_mode(bm: usvg::BlendMode) -> BlendMode {
    match bm {
        usvg::BlendMode::Normal => BlendMode::SrcOver,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Overlay => BlendMode::Overlay,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        usvg::BlendMode::ColorDodge => BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => BlendMode::HardLight,
        usvg::BlendMode::SoftLight => BlendMode::SoftLight,
        usvg::BlendMode::Difference => BlendMode::Difference,
        usvg::BlendMode::Exclusion => BlendMode::Exclusion,
        usvg::BlendMode::Hue => BlendMode::Hue,
        usvg::BlendMode::Saturation => BlendMode::Saturation,
        usvg::BlendMode::Color => BlendMode::Color,
        usvg::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn test_parse_and_render_basic_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">
            <rect x="10" y="10" width="180" height="180" rx="20" fill="#38bdf8" stroke="#0284c7" stroke-width="4"/>
            <circle cx="100" cy="100" r="50" fill="#f43f5e"/>
        </svg>"##;

        let tree = parse_svg_str(svg).expect("Failed to parse basic SVG");
        assert_eq!(tree.size().width(), 200.0);
        assert_eq!(tree.size().height(), 200.0);

        let mut surface = surfaces::raster_n32_premul((200, 200)).expect("surface");
        let dest = Rect::from_wh(200.0, 200.0);
        render_usvg_tree(surface.canvas(), &tree, dest, ObjectFit::Contain);
    }

    #[test]
    fn test_parse_and_render_gradient_and_dashes_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="150">
            <defs>
                <linearGradient id="grad1" x1="0%" y1="0%" x2="100%" y2="0%">
                    <stop offset="0%" stop-color="#4f46e5" stop-opacity="1"/>
                    <stop offset="100%" stop-color="#ec4899" stop-opacity="1"/>
                </linearGradient>
            </defs>
            <rect width="300" height="150" fill="url(#grad1)"/>
            <line x1="20" y1="75" x2="280" y2="75" stroke="#ffffff" stroke-width="6" stroke-dasharray="10 5" stroke-linecap="round"/>
        </svg>"##;

        let tree = parse_svg_str(svg).expect("Failed to parse gradient SVG");
        let mut surface = surfaces::raster_n32_premul((300, 150)).expect("surface");
        let dest = Rect::from_wh(300.0, 150.0);
        render_usvg_tree(surface.canvas(), &tree, dest, ObjectFit::Fill);
    }

    fn percent_encode(bytes: &[u8]) -> String {
        let mut out = String::new();
        for byte in bytes {
            out.push_str(&format!("%{:02X}", byte));
        }
        out
    }

    fn svg_rect() -> &'static str {
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>"##
    }

    #[test]
    fn test_svg_cache_accepts_data_uris() {
        use base64::Engine;

        let svg = svg_rect();
        let cache = SvgCache::new();

        let b64 = base64::engine::general_purpose::STANDARD.encode(svg);
        let tree = cache
            .get_or_load(&format!("data:image/svg+xml;base64,{}", b64))
            .expect("base64 SVG data URI");
        assert_eq!(tree.size().width(), 40.0);

        let encoded = percent_encode(svg.as_bytes());
        let tree = cache
            .get_or_load(&format!("data:image/svg+xml,{}", encoded))
            .expect("percent-encoded SVG data URI");
        assert_eq!(tree.size().height(), 40.0);

        let tree = cache
            .get_or_load(&format!("DATA:IMAGE/SVG+XML,{}", encoded))
            .expect("uppercase SVG data URI");
        assert_eq!(tree.size().width(), 40.0);
    }

    #[test]
    fn test_is_svg_source() {
        assert!(is_svg_source("icon.svg"));
        assert!(is_svg_source("ICON.SVG"));
        assert!(is_svg_source("icon.svg?v=1"));
        assert!(is_svg_source("icon.svg#frag"));
        assert!(is_svg_source("C:\\assets\\icon.SVG"));
        assert!(is_svg_source("<svg/>"));
        assert!(is_svg_source("<?xml version=\"1.0\"?><svg/>"));
        assert!(is_svg_source("data:image/svg+xml;base64,PHN2Zy8+"));
        assert!(is_svg_source("data:text/plain,<svg/>"));

        assert!(!is_svg_source("photo.png"));
        assert!(!is_svg_source("photo.svg.png"));
        assert!(!is_svg_source("data:text/plain,%3Csvg%2F%3E"));
        assert!(!is_svg_source(""));
        assert!(!is_svg_source("   "));
    }

    fn render_at_position(pos: &str, probe_x: i32) -> bool {
        let tree = parse_svg_str(svg_rect()).unwrap();
        let mut surface = surfaces::raster_n32_premul((200, 100)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree_in_box(
            surface.canvas(),
            &tree,
            Rect::from_wh(200.0, 100.0),
            ObjectFit::Contain,
            Some(pos),
        );
        let color = surface
            .peek_pixels()
            .expect("pixels")
            .get_color((probe_x, 50));
        color.a() > 0 && color.r() > 200
    }

    #[test]
    fn test_svg_object_position_offsets() {
        assert!(render_at_position("left center", 25));
        assert!(!render_at_position("left center", 125));

        assert!(render_at_position("center", 75));
        assert!(render_at_position("center", 125));
        assert!(!render_at_position("center", 25));

        assert!(render_at_position("right center", 125));
        assert!(!render_at_position("right center", 25));
    }

    #[test]
    fn test_svg_text_renders_with_system_fonts() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 80"><text x="100" y="50" text-anchor="middle" fill="#ff0000" font-family="sans-serif" font-size="36" font-weight="800">HELLO</text></svg>"##;
        let tree = parse_svg_str(svg).expect("parse SVG with <text>");
        let mut surface = surfaces::raster_n32_premul((200, 80)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree(
            surface.canvas(),
            &tree,
            Rect::from_wh(200.0, 80.0),
            ObjectFit::Contain,
        );
        let mut pixels = vec![0u8; 200 * 80 * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((200, 80), None);
        assert!(surface.read_pixels(&info, &mut pixels, 200 * 4, (0, 0)));
        let non_empty = pixels.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(
            non_empty > 40,
            "SVG <text> must render visible glyph pixels, got {}",
            non_empty
        );
    }

    fn two_step_svg() -> String {
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><g id="base"><rect x="5" y="5" width="80" height="80" fill="#38bdf8"/></g><g id="step-1"><rect x="115" y="5" width="80" height="80" fill="#f43f5e"/></g></svg>"##.to_string()
    }

    fn count_opaque(surface: &mut skia_safe::Surface) -> usize {
        let (w, h) = (surface.width() as usize, surface.height() as usize);
        let mut pixels = vec![0u8; w * h * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((w as i32, h as i32), None);
        assert!(surface.read_pixels(&info, &mut pixels, w * 4, (0, 0)));
        pixels.chunks_exact(4).filter(|px| px[3] > 20).count()
    }

    fn render_stepped(svg: &str, attrs_json: serde_json::Value) -> usize {
        let tree = parse_svg_str(svg).expect("parse stepped svg");
        let attrs: HashMap<String, serde_json::Value> = serde_json::from_value(attrs_json).unwrap();
        let anim = parse_svg_anim(&attrs);
        let mut surface = surfaces::raster_n32_premul((200, 100)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree_in_box_anim(
            surface.canvas(),
            &tree,
            Rect::from_wh(200.0, 100.0),
            ObjectFit::Contain,
            None,
            anim.as_ref(),
            None,
        );
        count_opaque(&mut surface)
    }

    #[test]
    fn test_svg_anim_step_reveal() {
        let svg = two_step_svg();
        let none = render_stepped(&svg, serde_json::json!({"step": 0}));
        let one = render_stepped(&svg, serde_json::json!({"step": 1}));
        let all = render_stepped(&svg, serde_json::json!({"step": 5}));
        assert!(none < 200, "step 0 must hide diagram groups, got {}", none);
        assert!(
            one > none,
            "step 1 must show more than step 0 ({} vs {})",
            one,
            none
        );
        assert!(
            all > one,
            "full steps must show both groups ({} vs {})",
            all,
            one
        );
    }

    #[test]
    fn test_svg_anim_progress_and_visible_ids() {
        let svg = two_step_svg();
        let start = render_stepped(&svg, serde_json::json!({"progress": 0.0}));
        let end = render_stepped(&svg, serde_json::json!({"progress": 1.0}));
        assert!(
            end > start,
            "progress 1 must exceed progress 0 ({} vs {})",
            end,
            start
        );

        let only_base = render_stepped(&svg, serde_json::json!({"visibleIds": "base"}));
        let only_step = render_stepped(&svg, serde_json::json!({"visibleIds": "step-1"}));
        let both = render_stepped(&svg, serde_json::json!({"visibleIds": "base, step-1"}));
        assert!(
            both > only_base && both > only_step,
            "allowlist of both must exceed either alone ({}, {}, {})",
            only_base,
            only_step,
            both
        );
    }

    #[test]
    fn test_svg_anim_draw_on() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 60"><path id="line" d="M5 30 L195 30" stroke="#38bdf8" stroke-width="8" stroke-linecap="round" fill="none"/></svg>"##;
        let hidden = render_stepped(svg, serde_json::json!({"draw": 0.0}));
        let partial = render_stepped(svg, serde_json::json!({"draw": 0.5}));
        let full = render_stepped(svg, serde_json::json!({"draw": 1.0}));
        assert!(hidden < 200, "draw 0 must hide the stroke, got {}", hidden);
        assert!(
            full > partial && partial >= hidden,
            "draw must grow monotonically ({} <= {} <= {})",
            hidden,
            partial,
            full
        );
    }

    #[test]
    fn test_svg_cache_hash_invalidation() {
        let cache = SvgCache::new();
        let red = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>"##;
        let blue = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#0000ff"/></svg>"##;
        // Same caller key, differing content → second lookup must re-parse,
        // not return stale red pixels.
        let first = cache.get_or_parse_str("anim-node", red).expect("red");
        let second = cache.get_or_parse_str("anim-node", blue).expect("blue");
        assert!(
            !Arc::ptr_eq(&first, &second),
            "hash mismatch must invalidate cache entry"
        );
        assert_eq!(cache.len(), 1, "replacement must not grow the cache");

        // Distinct per-frame inline strings stay bounded by the LRU cap.
        for i in 0..(MAX_SVG_CACHE_ENTRIES + 10) {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#{i:06x}"/></svg>"##
            );
            cache.get_or_load(&svg).expect("inline load");
        }
        assert!(
            cache.len() <= MAX_SVG_CACHE_ENTRIES,
            "LRU cap must bound animated rewrites, got {}",
            cache.len()
        );
    }

    #[test]
    fn test_svg_anim_attr_parsing() {
        let attrs: HashMap<String, serde_json::Value> = serde_json::from_value(serde_json::json!({
            "step": 2,
            "draw": 0.5,
            "drawIds": "line, path-main",
            "visibleIds": ["a", "b"],
            "highlightIds": "focus",
            "dimOpacity": 0.1,
            "reveal": "fade"
        }))
        .unwrap();
        let anim = parse_svg_anim(&attrs).expect("anim parses");
        assert_eq!(anim.step, Some(2));
        assert_eq!(anim.draw, Some(0.5));
        assert_eq!(
            anim.draw_ids,
            vec!["line".to_string(), "path-main".to_string()]
        );
        assert!(anim.visible_ids.unwrap().contains("a"));
        assert!(anim.reveal_fade);
        assert!((anim.dim_opacity - 0.1).abs() < 1e-6);
        assert!(is_paint_only_svg_anim_attr("step"));
        assert!(is_paint_only_svg_anim_attr("drawIds"));
        assert!(is_paint_only_svg_anim_attr("smil"));
        assert!(is_paint_only_svg_anim_attr("speed"));
        assert!(is_paint_only_svg_anim_attr("timeOffset"));
        assert!(is_paint_only_svg_anim_attr("time"));
        assert!(is_paint_only_svg_anim_attr("seek"));
        assert!(!is_paint_only_svg_anim_attr("src"));

        assert_eq!(resolve_smil_time(&attrs, 2.5), Some(2.5));
        let mut smil_attrs = HashMap::new();
        smil_attrs.insert("speed".into(), serde_json::json!(2.0));
        smil_attrs.insert("timeOffset".into(), serde_json::json!(0.5));
        assert_eq!(resolve_smil_time(&smil_attrs, 1.5), Some(3.5));
        smil_attrs.insert("seek".into(), serde_json::json!(1.25));
        assert_eq!(resolve_smil_time(&smil_attrs, 9.0), Some(1.25));
        smil_attrs.insert("time".into(), serde_json::json!(4.0));
        assert_eq!(resolve_smil_time(&smil_attrs, 9.0), Some(4.0));
        smil_attrs.insert("smil".into(), serde_json::json!(false));
        assert_eq!(resolve_smil_time(&smil_attrs, 9.0), None);
    }

    #[test]
    fn test_svg_current_color_injection() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><rect fill="currentColor"/></svg>"#;
        let injected = inject_current_color(svg, "#ff4f00");
        assert!(injected.contains("style=\"color: #ff4f00;\""));
        let tree = parse_svg_str(&injected);
        assert!(tree.is_ok(), "injected currentColor SVG must parse cleanly: {:?}", tree.err());
    }

    fn render_svg_to_surface(svg: &str, w: i32, h: i32) -> skia_safe::Surface {
        let tree = parse_svg_str(svg).expect("parse svg");
        let mut surface = surfaces::raster_n32_premul((w, h)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree(
            surface.canvas(),
            &tree,
            Rect::from_wh(w as f32, h as f32),
            ObjectFit::Contain,
        );
        surface
    }

    fn pixel_at(surface: &mut skia_safe::Surface, x: i32, y: i32) -> skia_safe::Color {
        surface.peek_pixels().expect("pixels").get_color((x, y))
    }

    #[test]
    fn test_svg_luminance_mask_cutout() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
            <defs>
                <mask id="m">
                    <rect x="0" y="0" width="200" height="200" fill="#FFFFFF" />
                    <rect x="60" y="60" width="80" height="80" fill="#000000" />
                </mask>
            </defs>
            <rect x="20" y="20" width="160" height="160" fill="#2DD4BF" mask="url(#m)" />
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 200, 200);
        let visible = pixel_at(&mut s, 30, 30);
        assert!(visible.a() > 240, "unmasked region must be opaque, got {:?}", visible);
        assert!(visible.g() > 180, "unmasked region must keep teal color, got {:?}", visible);
        let hole = pixel_at(&mut s, 100, 100);
        assert_eq!(hole.a(), 0, "black mask cutout must be transparent, got {:?}", hole);

        // Semi-transparent white in luminance mask must attenuate by opacity as well
        let half_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <defs><mask id="m"><rect width="100" height="100" fill="#ffffff" fill-opacity="0.5"/></mask></defs>
            <rect width="100" height="100" fill="#ff0000" mask="url(#m)"/>
        </svg>"##;
        let mut s2 = render_svg_to_surface(half_svg, 100, 100);
        let px = pixel_at(&mut s2, 50, 50);
        assert!((110..=145).contains(&px.a()), "50% opacity white luminance mask should yield ~128 alpha, got {:?}", px);
    }

    #[test]
    fn test_svg_twotap_cutout_gap() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
            <defs>
                <mask id="tt-cutout-light">
                    <rect x="0" y="0" width="512" height="512" fill="#FFFFFF" />
                    <rect x="160" y="64" width="288" height="288" rx="120" ry="120" fill="#000000" />
                </mask>
            </defs>
            <rect x="0" y="0" width="512" height="512" rx="112" ry="112" fill="#FFFFFF" />
            <rect x="88" y="184" width="240" height="240" rx="96" ry="96" fill="#0D9488" mask="url(#tt-cutout-light)" />
            <rect x="184" y="88" width="240" height="240" rx="96" ry="96" fill="#F97316" />
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 512, 512);
        // Point inside the ~24px cutout gap between teal rect and orange rect:
        // Teal rect covers [88..328, 184..424], mask cuts [160..448, 64..352] (rx=120),
        // Orange rect starts at x=184, y=88 (rx=96). At (172, 260), inside teal and mask cutout, outside orange:
        let gap = pixel_at(&mut s, 172, 260);
        assert!(gap.r() > 245 && gap.g() > 245 && gap.b() > 245, "cutout gap must show white background, got {:?}", gap);
        let teal = pixel_at(&mut s, 120, 360);
        assert!(teal.g() > 120 && teal.r() < 40, "bottom-left must remain teal, got {:?}", teal);
        let orange = pixel_at(&mut s, 320, 200);
        assert!(orange.r() > 230 && orange.b() < 40, "top-right must remain orange, got {:?}", orange);
    }

    #[test]
    fn test_svg_alpha_nested_and_empty_masks() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <defs>
                <mask id="inner" maskUnits="userSpaceOnUse" x="0" y="0" width="80" height="100">
                    <rect x="0" y="0" width="80" height="100" fill="#ffffff"/>
                </mask>
                <mask id="alpha_m" maskUnits="userSpaceOnUse" mask-type="alpha" mask="url(#inner)" x="10" y="10" width="80" height="80">
                    <rect x="10" y="10" width="80" height="80" fill="#000000"/>
                </mask>
                <mask id="empty_m"/>
            </defs>
            <rect width="100" height="100" fill="#ff0000" mask="url(#alpha_m)"/>
            <rect width="100" height="100" fill="#00ff00" mask="url(#empty_m)"/>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 100, 100);
        // Inside both alpha_m [10..90, 10..90] and inner [0..80, 0..100] -> red; empty_m draws nothing
        let inside = pixel_at(&mut s, 50, 50);
        assert!(inside.a() > 240 && inside.r() > 240 && inside.g() < 10, "expected red inside mask intersection, got {:?}", inside);
        // Outside inner (x=85 > 80) -> masked out
        let clipped_by_inner = pixel_at(&mut s, 85, 50);
        assert_eq!(clipped_by_inner.a(), 0, "expected transparent outside linked mask rect, got {:?}", clipped_by_inner);
        // Outside alpha_m (x=5 < 10) -> masked out
        let clipped_by_outer = pixel_at(&mut s, 5, 50);
        assert_eq!(clipped_by_outer.a(), 0, "expected transparent outside mask rect, got {:?}", clipped_by_outer);

        // Also test default maskUnits="objectBoundingBox" with percentages
        let obb_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <defs>
                <mask id="obb" x="20%" y="20%" width="60%" height="60%">
                    <rect x="0" y="0" width="100" height="100" fill="#ffffff"/>
                </mask>
            </defs>
            <rect x="0" y="0" width="100" height="100" fill="#0000ff" mask="url(#obb)"/>
        </svg>"##;
        let mut s_obb = render_svg_to_surface(obb_svg, 100, 100);
        assert!(pixel_at(&mut s_obb, 50, 50).b() > 240);
        assert_eq!(pixel_at(&mut s_obb, 10, 50).a(), 0);
    }

    #[test]
    fn test_svg_clip_path_union_transform_and_nested() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120">
            <defs>
                <clipPath id="two" transform="translate(10, 0)">
                    <rect x="0" y="10" width="30" height="30"/>
                    <rect x="50" y="10" width="30" height="30"/>
                </clipPath>
                <clipPath id="inner_c">
                    <rect x="0" y="0" width="100" height="30"/>
                </clipPath>
                <clipPath id="nested_c">
                    <g clip-path="url(#inner_c)">
                        <rect x="0" y="0" width="100" height="100"/>
                    </g>
                </clipPath>
            </defs>
            <g clip-path="url(#two)">
                <rect x="0" y="0" width="120" height="50" fill="#0000ff"/>
            </g>
            <g clip-path="url(#nested_c)">
                <rect x="0" y="60" width="100" height="50" fill="#00ff00"/>
            </g>
            <rect x="10" y="90" width="20" height="20" fill="#ff0000"/>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 120, 120);
        // Union of [10..40, 10..40] and [60..90, 10..40] after translate(10, 0)
        assert!(pixel_at(&mut s, 25, 25).b() > 240, "first clip rect must be visible");
        assert!(pixel_at(&mut s, 75, 25).b() > 240, "second clip rect must be unioned and visible");
        assert_eq!(pixel_at(&mut s, 45, 25).a(), 0, "gap between clip rects must be clipped out");
        assert_eq!(pixel_at(&mut s, 5, 25).a(), 0, "clip transform must shift clip to x>=10");
        // nested_c clips to y < 30, so green rect at y=60..110 is clipped out
        assert_eq!(pixel_at(&mut s, 50, 75).a(), 0, "nested clipPath inside clipPath must clip green rect");
        // Following red rect at (10, 90) must not have its CTM corrupted by earlier clipPath transform
        let red = pixel_at(&mut s, 20, 100);
        assert!(red.r() > 240 && red.a() > 240, "subsequent sibling must not inherit clipPath transform, got {:?}", red);
    }

    #[test]
    fn test_svg_gradients_object_bbox_and_focal() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
            <defs>
                <linearGradient id="lg" x1="0%" y1="0%" x2="100%" y2="0%">
                    <stop offset="0%" stop-color="#ff0000"/>
                    <stop offset="100%" stop-color="#0000ff"/>
                </linearGradient>
                <radialGradient id="rg" cx="50%" cy="50%" r="50%" fx="25%" fy="50%">
                    <stop offset="0%" stop-color="#ffffff"/>
                    <stop offset="100%" stop-color="#000000"/>
                </radialGradient>
            </defs>
            <rect x="40" y="10" width="120" height="60" fill="url(#lg)"/>
            <rect x="40" y="90" width="100" height="100" fill="url(#rg)"/>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 200, 200);
        let left = pixel_at(&mut s, 45, 40);
        let mid = pixel_at(&mut s, 100, 40);
        let right = pixel_at(&mut s, 155, 40);
        assert!(left.r() > 220 && left.b() < 30, "linearGradient left should be red, got {:?}", left);
        assert!(mid.r() > 90 && mid.b() > 90, "linearGradient mid should be purple, got {:?}", mid);
        assert!(right.b() > 220 && right.r() < 30, "linearGradient right should be blue, got {:?}", right);

        let focal = pixel_at(&mut s, 65, 140);
        let edge = pixel_at(&mut s, 138, 140);
        assert!(focal.r() > 230 && focal.g() > 230 && focal.b() > 230, "radialGradient focal point should be white, got {:?}", focal);
        assert!(edge.r() < 40 && edge.g() < 40 && edge.b() < 40, "radialGradient outer edge should be black, got {:?}", edge);
    }

    #[test]
    fn test_svg_pattern_fill() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80">
            <defs>
                <pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse">
                    <rect x="0" y="0" width="10" height="10" fill="#ff0000"/>
                    <rect x="10" y="10" width="10" height="10" fill="#0000ff"/>
                </pattern>
            </defs>
            <rect width="80" height="80" fill="url(#p)"/>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 80, 80);
        assert!(pixel_at(&mut s, 5, 5).r() > 240);
        assert!(pixel_at(&mut s, 25, 25).r() > 240);
        assert!(pixel_at(&mut s, 15, 15).b() > 240);
        assert!(pixel_at(&mut s, 35, 35).b() > 240);
        assert_eq!(pixel_at(&mut s, 15, 5).a(), 0);
    }

    #[test]
    fn test_svg_visibility_hidden_and_isolation() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <rect width="100" height="100" fill="#00ff00"/>
            <rect x="10" y="10" width="30" height="30" fill="#ff0000" visibility="hidden"/>
            <g style="isolation: isolate">
                <rect x="60" y="60" width="30" height="30" fill="#ffffff" style="mix-blend-mode: difference"/>
            </g>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 100, 100);
        let hidden = pixel_at(&mut s, 25, 25);
        assert!(hidden.g() > 240 && hidden.r() < 10, "visibility=hidden rect must not paint, got {:?}", hidden);
        // Isolated group composites white (difference against empty layer = white) via SrcOver onto green -> white
        let isolated = pixel_at(&mut s, 75, 75);
        assert!(isolated.r() > 240 && isolated.g() > 240 && isolated.b() > 240, "isolated group must not blend with backdrop, got {:?}", isolated);
    }

    #[test]
    fn test_svg_filters_blur_shadow_and_color_matrix() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120">
            <defs>
                <filter id="blur" x="-50%" y="-50%" width="200%" height="200%">
                    <feGaussianBlur stdDeviation="4"/>
                </filter>
                <filter id="shadow" x="-50%" y="-50%" width="200%" height="200%">
                    <feDropShadow dx="15" dy="15" stdDeviation="0" flood-color="#0000ff" flood-opacity="1"/>
                </filter>
                <filter id="invert">
                    <feColorMatrix type="matrix" values="-1 0 0 0 1  0 -1 0 0 1  0 0 -1 0 1  0 0 0 1 0"/>
                </filter>
            </defs>
            <rect x="20" y="20" width="40" height="40" fill="#ff0000" filter="url(#blur)"/>
            <rect x="80" y="20" width="40" height="40" fill="#00ff00" filter="url(#shadow)"/>
            <rect x="145" y="20" width="40" height="40" fill="#ff0000" filter="url(#invert)"/>
        </svg>"##;
        let mut s = render_svg_to_surface(svg, 200, 120);
        // Blur spreads outside the 20..60 rect
        let blur_halo = pixel_at(&mut s, 16, 40);
        assert!(blur_halo.a() > 10 && blur_halo.r() > 0, "feGaussianBlur must spread outside rect, got {:?}", blur_halo);
        // DropShadow shifted by (+15, +15) -> (80..120, 20..60) casts blue shadow at (128, 68)
        let shadow_px = pixel_at(&mut s, 128, 68);
        assert!(shadow_px.b() > 200 && shadow_px.g() < 30, "feDropShadow must render blue shadow, got {:?}", shadow_px);
        // ColorMatrix inverts red (#ff0000) to cyan (#00ffff)
        let inverted = pixel_at(&mut s, 165, 40);
        assert!(inverted.r() < 20 && inverted.g() > 230 && inverted.b() > 230, "feColorMatrix invert must produce cyan, got {:?}", inverted);
    }
}
