use j2v_types::data_uri;
use j2v_types::style::ObjectFit;
use skia_safe::{
    canvas::SaveLayerRec,
    gradient::{self, Colors, Gradient, Interpolation},
    BlendMode, Canvas, Color4f, Data, Image, Matrix, Paint, PaintCap, PaintJoin, PaintStyle,
    Path as SkiaPath, PathBuilder as SkiaPathBuilder, PathEffect, PathFillType, Point, Rect,
    TileMode,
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
    content: HashMap<u64, SvgCacheEntry>,
    content_order: VecDeque<u64>,
}

struct SvgCacheEntry {
    tree: Arc<usvg::Tree>,
    content_hash: u64,
    file_mtime: Option<SystemTime>,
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

    /// Parse `svg_bytes` under `key`, but invalidate when the content hash
    /// differs from the cached entry (fixes the stale-first-frame bug where
    /// a stable node `id` key returned outdated pixels after a per-frame
    /// `content`/`src` rewrite).
    pub fn get_or_parse(&self, key: &str, svg_bytes: &[u8]) -> Result<Arc<usvg::Tree>, String> {
        let content_hash = hash_bytes(svg_bytes);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            if let Some(entry) = inner.entries.get(key) {
                if entry.content_hash == content_hash {
                    let tree = entry.tree.clone();
                    inner.touch(key);
                    return Ok(tree);
                }
            }
        }

        // Parse without holding the lock (XML parse + fontdb can take ms;
        // parallel render workers must not serialize on it).
        let tree = parse_svg(svg_bytes)?;
        let arc_tree = Arc::new(tree);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            inner.insert_bounded(
                key.to_string(),
                SvgCacheEntry {
                    tree: arc_tree.clone(),
                    content_hash,
                    file_mtime: None,
                },
            );
        }
        Ok(arc_tree)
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
                    SvgCacheEntry { tree: arc_tree.clone(), content_hash, file_mtime: None },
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
                    SvgCacheEntry { tree: arc_tree.clone(), content_hash, file_mtime: None },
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

    pub fn get_or_load(&self, src: &str) -> Result<Arc<usvg::Tree>, String> {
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
                    let tree = entry.tree.clone();
                    inner.touch(&key);
                    return Ok(tree);
                }
            }
            let tree = Arc::new(parse_svg(&bytes)?);
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                inner.insert_bounded(
                    key,
                    SvgCacheEntry {
                        tree: tree.clone(),
                        content_hash,
                        file_mtime: None,
                    },
                );
            }
            return Ok(tree);
        }

        if src.starts_with("http://") || src.starts_with("https://") {
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                if let Some(entry) = inner.entries.get(src) {
                    let tree = entry.tree.clone();
                    inner.touch(src);
                    return Ok(tree);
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
            let tree = Arc::new(parse_svg(&bytes)?);
            {
                let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
                inner.insert_bounded(
                    src.to_string(),
                    SvgCacheEntry {
                        tree: tree.clone(),
                        content_hash,
                        file_mtime: None,
                    },
                );
            }
            return Ok(tree);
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
                    let tree = entry.tree.clone();
                    inner.touch(src);
                    return Ok(tree);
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
                    let tree = entry.tree.clone();
                    inner.touch(src);
                    // Refresh stored mtime.
                    if let Some(e) = inner.entries.get_mut(src) {
                        e.file_mtime = mtime;
                    }
                    return Ok(tree);
                }
            }
        }
        let tree = Arc::new(parse_svg(&bytes)?);
        {
            let mut inner = self.cache.lock().map_err(|e| e.to_string())?;
            inner.insert_bounded(
                src.to_string(),
                SvgCacheEntry {
                    tree: tree.clone(),
                    content_hash,
                    file_mtime: mtime,
                },
            );
        }
        Ok(tree)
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
    render_usvg_tree_in_box_anim(canvas, tree, dest_rect, object_fit, None, anim);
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
    render_usvg_tree_in_box_anim(canvas, tree, dest_rect, object_fit, object_position, None);
}

/// Animated variant of [`render_usvg_tree_in_box`] (see [`render_usvg_tree_anim`]).
pub fn render_usvg_tree_in_box_anim(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
    object_position: Option<&str>,
    anim: Option<&SvgAnim>,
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

    render_root_anim(canvas, tree.root(), anim);

    canvas.restore();
}

