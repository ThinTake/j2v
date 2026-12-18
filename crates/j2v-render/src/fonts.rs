use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use j2v_types::node::Node;
use j2v_types::project::{FontDefinition, Project};
use regex::Regex;
use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, FontMgr};

/// OS-default font cache directory: `dirs::cache_dir()/j2v/fonts` —
/// `%LOCALAPPDATA%\j2v\fonts` on Windows, `~/Library/Caches/j2v/fonts` on
/// macOS, `$XDG_CACHE_HOME/j2v/fonts` (or `~/.cache/j2v/fonts`) on Linux.
/// Falls back to `<temp>/j2v/fonts` when no OS cache dir can be determined.
/// Mirrors `j2v_audio::default_tts_cache_dir` so both caches resolve the
/// same way.
fn default_os_font_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .map(|d| d.join("j2v").join("fonts"))
        .unwrap_or_else(|| std::env::temp_dir().join("j2v").join("fonts"))
}

fn resolve_font_cache_dir_from(env_value: Option<&str>, os_default: &Path) -> PathBuf {
    match env_value.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => os_default.to_path_buf(),
    }
}

/// Resolves the default cross-platform disk cache directory for J2V fonts.
/// Priority:
/// 1. `J2V_FONT_CACHE_DIR` environment variable
/// 2. OS cache dir + `j2v/fonts` (see [`default_os_font_cache_dir`])
/// 3. Temporary directory fallback
pub fn default_font_cache_dir() -> PathBuf {
    let env_value = std::env::var("J2V_FONT_CACHE_DIR").ok();
    resolve_font_cache_dir_from(env_value.as_deref(), &default_os_font_cache_dir())
}

/// Identifies standard CSS generic font family names and system fallbacks that
/// should not be looked up on Google Fonts.
pub fn is_generic_or_system_font(family: &str) -> bool {
    let lower = family.trim().to_lowercase();
    matches!(
        lower.as_str(),
        ""
            | "sans-serif"
            | "serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "system-ui"
            | "ui-sans-serif"
            | "ui-serif"
            | "ui-monospace"
            | "google sans"
            | "noto sans mono"
            | "noto sans jp"
            | "noto sans kr"
            | "noto sans sc"
            | "noto sans tc"
            | "noto sans symbols"
            | "noto sans symbols 2"
            | "dejavu sans"
            | "liberation sans"
            | "noto color emoji"
            | "apple color emoji"
            | "segoe ui emoji"
    )
}

/// Extracts the primary family name from a CSS font-family string.
/// E.g. `'Playfair Display', serif` -> `Playfair Display`
/// E.g. `"Roboto", sans-serif` -> `Roboto`
pub fn extract_primary_font_family(font_family_str: &str) -> String {
    let first = font_family_str.split(',').next().unwrap_or(font_family_str);
    first.trim().trim_matches('\'').trim_matches('"').trim().to_string()
}

/// Represents an individual font face parsed from a Google Fonts CSS2 response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFontFace {
    pub family: String,
    pub style: String,
    pub weight: u16,
    pub url: String,
}