fn render_root_anim(canvas: &Canvas, root: &usvg::Group, anim: Option<&SvgAnim>) {
    let Some(anim) = anim else {
        render_group(canvas, root, None, false, 1.0);
        return;
    };
    if anim.is_empty() {
        render_group(canvas, root, None, false, 1.0);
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
                render_node_anim(canvas, child, anim, false, dim);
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
            render_node_anim(canvas, child, anim, false, dim);
        } else if idx == count && anim.reveal_fade && frac > 0.001 && dim > 0.001 {
            render_node_anim(canvas, child, anim, false, dim * frac);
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

fn render_node(canvas: &Canvas, node: &usvg::Node) {
    match node {
        usvg::Node::Group(ref group) => render_group(canvas, group, None, false, 1.0),
        usvg::Node::Path(ref path) => render_path(canvas, path, None, false, 1.0),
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
) {
    match node {
        usvg::Node::Group(ref group) => {
            let child_draw_scope = draw_scope || anim.draw_ids.iter().any(|id| id == group.id());
            render_group(canvas, group, Some(anim), child_draw_scope, opacity_mul)
        }
        usvg::Node::Path(ref path) => {
            render_path(canvas, path, Some(anim), draw_scope, opacity_mul)
        }
        usvg::Node::Image(ref img) => render_image_node(canvas, img),
        usvg::Node::Text(ref text) => render_text_node(canvas, text),
    }
}

fn render_group(
    canvas: &Canvas,
    group: &usvg::Group,
    anim: Option<&SvgAnim>,
    draw_scope: bool,
    opacity_mul: f32,
) {
    canvas.save();

    // 1. Group Transform
    let ts = group.transform();
    if ts != usvg::Transform::identity() {
        let matrix = Matrix::new_all(ts.sx, ts.kx, ts.tx, ts.ky, ts.sy, ts.ty, 0.0, 0.0, 1.0);
        canvas.concat(&matrix);
    }

    // 2. Clip Path
    if let Some(ref clip) = group.clip_path() {
        apply_clip_path(canvas, clip);
    }

    // 3. Opacity & Blend Mode Compositing Layer (multiplied by animation fade/dim)
    let opacity = group.opacity().get() * opacity_mul;
    let blend_mode = convert_blend_mode(group.blend_mode());
    let needs_layer = opacity < 0.999 || blend_mode != BlendMode::SrcOver;

    if needs_layer {
        let mut layer_paint = Paint::default();
        layer_paint.set_alpha_f(opacity.clamp(0.0, 1.0));
        layer_paint.set_blend_mode(blend_mode);
        let mut rec = SaveLayerRec::default();
        rec = rec.paint(&layer_paint);
        canvas.save_layer(&rec);
    }

    // 4. Render children in document order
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
                render_node_anim(canvas, child, a, child_draw_scope, child_mul);
            }
            None => render_node(canvas, child),
        }
    }

    if needs_layer {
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
) {
    let mut builder = SkiaPathBuilder::new();

    // Convert tiny_skia_path segments directly to Skia Path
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
    let mut skia_path = builder.detach();

    let is_antialiased = path.rendering_mode() != usvg::ShapeRendering::CrispEdges;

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

    let draw_fill = |canvas: &Canvas, skia_path: &mut SkiaPath| {
        if let Some(ref fill) = path.fill() {
            // Fill-only shapes fade in with draw progress so draw-on does not
            // pop solid fills; stroked shapes keep their fill steady.
            let mut fill_opacity = fill.opacity().get() * opacity_mul;
            if path.stroke().is_none() {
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

            match fill.rule() {
                usvg::FillRule::NonZero => {
                    skia_path.set_fill_type(PathFillType::Winding);
                }
                usvg::FillRule::EvenOdd => {
                    skia_path.set_fill_type(PathFillType::EvenOdd);
                }
            }

            apply_paint(&mut paint, fill.paint(), fill_opacity.clamp(0.0, 1.0));
            canvas.draw_path(skia_path, &paint);
        }
    };

    let draw_stroke = |canvas: &Canvas, skia_path: &SkiaPath| {
        if let Some(ref stroke) = path.stroke() {
            if let Some(d) = draw_amount {
                if d <= 0.001 {
                    return;
                }
            }
            let mut paint = Paint::default();
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(stroke.width().get());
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
                if let Some(pe) = PathEffect::dash(dashes, stroke.dashoffset()) {
                    paint.set_path_effect(pe);
                }
            }

            apply_paint(
                &mut paint,
                stroke.paint(),
                (stroke.opacity().get() * opacity_mul).clamp(0.0, 1.0),
            );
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
}

fn apply_paint(paint: &mut Paint, usvg_paint: &usvg::Paint, opacity: f32) {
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

            let colors: Vec<Color4f> = lg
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

            let positions: Vec<f32> = lg.stops().iter().map(|s| s.offset().get()).collect();

            let tile_mode = match lg.spread_method() {
                usvg::SpreadMethod::Pad => TileMode::Clamp,
                usvg::SpreadMethod::Reflect => TileMode::Mirror,
                usvg::SpreadMethod::Repeat => TileMode::Repeat,
            };

            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), tile_mode, None);
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let shader = gradient::shaders::linear_gradient(pts, &grad, None);
            paint.set_shader(shader);
        }
        usvg::Paint::RadialGradient(ref rg) => {
            let center = Point::new(rg.cx(), rg.cy());
            let radius = rg.r().get();

            let colors: Vec<Color4f> = rg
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

            let positions: Vec<f32> = rg.stops().iter().map(|s| s.offset().get()).collect();

            let tile_mode = match rg.spread_method() {
                usvg::SpreadMethod::Pad => TileMode::Clamp,
                usvg::SpreadMethod::Reflect => TileMode::Mirror,
                usvg::SpreadMethod::Repeat => TileMode::Repeat,
            };

            let colors_spec = Colors::new(&colors, Some(positions.as_slice()), tile_mode, None);
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let shader = gradient::shaders::radial_gradient((center, radius), &grad, None);
            paint.set_shader(shader);
        }
        usvg::Paint::Pattern(_) => {
            // Fallback for pattern fill
            paint.set_color4f(Color4f::new(0.5, 0.5, 0.5, opacity), None);
        }
    }
}