/// Parses `@font-face` definitions from Google Fonts CSS response.
pub fn parse_google_font_css(css: &str) -> Vec<ParsedFontFace> {
    let block_re = Regex::new(r"@font-face\s*\{([^}]+)\}").unwrap();
    let family_re = Regex::new(r#"font-family:\s*['"]?([^'";]+)['"]?"#).unwrap();
    let style_re = Regex::new(r#"font-style:\s*([a-zA-Z]+)"#).unwrap();
    let weight_re = Regex::new(r#"font-weight:\s*(\d+)"#).unwrap();
    let url_re = Regex::new(r#"src:[^;]*url\(['"]?(https?://[^'")\s]+)['"]?\)"#).unwrap();

    let mut faces = Vec::new();
    for block in block_re.captures_iter(css) {
        let content = &block[1];
        let family = family_re.captures(content).map(|c| c[1].trim().to_string());
        let style = style_re
            .captures(content)
            .map(|c| c[1].trim().to_string())
            .unwrap_or_else(|| "normal".to_string());
        let weight = weight_re
            .captures(content)
            .and_then(|c| c[1].parse::<u16>().ok())
            .unwrap_or(400);
        let url = url_re.captures(content).map(|c| c[1].trim().to_string());

        if let (Some(family), Some(url)) = (family, url) {
            faces.push(ParsedFontFace {
                family,
                style,
                weight,
                url,
            });
        }
    }
    faces
}

/// Disk cache manager for font binaries.
#[derive(Clone, Debug)]
pub struct FontCache {
    cache_dir: PathBuf,
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FontCache {
    pub fn new() -> Self {
        Self {
            cache_dir: default_font_cache_dir(),
        }
    }

    pub fn with_cache_dir(cache_dir: impl AsRef<Path>) -> Self {
        Self {
            cache_dir: cache_dir.as_ref().to_path_buf(),
        }
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn sanitize_family(family: &str) -> String {
        family
            .chars()
            .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>()
            .trim()
            .to_string()
    }

    /// Returns all valid cached `.ttf`/`.otf` files for a given font family.
    pub fn get_cached_family_files(&self, family: &str) -> Vec<PathBuf> {
        let clean = Self::sanitize_family(family);
        let dir = self.cache_dir.join(&clean);
        if !dir.is_dir() {
            return Vec::new();
        }

        let mut files = Vec::new();
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
                    if ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf") {
                        if let Ok(meta) = entry.metadata() {
                            if meta.len() > 1024 {
                                files.push(path);
                            }
                        }
                    }
                }
            }
        }
        files
    }

    /// Saves font binary bytes atomically using a temporary file.
    pub fn save_font_bytes(&self, family: &str, filename: &str, data: &[u8]) -> Result<PathBuf, String> {
        let clean = Self::sanitize_family(family);
        let dir = self.cache_dir.join(&clean);
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create font cache directory '{}': {}", dir.display(), e))?;

        let target_path = dir.join(filename);
        let tmp_path = dir.join(format!("{}.tmp", filename));

        fs::write(&tmp_path, data)
            .map_err(|e| format!("Failed to write font temp file '{}': {}", tmp_path.display(), e))?;

        fs::rename(&tmp_path, &target_path)
            .map_err(|e| format!("Failed to atomically rename font file to '{}': {}", target_path.display(), e))?;

        Ok(target_path)
    }

    /// Fetches a custom remote font URL and caches it permanently under `custom/<hash>.ttf`.
    pub fn get_or_download_custom_url(
        &self,
        url: &str,
        client: &reqwest::blocking::Client,
    ) -> Result<PathBuf, String> {
        let custom_dir = self.cache_dir.join("custom");
        fs::create_dir_all(&custom_dir)
            .map_err(|e| format!("Failed to create custom font cache dir: {}", e))?;

        let hash_name = format!("{:016x}.ttf", Self::hash_str(url));
        let target_path = custom_dir.join(&hash_name);

        if target_path.exists() {
            if let Ok(meta) = target_path.metadata() {
                if meta.len() > 1024 {
                    return Ok(target_path);
                }
            }
        }

        let bytes = client
            .get(url)
            .send()
            .map_err(|e| format!("Failed to fetch font URL '{}': {}", url, e))?
            .bytes()
            .map_err(|e| format!("Failed to read font response body: {}", e))?;

        let tmp_path = custom_dir.join(format!("{}.tmp", hash_name));
        fs::write(&tmp_path, &bytes)
            .map_err(|e| format!("Failed to write custom font file: {}", e))?;
        fs::rename(&tmp_path, &target_path)
            .map_err(|e| format!("Failed to rename custom font file: {}", e))?;

        Ok(target_path)
    }

    fn hash_str(s: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut hasher);
        hasher.finish()
    }
}

/// Dynamic downloader and loader for Google Fonts.
pub struct GoogleFontLoader {
    cache: FontCache,
    pub client: reqwest::blocking::Client,
}

impl GoogleFontLoader {
    pub fn new(cache: FontCache) -> Self {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(8))
            .user_agent("J2V-FontFetcher/1.0 (Skia Graphics Engine)")
            .build()
            .unwrap_or_default();

        Self { cache, client }
    }

    /// Fetches and registers a Google Font family into `FontRegistry`.
    /// First checks disk cache; if missing, downloads from Google Fonts CSS2 API.
    pub fn load_family(
        &self,
        family: &str,
        requested_weights: &[u16],
        font_registry: &mut FontRegistry,
    ) -> Result<(), String> {
        // 1. Check disk cache
        let cached_files = self.cache.get_cached_family_files(family);
        let mut cached_weights = HashSet::new();
        let mut loaded_count = 0;

        for path in &cached_files {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if let Some(w_str) = stem.rsplit('-').next() {
                    if let Ok(w) = w_str.parse::<u16>() {
                        cached_weights.insert(w);
                    }
                }
            }
            if let Ok(bytes) = fs::read(path) {
                if font_registry.load_font(family, &bytes).is_ok() {
                    loaded_count += 1;
                }
            }
        }

        let weights_needed: Vec<u16> = if requested_weights.is_empty() {
            vec![300, 400, 600, 700]
        } else {
            let mut w = requested_weights.to_vec();
            if !w.contains(&400) {
                w.push(400);
            }
            w.sort_unstable();
            w.dedup();
            w
        };

        let all_satisfied = !cached_files.is_empty()
            && loaded_count > 0
            && weights_needed.iter().all(|w| cached_weights.contains(w));

        if all_satisfied {
            font_registry.loaded_families.insert(family.to_string());
            println!(
                "[j2v-render] Loaded font '{}' from cache ({} face{})",
                family,
                loaded_count,
                if loaded_count == 1 { "" } else { "s" }
            );
            return Ok(());
        }

        let weights_to_fetch: Vec<u16> = weights_needed
            .into_iter()
            .filter(|w| !cached_weights.contains(w))
            .collect();

        if weights_to_fetch.is_empty() && loaded_count > 0 {
            font_registry.loaded_families.insert(family.to_string());
            return Ok(());
        }

        // 2. Fetch from Google Fonts CSS2 API
        let encoded_family = family.replace(' ', "+");
        let weights = if weights_to_fetch.is_empty() {
            vec![300, 400, 600, 700]
        } else {
            weights_to_fetch
        };

        // Attempt discrete weights query
        let weight_tuples: Vec<String> = weights
            .iter()
            .flat_map(|w| vec![format!("0,{}", w), format!("1,{}", w)])
            .collect();
        let query_url = format!(
            "https://fonts.googleapis.com/css2?family={}:ital,wght@{}&display=swap",
            encoded_family,
            weight_tuples.join(";")
        );

        let resp = self.client.get(&query_url).send();
        let css = match resp {
            Ok(res) if res.status().is_success() => res.text().map_err(|e| e.to_string())?,
            _ => {
                // Fallback to simple query without axis constraints (for single-weight/fixed-axis fonts)
                let fallback_url = format!(
                    "https://fonts.googleapis.com/css2?family={}&display=swap",
                    encoded_family
                );
                let fallback_resp = self
                    .client
                    .get(&fallback_url)
                    .send()
                    .map_err(|e| format!("Network error querying Google Fonts for '{}': {}", family, e))?;

                if !fallback_resp.status().is_success() {
                    return Err(format!(
                        "Google Font '{}' not found (HTTP {})",
                        family,
                        fallback_resp.status()
                    ));
                }
                fallback_resp.text().map_err(|e| e.to_string())?
            }
        };

        let faces = parse_google_font_css(&css);
        if faces.is_empty() {
            return Err(format!("No TrueType faces found in Google Fonts CSS for '{}'", family));
        }

        let mut saved_count = 0;
        for face in &faces {
            match self.client.get(&face.url).send() {
                Ok(res) if res.status().is_success() => {
                    if let Ok(bytes) = res.bytes() {
                        let filename = format!("{}-{}-{}.ttf", FontCache::sanitize_family(&face.family), face.style, face.weight);
                        if let Ok(_path) = self.cache.save_font_bytes(&face.family, &filename, &bytes) {
                            if font_registry.load_font(family, &bytes).is_ok() {
                                saved_count += 1;
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if saved_count > 0 || loaded_count > 0 {
            font_registry.loaded_families.insert(family.to_string());
            if saved_count > 0 {
                println!(
                    "[j2v-render] Downloaded Google Font '{}' -> {} ({} face{})",
                    family,
                    self.cache.cache_dir().display(),
                    saved_count,
                    if saved_count == 1 { "" } else { "s" }
                );
            }
            Ok(())
        } else {
            Err(format!("Failed to download any TTF font faces for '{}'", family))
        }
    }
}

/// Recursively scans a Project's fonts declaration and all scene nodes to collect
/// all required font families and their requested weights.
pub fn collect_project_fonts(
    project: &Project,
) -> HashMap<String, (Option<String>, Vec<u16>, Vec<String>)> {
    let mut map: HashMap<String, (Option<String>, Vec<u16>, Vec<String>)> = HashMap::new();

    // 1. From project.fonts
    for font_def in &project.fonts {
        match font_def {
            FontDefinition::Family(fam) => {
                let clean = extract_primary_font_family(fam);
                if !is_generic_or_system_font(&clean) {
                    map.entry(clean).or_insert((None, Vec::new(), Vec::new()));
                }
            }
            FontDefinition::Custom {
                family,
                src,
                weights,
                weight,
                styles,
                style,
            } => {
                let clean = extract_primary_font_family(family);
                let entry = map.entry(clean).or_insert((src.clone(), Vec::new(), Vec::new()));
                if let Some(src_val) = src {
                    entry.0 = Some(src_val.clone());
                }
                if let Some(w_list) = weights {
                    entry.1.extend(w_list);
                }
                if let Some(w) = weight {
                    entry.1.push(*w);
                }
                if let Some(s_list) = styles {
                    entry.2.extend(s_list.clone());
                }
                if let Some(s) = style {
                    entry.2.push(s.clone());
                }
            }
        }
    }

    // 2. From scene node styles
    for scene in &project.scenes {
        for node in &scene.nodes {
            scan_node_fonts(node, &mut map);
        }
    }

    // 3. From overlay node styles
    for node in &project.overlays {
        scan_node_fonts(node, &mut map);
    }

    map
}

fn scan_node_fonts(
    node: &Node,
    map: &mut HashMap<String, (Option<String>, Vec<u16>, Vec<String>)>,
) {
    if let Some(ref style) = node.style {
        if let Some(ref fam) = style.font_family {
            let clean = extract_primary_font_family(fam);
            if !is_generic_or_system_font(&clean) {
                let entry = map.entry(clean).or_insert((None, Vec::new(), Vec::new()));
                if let Some(w) = style.font_weight {
                    entry.1.push(w.to_u16());
                }
                if let Some(s) = style.font_style {
                    let s_str = match s {
                        j2v_types::style::FontStyle::Italic
                        | j2v_types::style::FontStyle::Oblique(_) => "italic",
                        j2v_types::style::FontStyle::Normal => "normal",
                    };
                    entry.2.push(s_str.to_string());
                }

                for anim in &node.animations {
                    for (prop, kf) in &anim.properties {
                        let clean_prop = prop
                            .strip_prefix("style.")
                            .unwrap_or(prop)
                            .to_lowercase()
                            .replace(['-', '_'], "");
                        if clean_prop == "fontweight" {
                            let from_w = kf.from.as_ref().and_then(parse_weight_num);
                            let to_w = parse_weight_num(&kf.to);
                            match (from_w, to_w) {
                                (Some(f), Some(t)) => {
                                    let (min_w, max_w) = (f.min(t), f.max(t));
                                    let start = ((min_w / 100) * 100).max(100);
                                    let end = (((max_w + 99) / 100) * 100).min(900);
                                    let mut w = start;
                                    while w <= end {
                                        entry.1.push(w);
                                        w += 100;
                                    }
                                }
                                (Some(w), None) | (None, Some(w)) => {
                                    entry.1.push(w);
                                }
                                _ => {}
                            }
                        } else if clean_prop == "fontstyle" {
                            let to_str = kf.to.as_str().unwrap_or("");
                            if to_str.eq_ignore_ascii_case("italic")
                                || to_str.eq_ignore_ascii_case("oblique")
                            {
                                entry.2.push("italic".to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    for child in &node.children {
        scan_node_fonts(child, map);
    }
}

fn parse_weight_num(val: &serde_json::Value) -> Option<u16> {
    match val {
        serde_json::Value::Number(n) => n.as_u64().map(|v| v as u16),
        serde_json::Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "bold" => Some(700),
            "normal" => Some(400),
            "bolder" => Some(900),
            "lighter" => Some(300),
            other => other.parse::<u16>().ok(),
        },
        _ => None,
    }
}

/// Registry managing Skia's FontCollection and registered TypefaceFontProvider.
#[derive(Clone)]
pub struct FontRegistry {
    pub collection: FontCollection,
    pub font_provider: TypefaceFontProvider,
    pub(crate) bundled_provider: Option<TypefaceFontProvider>,
    pub loaded_families: HashSet<String>,
    generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

/// A `FontRegistry` that can be shared by several render threads.
///
/// Skia's font collection and typeface provider are immutable once the
/// project fonts have been registered and are internally reference counted,
/// so a single registry can serve every worker. skia-safe does not mark
/// them `Send`/`Sync`, so this wrapper opts in.
pub struct SharedFontRegistry {
    inner: FontRegistry,
}

// SAFETY: the wrapped font manager is only mutated during project setup
// (single-threaded) and is read-only afterwards.
unsafe impl Send for SharedFontRegistry {}
// SAFETY: see above.
unsafe impl Sync for SharedFontRegistry {}

/// Serialises access to Skia's font system.
///
/// Shaping a paragraph asks the font manager for the matching typefaces,
/// and on Linux that ends up in fontconfig, which is not safe to use from
/// several threads at once: two concurrent lookups can corrupt the heap.
/// Every paragraph is therefore shaped while this lock is held.
///
/// The lock is only taken while a paragraph is *created*. Shaped
/// paragraphs are memoised in the paragraph cache, so a static text pays
/// the cost once; only text that changes every frame (typing effects)
/// shapes on every frame.
pub fn font_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl SharedFontRegistry {
    pub fn new(inner: FontRegistry) -> Self {
        SharedFontRegistry { inner }
    }

    pub fn inner(&self) -> &FontRegistry {
        &self.inner
    }
}

impl std::ops::Deref for SharedFontRegistry {
    type Target = FontRegistry;
    fn deref(&self) -> &FontRegistry {
        &self.inner
    }
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns `true` if `typeface` exposes a variable `wght` axis.
pub(crate) fn typeface_has_wght_axis(typeface: &skia_safe::Typeface) -> bool {
    let wght_tag = skia_safe::FourByteTag::from_chars('w', 'g', 'h', 't');
    typeface
        .variation_design_parameters()
        .is_some_and(|axes| axes.iter().any(|axis| axis.tag == wght_tag))
}

/// Registers `typeface` under `family_names` and, if it is a variable font
/// supporting the `wght` axis, registers cloned instances for standard and
/// explicitly requested weights so `TypefaceFontProvider` honors `fontWeight`.
pub(crate) fn register_typeface_with_variable_weights(
    provider: &mut TypefaceFontProvider,
    typeface: &skia_safe::Typeface,
    family_names: &[&str],
    requested_weights: &[u16],
) {
    for &name in family_names {
        provider.register_typeface(typeface.clone(), Some(name));
    }

    if !typeface_has_wght_axis(typeface) {
        return;
    }

    let mut candidate_weights: Vec<u16> = vec![100, 200, 300, 400, 500, 600, 700, 800, 900];
    candidate_weights.extend_from_slice(requested_weights);
    candidate_weights.sort_unstable();
    candidate_weights.dedup();

    let mut seen_weights = HashSet::new();
    seen_weights.insert(*typeface.font_style().weight());

    let wght_tag = skia_safe::FourByteTag::from_chars('w', 'g', 'h', 't');
    for w in candidate_weights {
        let coords = [skia_safe::font_arguments::variation_position::Coordinate {
            axis: wght_tag,
            value: w as f32,
        }];
        let args = skia_safe::FontArguments::new().set_variation_design_position(
            skia_safe::font_arguments::VariationPosition {
                coordinates: &coords,
            },
        );
        if let Some(cloned) = typeface.clone_with_arguments(&args) {
            let cloned_w = *cloned.font_style().weight();
            if seen_weights.insert(cloned_w) {
                for &name in family_names {
                    provider.register_typeface(cloned.clone(), Some(name));
                }
            }
        }
    }
}

impl FontRegistry {
    pub fn new() -> Self {
        let mut bundled_provider = TypefaceFontProvider::new();
        let bundled = crate::asset_fonts::load_bundled_font_assets(&mut bundled_provider);
        let loaded_families: HashSet<String> = bundled.into_iter().collect();

        // Keep project/custom fonts in a dedicated dynamic provider so Skia
        // resolves them ahead of bundled asset fonts regardless of load order.
        let font_provider = TypefaceFontProvider::new();
        let mut collection = FontCollection::new();
        collection.set_dynamic_font_manager(Some(font_provider.clone().into()));
        collection.set_asset_font_manager(Some(bundled_provider.clone().into()));
        collection.set_default_font_manager(FontMgr::default(), Some("Google Sans"));

        Self {
            collection,
            font_provider,
            bundled_provider: Some(bundled_provider),
            loaded_families,
            generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    pub fn from_collection(collection: FontCollection) -> Self {
        Self {
            collection,
            font_provider: TypefaceFontProvider::new(),
            bundled_provider: None,
            loaded_families: HashSet::new(),
            generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    /// Returns a cloned registry view sharing the same custom and bundled
    /// providers while substituting `collection` (used for variable-font
    /// variation shaping without losing fallback font layers).
    pub(crate) fn with_collection(&self, collection: FontCollection) -> Self {
        Self {
            collection,
            font_provider: self.font_provider.clone(),
            bundled_provider: self.bundled_provider.clone(),
            loaded_families: self.loaded_families.clone(),
            generation: std::sync::Arc::clone(&self.generation),
        }
    }

    /// Stable `(registry_ptr, generation)` pair used to key thread-local
    /// variation `FontCollection` caches per registry instance and version.
    pub(crate) fn identity_key(&self) -> (usize, u64) {
        (
            std::sync::Arc::as_ptr(&self.generation) as usize,
            self.generation(),
        )
    }

    /// Monotonically increasing generation number, incremented whenever fonts are loaded/registered.
    /// Used by layout caches to invalidate entries if fonts ever reload.
    pub fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Registers a typeface from raw OpenType/TrueType binary bytes.
    pub fn load_font(&mut self, family: &str, data: &[u8]) -> Result<(), String> {
        self.load_font_with_weights(family, data, &[])
    }

    /// Registers a typeface from raw OpenType/TrueType binary bytes, instantiating
    /// variable-font `wght` axes for `weights` (and standard weights 100..=900).
    pub fn load_font_with_weights(
        &mut self,
        family: &str,
        data: &[u8],
        weights: &[u16],
    ) -> Result<(), String> {
        let font_mgr = FontMgr::default();
        let skia_data = Data::new_copy(data);
        let typeface = font_mgr
            .new_from_data(skia_data, None)
            .ok_or_else(|| "Failed to parse typeface data".to_string())?;

        register_typeface_with_variable_weights(&mut self.font_provider, &typeface, &[family], weights);
        self.collection
            .set_dynamic_font_manager(Some(self.font_provider.clone().into()));
        self.collection.clear_caches();
        self.loaded_families.insert(family.to_string());
        self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        crate::svg::register_svg_font_data(data.to_vec());
        Ok(())
    }

    /// Loads and registers a font file from a local filesystem path.
    pub fn load_font_file(&mut self, family: &str, path: &Path) -> Result<(), String> {
        self.load_font_file_with_weights(family, path, &[])
    }

    /// Loads and registers a font file from a local filesystem path with explicit weight hints.
    pub fn load_font_file_with_weights(
        &mut self,
        family: &str,
        path: &Path,
        weights: &[u16],
    ) -> Result<(), String> {
        let bytes = fs::read(path)
            .map_err(|e| format!("Failed to read font file '{}': {}", path.display(), e))?;
        self.load_font_with_weights(family, &bytes, weights)
    }

    /// Preloads all fonts declared in `project.fonts` and used in scene node styles.
    /// Handles local files, remote URLs, and dynamic Google Fonts with disk caching.
    pub fn load_project_fonts(&mut self, project: &Project, base_dir: &Path) {
        let font_map = collect_project_fonts(project);
        if font_map.is_empty() {
            return;
        }

        let cache = FontCache::new();
        let loader = GoogleFontLoader::new(cache.clone());

        for (family, (src_opt, mut weights, _styles)) in font_map {
            if src_opt.is_none() && self.loaded_families.contains(&family) {
                continue;
            }

            if let Some(src) = src_opt {
                if src.starts_with("http://") || src.starts_with("https://") {
                    // Custom remote URL
                    match cache.get_or_download_custom_url(&src, &loader.client) {
                        Ok(path) => {
                            if let Err(e) = self.load_font_file_with_weights(&family, &path, &weights) {
                                eprintln!("[j2v-render] Failed to register custom font '{}': {}", family, e);
                            }
                        }
                        Err(e) => {
                            eprintln!("[j2v-render] Failed to download font '{}' from '{}': {}", family, src, e);
                        }
                    }
                } else {
                    // Local file relative to base_dir
                    let local_path = base_dir.join(&src);
                    let candidate = if local_path.exists() {
                        local_path
                    } else {
                        PathBuf::from(&src)
                    };

                    if candidate.exists() {
                        if let Err(e) = self.load_font_file_with_weights(&family, &candidate, &weights) {
                            eprintln!(
                                "[j2v-render] Failed to load local font '{}' from '{}': {}",
                                family,
                                candidate.display(),
                                e
                            );
                        }
                    } else {
                        eprintln!(
                            "[j2v-render] Local font file not found for '{}': {}",
                            family,
                            candidate.display()
                        );
                    }
                }
            } else {
                // Google Fonts family resolution
                weights.sort_unstable();
                weights.dedup();
                if let Err(e) = loader.load_family(&family, &weights, self) {
                    eprintln!("[j2v-render] Notice: {}", e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_cache_dir_env_override() {
        std::env::set_var("J2V_FONT_CACHE_DIR", "/tmp/j2v_test_cache");
        let dir = default_font_cache_dir();
        assert_eq!(dir, PathBuf::from("/tmp/j2v_test_cache"));
        std::env::remove_var("J2V_FONT_CACHE_DIR");
    }

    #[test]
    fn test_font_cache_dir_precedence_env_over_os_default() {
        let os_default = Path::new("/os/j2v/fonts");
        assert_eq!(
            resolve_font_cache_dir_from(Some("  /env/fonts  "), os_default),
            PathBuf::from("/env/fonts")
        );
        assert_eq!(
            resolve_font_cache_dir_from(None, os_default),
            PathBuf::from("/os/j2v/fonts")
        );
        // Blank env counts as unset.
        assert_eq!(
            resolve_font_cache_dir_from(Some("   "), os_default),
            PathBuf::from("/os/j2v/fonts")
        );
    }

    #[test]
    fn test_default_os_font_cache_dir_is_os_cache_subdir() {
        let dir = default_os_font_cache_dir();
        assert!(dir.ends_with("j2v/fonts"), "expected .../j2v/fonts, got {}", dir.display());
        assert!(dir.is_absolute(), "OS cache dir must be absolute: {}", dir.display());
    }

    #[test]
    fn test_is_generic_or_system_font() {
        assert!(is_generic_or_system_font("sans-serif"));
        assert!(is_generic_or_system_font("Monospace"));
        assert!(is_generic_or_system_font("DejaVu Sans"));
        assert!(!is_generic_or_system_font("Roboto"));
        assert!(!is_generic_or_system_font("Montserrat"));
        assert!(!is_generic_or_system_font("Press Start 2P"));
    }

    #[test]
    fn test_extract_primary_font_family() {
        assert_eq!(extract_primary_font_family("'Playfair Display', serif"), "Playfair Display");
        assert_eq!(extract_primary_font_family("\"Roboto\", sans-serif"), "Roboto");
        assert_eq!(extract_primary_font_family("JetBrains Mono"), "JetBrains Mono");
    }

    #[test]
    fn test_parse_google_font_css() {
        let sample_css = r#"
@font-face {
  font-family: 'Montserrat';
  font-style: italic;
  font-weight: 400;
  src: url(https://fonts.gstatic.com/s/montserrat/v31/JTUFjIg1_i6t8kCHKm459Wx7xQYXK0vOoz6jq6R9aX8.ttf) format('truetype');
}
@font-face {
  font-family: 'Montserrat';
  font-style: normal;
  font-weight: 700;
  src: url('https://fonts.gstatic.com/s/montserrat/v31/JTUHjIg1_i6t8kCHKm4532VJOt5-QNFgpCuM70w-.ttf') format('truetype');
}
"#;
        let faces = parse_google_font_css(sample_css);
        assert_eq!(faces.len(), 2);
        assert_eq!(faces[0].family, "Montserrat");
        assert_eq!(faces[0].style, "italic");
        assert_eq!(faces[0].weight, 400);
        assert_eq!(
            faces[0].url,
            "https://fonts.gstatic.com/s/montserrat/v31/JTUFjIg1_i6t8kCHKm459Wx7xQYXK0vOoz6jq6R9aX8.ttf"
        );
        assert_eq!(faces[1].family, "Montserrat");
        assert_eq!(faces[1].style, "normal");
        assert_eq!(faces[1].weight, 700);
        assert_eq!(
            faces[1].url,
            "https://fonts.gstatic.com/s/montserrat/v31/JTUHjIg1_i6t8kCHKm4532VJOt5-QNFgpCuM70w-.ttf"
        );
    }

    #[test]
    fn test_collect_project_fonts() {
        let proj = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![
                FontDefinition::Family("Roboto".to_string()),
                FontDefinition::Custom {
                    family: "MyBrand".to_string(),
                    src: Some("fonts/brand.ttf".to_string()),
                    weights: Some(vec![700]),
                    weight: None,
                    styles: None,
                    style: None,
                },
            ],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![j2v_types::scene::Scene {
                id: "s1".to_string(),
                duration: Some("3s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![Node {
                    tag: "h1".to_string(),
                    style: Some(j2v_types::style::Style {
                        font_family: Some("'Press Start 2P', cursive".to_string()),
                        font_weight: Some(j2v_types::style::FontWeight::Numeric(400)),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };

        let collected = collect_project_fonts(&proj);
        assert!(collected.contains_key("Roboto"));
        assert!(collected.contains_key("MyBrand"));
        assert!(collected.contains_key("Press Start 2P"));
        assert_eq!(collected.get("MyBrand").unwrap().0, Some("fonts/brand.ttf".to_string()));
    }

    #[test]
    fn test_google_font_download_and_disk_cache() {
        let test_cache_dir = std::env::temp_dir().join(format!("j2v_test_cache_{}", std::process::id()));
        let _ = fs::remove_dir_all(&test_cache_dir);

        let cache = FontCache::with_cache_dir(&test_cache_dir);
        let loader = GoogleFontLoader::new(cache.clone());
        let mut registry = FontRegistry::new();

        // 1. Download and cache "Press Start 2P"
        let res = loader.load_family("Press Start 2P", &[400], &mut registry);
        assert!(res.is_ok(), "Expected Google Font download to succeed: {:?}", res);
        assert!(registry.loaded_families.contains("Press Start 2P"));

        // Verify file is saved in cache dir
        let cached_files = cache.get_cached_family_files("Press Start 2P");
        assert!(!cached_files.is_empty(), "Expected cached files in {:?}", test_cache_dir);

        // 2. Load again into a fresh registry - should hit disk cache instantly
        let mut fresh_registry = FontRegistry::new();
        let res2 = loader.load_family("Press Start 2P", &[400], &mut fresh_registry);
        assert!(res2.is_ok(), "Expected disk cache hit to succeed");
        assert!(fresh_registry.loaded_families.contains("Press Start 2P"));

        let _ = fs::remove_dir_all(&test_cache_dir);
    }

    #[test]
    fn test_custom_variable_font_honors_font_weight() {
        let Some(fonts_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() else {
            return;
        };
        let ttf = fonts_dir.join("Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf");
        assert!(ttf.exists());

        let mut registry = FontRegistry::new();
        registry
            .load_font_file_with_weights("CustomGoogleSans", &ttf, &[400, 900])
            .expect("load custom variable font");

        let make_para = |weight: u16| {
            let params = crate::text::TextRenderParams {
                text: "Heavy Weight Sample",
                font_family: "CustomGoogleSans",
                font_size: 48.0,
                font_weight: weight,
                color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
                ..Default::default()
            };
            crate::text::create_rich_paragraph(&params, &registry, 800.0)
        };

        let regular = make_para(400);
        let heavy = make_para(900);

        let mut surf_reg = skia_safe::surfaces::raster_n32_premul((600, 120)).unwrap();
        regular.paragraph.paint(surf_reg.canvas(), (10.0, 10.0));
        let mut surf_heavy = skia_safe::surfaces::raster_n32_premul((600, 120)).unwrap();
        heavy.paragraph.paint(surf_heavy.canvas(), (10.0, 10.0));

        let ink = |s: &mut skia_safe::Surface| -> u64 {
            let px = s.peek_pixels().unwrap();
            let mut sum = 0u64;
            for y in 0..px.height() {
                for x in 0..px.width() {
                    sum += px.get_color((x, y)).a() as u64;
                }
            }
            sum
        };
        let reg_ink = ink(&mut surf_reg);
        let heavy_ink = ink(&mut surf_heavy);
        assert!(
            heavy_ink > reg_ink + (reg_ink / 10),
            "expected weight 900 to render noticeably heavier ink than 400 (reg={reg_ink}, heavy={heavy_ink})"
        );
    }

    #[test]
    fn test_project_custom_src_font_takes_precedence_over_bundled() {
        let Some(fonts_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() else {
            return;
        };
        let custom_ttf = fonts_dir.join("Noto_Sans_Mono/NotoSansMono-VariableFont_wdth,wght.ttf");
        assert!(custom_ttf.exists());

        let temp = tempfile::tempdir().expect("tempdir");
        let rel_src = "fonts/custom_override.ttf";
        let dest = temp.path().join(rel_src);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(&custom_ttf, &dest).unwrap();

        let mut registry = FontRegistry::new();
        let bundled_id = registry
            .collection
            .clone()
            .find_typefaces(&["Google Sans"], skia_safe::FontStyle::default())
            .into_iter()
            .next()
            .expect("bundled Google Sans present")
            .unique_id();

        let proj = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![FontDefinition::Custom {
                family: "Google Sans".to_string(),
                src: Some(rel_src.to_string()),
                weights: Some(vec![400, 700]),
                weight: None,
                styles: None,
                style: None,
            }],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };

        registry.load_project_fonts(&proj, temp.path());

        let resolved = registry
            .collection
            .clone()
            .find_typefaces(&["Google Sans"], skia_safe::FontStyle::default());
        let resolved_first = resolved.first().expect("resolved custom Google Sans");
        assert_ne!(
            resolved_first.unique_id(),
            bundled_id,
            "project custom src font must take precedence over bundled font for same family"
        );
        assert_eq!(resolved_first.family_name(), "Noto Sans Mono");
    }

    #[test]
    fn test_register_typeface_gates_variable_weight_cloning_on_wght_axis() {
        let Some(fonts_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() else {
            return;
        };
        let static_ttf = fonts_dir.join("Noto_Sans_Symbols_2/NotoSansSymbols2-Regular.ttf");
        let variable_ttf = fonts_dir.join("Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf");
        assert!(static_ttf.exists());
        assert!(variable_ttf.exists());

        let font_mgr = FontMgr::default();
        let static_tf = font_mgr
            .new_from_data(Data::from_filename(&static_ttf).unwrap(), None)
            .unwrap();
        let variable_tf = font_mgr
            .new_from_data(Data::from_filename(&variable_ttf).unwrap(), None)
            .unwrap();

        assert!(!typeface_has_wght_axis(&static_tf));
        assert!(typeface_has_wght_axis(&variable_tf));

        let mut provider = TypefaceFontProvider::new();
        register_typeface_with_variable_weights(&mut provider, &static_tf, &["StaticOnly"], &[700]);
        register_typeface_with_variable_weights(&mut provider, &variable_tf, &["VarFamily"], &[700]);

        let mut static_style_set = provider.match_family("StaticOnly");
        assert_eq!(
            static_style_set.count(),
            1,
            "static font without wght axis must not register cloned weight instances"
        );

        let mut var_style_set = provider.match_family("VarFamily");
        assert!(
            var_style_set.count() > 1,
            "variable font with wght axis should register multiple weight instances"
        );
    }
}