fn apply_clip_path(canvas: &Canvas, clip: &usvg::ClipPath) {
    let ts = clip.transform();
    if ts != usvg::Transform::identity() {
        let matrix = Matrix::new_all(ts.sx, ts.kx, ts.tx, ts.ky, ts.sy, ts.ty, 0.0, 0.0, 1.0);
        canvas.concat(&matrix);
    }

    for child in clip.root().children() {
        if let usvg::Node::Path(ref path) = child {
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
            let skia_path = builder.detach();
            canvas.clip_path(&skia_path, skia_safe::ClipOp::Intersect, true);
        }
    }
}

fn render_image_node(canvas: &Canvas, img: &usvg::Image) {
    match img.kind() {
        usvg::ImageKind::PNG(ref d)
        | usvg::ImageKind::JPEG(ref d)
        | usvg::ImageKind::GIF(ref d)
        | usvg::ImageKind::WEBP(ref d) => {
            if let Some(skia_img) = Image::from_encoded(Data::new_copy(d.as_slice())) {
                let dest = Rect::from_wh(img.size().width(), img.size().height());
                canvas.draw_image_rect(&skia_img, None, dest, &Paint::default());
            }
        }
        usvg::ImageKind::SVG(ref sub_tree) => {
            let dest = Rect::from_wh(img.size().width(), img.size().height());
            render_usvg_tree(canvas, sub_tree, dest, ObjectFit::Contain);
        }
    }
}

fn render_text_node(canvas: &Canvas, text: &usvg::Text) {
    render_group(canvas, text.flattened(), None, false, 1.0);
}

fn convert_blend_mode(bm: usvg::BlendMode) -> BlendMode {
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
        assert!(!is_paint_only_svg_anim_attr("src"));
    }

    #[test]
    fn test_svg_current_color_injection() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><rect fill="currentColor"/></svg>"#;
        let injected = inject_current_color(svg, "#ff4f00");
        assert!(injected.contains("style=\"color: #ff4f00;\""));
        let tree = parse_svg_str(&injected);
        assert!(tree.is_ok(), "injected currentColor SVG must parse cleanly: {:?}", tree.err());
    }
}
