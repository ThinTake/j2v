//! Agent asset tooling: `j2v assets <fetch-photo|preview-voice|music>`.
///!
///! Three additive helpers that remove the most-faked steps in agent videos:
///! 1. `fetch-photo` — licensed real-world photos (Wikimedia Commons, WP
///!    fallback) with size/decode verification + paste-ready `img` snippet.
///! 2. `preview-voice` — short TTS sample through the exact render routing,
///!    warming the shared TTS disk cache so the next render reuses it.
///! 3. `music` — bundled royalty-free loopable beds (procedural, generated in
///!    `gen_music_beds.py`) copied to the project with genre mix levels.

use clap::Subcommand;
use std::path::{Path, PathBuf};

/// Maximum preview-voice characters: keeps local + remote synthesis fast.
pub const PREVIEW_TEXT_CAP: usize = 200;
/// Minimum accepted photo payload: matches the SKILL.md image policy.
pub const MIN_PHOTO_BYTES: usize = 5 * 1024;
/// Wikimedia requires a descriptive User-Agent on API traffic.
const WIKIMEDIA_UA: &str = "J2V/0.1 (agent asset fetch; https://github.com/j2v)";
/// Bed length in seconds (all bundled beds are 8s mono 44.1k loops).
pub const BED_DURATION_SECS: f64 = 8.0;

#[derive(Subcommand, Debug, Clone)]
pub enum AssetsAction {
    /// Fetch a licensed real-world photo (Wikimedia Commons) into .j2v/assets/
    FetchPhoto {
        /// Search query, e.g. "tokyo skyline at night"
        query: String,
        /// Candidates to download (default 1, max 5)
        #[arg(long, default_value_t = 1)]
        limit: usize,
        /// Destination directory (default: .j2v/assets)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Overwrite an existing file with the same name
        #[arg(long, default_value_t = false)]
        force: bool,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Synthesize a short voice sample (warms the shared TTS cache)
    PreviewVoice {
        /// Sample text (max 200 chars)
        #[arg(long)]
        text: String,
        /// Language code (default: en)
        #[arg(long, default_value = "en")]
        lang: String,
        /// Strict "service:model" (default: tts.defaultModel). Required unless configured.
        #[arg(long)]
        model: Option<String>,
        /// Voice id (default: model/global default voice)
        #[arg(long)]
        voice: Option<String>,
        /// Speech pace multiplier (default: 1.0)
        #[arg(long, default_value_t = 1.0)]
        pace: f64,
        /// Speech pitch offset (default: 0.0; sarvam only)
        #[arg(long, default_value_t = 0.0)]
        pitch: f64,
        /// Optional project path for TTS config + cache dir
        #[arg(long)]
        project: Option<PathBuf>,
        /// Destination directory (default: .j2v)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Copy a bundled royalty-free music bed into the project
    Music {
        /// Mood: promo, explainer, news, short (default: explainer)
        #[arg(long, default_value = "explainer")]
        mood: String,
        /// List moods with genre mix levels instead of copying
        #[arg(long, default_value_t = false)]
        list: bool,
        /// Destination directory (default: .j2v/assets)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Overwrite an existing file with the same name
        #[arg(long, default_value_t = false)]
        force: bool,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

/// Static mix spec per bundled mood (volumes mirror sound-and-voice §3).
pub struct MoodSpec {
    pub mood: &'static str,
    pub genres: &'static str,
    pub volume: f64,
    pub depth: f64,
    pub attack: f64,
    pub release: f64,
    pub bytes: &'static [u8],
}

pub fn mood_spec(mood: &str) -> Option<MoodSpec> {
    match mood.to_ascii_lowercase().as_str() {
        "promo" => Some(MoodSpec {
            mood: "promo",
            genres: "promo-launch, vertical-short",
            volume: 0.16,
            depth: 0.15,
            attack: 0.3,
            release: 0.8,
            bytes: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/music/promo.wav"
            )),
        }),
        "explainer" => Some(MoodSpec {
            mood: "explainer",
            genres: "explainer, recap-digest",
            volume: 0.13,
            depth: 0.15,
            attack: 0.3,
            release: 0.8,
            bytes: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/music/explainer.wav"
            )),
        }),
        "news" => Some(MoodSpec {
            mood: "news",
            genres: "news-brief, business-data",
            volume: 0.07,
            depth: 0.20,
            attack: 0.3,
            release: 0.8,
            bytes: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/music/news.wav"
            )),
        }),
        "short" => Some(MoodSpec {
            mood: "short",
            genres: "vertical-short, recap-digest",
            volume: 0.17,
            depth: 0.15,
            attack: 0.3,
            release: 0.8,
            bytes: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/music/short.wav"
            )),
        }),
        _ => None,
    }
}

pub fn all_moods() -> Vec<MoodSpec> {
    ["promo", "explainer", "news", "short"]
        .into_iter()
        .filter_map(mood_spec)
        .collect()
}

// ---------------------------------------------------------------------------
// Shared helpers (also used by the MCP handlers)
// ---------------------------------------------------------------------------

/// Lowercase alphanumeric slug for filenames.
pub fn slugify(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_dash = true;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Minimal percent-encoding for query params (no new deps).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// `(allowed, label)` from a Commons `extmetadata` object value.
///
/// Only the license-indicating fields are scanned (`LicenseShortName`,
/// `UsageTerms`, `LicenseUrl`): scanning the whole blob misfires on field
/// names like `"Copyrighted": {"value": "False"}`.
pub fn license_gate(extmetadata: &serde_json::Value) -> (bool, String) {
    let field = |name: &str| {
        extmetadata
            .get(name)
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase()
    };
    let label = extmetadata
        .get("LicenseShortName")
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let probe = format!("{} {} {}", field("LicenseShortName"), field("UsageTerms"), field("LicenseUrl"));
    for deny in [
        "fair use",
        "fairuse",
        "non-free",
        "nonfree",
        "all rights reserved",
        "no permission",
        "copyrighted true",
        "© all",
    ] {
        if probe.contains(deny) {
            return (false, label);
        }
    }
    for allow in [
        "public domain",
        "cc0",
        "cc-by",
        "cc by",
        "by-sa",
        "copyrighted free use",
    ] {
        if probe.contains(allow) {
            return (true, label);
        }
    }
    (false, label)
}

pub fn commons_search_url(query: &str, limit: usize) -> String {
    format!(
        "https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search\
         &gsrsearch={}%20filetype:bitmap&gsrnamespace=6&gsrlimit={}\
         &prop=imageinfo&iiprop=url%7Csize%7Cextmetadata&iiurlwidth=1920",
        percent_encode(query),
        limit.clamp(1, 10)
    )
}

fn pick_extension(content_type: &str, url: &str) -> &'static str {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("png") {
        "png"
    } else if ct.contains("webp") {
        "webp"
    } else if ct.contains("jpeg") || ct.contains("jpg") {
        "jpg"
    } else {
        let u = url.to_ascii_lowercase();
        if u.contains(".png") {
            "png"
        } else if u.contains(".webp") {
            "webp"
        } else {
            "jpg"
        }
    }
}

/// Display title: drop the Commons "File:" prefix and file extension.
pub fn clean_title(raw: &str) -> String {
    let t = raw.strip_prefix("File:").unwrap_or(raw).trim();
    for ext in [".jpg", ".jpeg", ".png", ".webp", ".tif", ".tiff", ".svg"] {
        if t.to_ascii_lowercase().ends_with(ext) {
            return t[..t.len() - ext.len()].trim().to_string();
        }
    }
    t.to_string()
}

/// Paste-ready `img` node + credit for a fetched photo.
pub fn photo_snippet(rel_path: &str, title: &str, credit: &str) -> serde_json::Value {
    serde_json::json!({
        "imgNode": {
            "tag": "img",
            "attrs": { "src": rel_path, "alt": title },
            "style": { "width": "100%", "height": "100%", "objectFit": "cover" }
        },
        "credit": credit,
    })
}

// ---------------------------------------------------------------------------
// fetch-photo
// ---------------------------------------------------------------------------

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(WIKIMEDIA_UA)
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))
}

fn verify_photo(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < MIN_PHOTO_BYTES {
        return Err(format!(
            "downloaded {} bytes, below the {}KB minimum",
            bytes.len(),
            MIN_PHOTO_BYTES / 1024
        ));
    }
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("downloaded file is not a decodable image: {}", e))?;
    Ok((img.width(), img.height()))
}

pub fn fetch_photo_to_dir(
    query: &str,
    limit: usize,
    out_dir: &Path,
    force: bool,
) -> Result<serde_json::Value, String> {
    if query.trim().is_empty() {
        return Err("query must not be empty".to_string());
    }
    let limit = limit.clamp(1, 5);
    let client = http_client()?;

    // 1. Commons search.
    let search: serde_json::Value = client
        .get(commons_search_url(query, limit * 3))
        .send()
        .map_err(|e| format!("Commons search failed: {}", e))?
        .json()
        .map_err(|e| format!("Commons search returned invalid JSON: {}", e))?;

    let mut saved = Vec::new();
    if let Some(pages) = search
        .get("query")
        .and_then(|q| q.get("pages"))
        .and_then(|p| p.as_object())
    {
        let mut entries: Vec<&serde_json::Value> = pages.values().collect();
        entries.sort_by_key(|e| {
            e.get("index")
                .and_then(|i| i.as_u64())
                .unwrap_or(u64::MAX)
        });
        for page in entries {
            if saved.len() >= limit {
                break;
            }
            let info = match page
                .get("imageinfo")
                .and_then(|i| i.as_array())
                .and_then(|a| a.first())
            {
                Some(i) => i,
                None => continue,
            };
            let ext = info
                .get("extmetadata")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let (allowed, license) = license_gate(&ext);
            if !allowed {
                continue;
            }
            let url = info
                .get("thumburl")
                .and_then(|u| u.as_str())
                .or_else(|| info.get("url").and_then(|u| u.as_str()))
                .unwrap_or_default();
            if url.is_empty() {
                continue;
            }
            let title = clean_title(
                page.get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or(query),
            );
            match download_verified(&client, url, &title, out_dir, force) {
                Ok(mut entry) => {
                    entry.insert("sourceUrl".to_string(),
                        serde_json::Value::String(info.get("url").and_then(|u| u.as_str()).unwrap_or(url).to_string()));
                    entry.insert("title".to_string(), serde_json::Value::String(title.clone()));
                    entry.insert("license".to_string(), serde_json::Value::String(license));
                    entry.insert("provider".to_string(), serde_json::Value::String("wikimedia-commons".to_string()));
                    saved.push(serde_json::Value::Object(entry));
                }
                Err(e) => {
                    eprintln!("  skipping Commons result ({}): {}", url, e);
                }
            }
        }
    }

    // 2. Wikipedia summary-thumbnail fallback when Commons yields nothing.
    if saved.is_empty() {
        if let Some(entry) = wp_summary_fallback(&client, query, out_dir, force)? {
            saved.push(entry);
        }
    }

    if saved.is_empty() {
        return Err(format!(
            "no freely-licensed photo found for '{}'. Try a simpler topic ('tokyo', 'neuron') or craft an inline svg locator map instead of fabricated imagery.",
            query
        ));
    }
    Ok(serde_json::json!({ "query": query, "count": saved.len(), "files": saved }))
}

fn download_verified(
    client: &reqwest::blocking::Client,
    url: &str,
    title: &str,
    out_dir: &Path,
    force: bool,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("download failed: {}", e))?;
    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = resp
        .bytes()
        .map_err(|e| format!("download failed: {}", e))?;
    let (w, h) = verify_photo(&bytes)?;
    let ext = pick_extension(&ct, url);
    let name = format!("{}-{}.{}", slugify(title), &sha8(&bytes), ext);
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("cannot create {}: {}", out_dir.display(), e))?;
    let dest = out_dir.join(&name);
    if dest.exists() && !force {
        return Err(format!("{} exists (pass --force to overwrite)", dest.display()));
    }
    std::fs::write(&dest, &bytes)
        .map_err(|e| format!("cannot write {}: {}", dest.display(), e))?;
    let rel = dest.to_string_lossy().replace('\\', "/");
    let mut entry = serde_json::Map::new();
    entry.insert("path".to_string(), serde_json::Value::String(rel.clone()));
    entry.insert("bytes".to_string(), serde_json::json!(bytes.len()));
    entry.insert("width".to_string(), serde_json::json!(w));
    entry.insert("height".to_string(), serde_json::json!(h));
    entry.insert(
        "snippet".to_string(),
        photo_snippet(&rel, title, &format!("PHOTO: {} / Wikimedia Commons", title)),
    );
    Ok(entry)
}

fn sha8(bytes: &[u8]) -> String {
    // Cheap stable hash for filenames (FNV-1a, no new deps).
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (h & 0xffffffff) as u32)
}

fn wp_summary_fallback(
    client: &reqwest::blocking::Client,
    query: &str,
    out_dir: &Path,
    force: bool,
) -> Result<Option<serde_json::Value>, String> {
    let url = format!(
        "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
        percent_encode(query)
    );
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("Wikipedia summary lookup failed: {}", e))?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let summary: serde_json::Value = resp
        .json()
        .map_err(|e| format!("Wikipedia summary returned invalid JSON: {}", e))?;
    let thumb = summary
        .get("thumbnail")
        .and_then(|t| t.get("source"))
        .and_then(|s| s.as_str())
        .unwrap_or_default();
    if thumb.is_empty() {
        return Ok(None);
    }
    let title_raw = summary
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or(query);
    let title = clean_title(title_raw);
    match download_verified(client, thumb, &title, out_dir, force) {
        Ok(mut entry) => {
            entry.insert("sourceUrl".to_string(), serde_json::Value::String(thumb.to_string()));
            entry.insert("title".to_string(), serde_json::Value::String(title.clone()));
            entry.insert("license".to_string(),
                serde_json::Value::String("Wikipedia lead image (verify on file page)".to_string()));
            entry.insert("provider".to_string(),
                serde_json::Value::String("wikipedia-summary".to_string()));
            Ok(Some(serde_json::Value::Object(entry)))
        }
        Err(e) => Err(format!("Wikipedia fallback download failed: {}", e)),
    }
}

// ---------------------------------------------------------------------------
// preview-voice
// ---------------------------------------------------------------------------

pub fn validate_preview_text(text: &str) -> Result<String, String> {
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() {
        return Err("text must not be empty".to_string());
    }
    if trimmed.chars().count() > PREVIEW_TEXT_CAP {
        return Err(format!(
            "text is {} chars, cap is {} (preview a single sentence; the full narration renders via the narrator node)",
            trimmed.chars().count(),
            PREVIEW_TEXT_CAP
        ));
    }
    Ok(trimmed)
}

pub fn preview_voice_to_dir(
    text: &str,
    lang: &str,
    model: Option<&str>,
    voice: Option<&str>,
    pace: f64,
    pitch: f64,
    project: Option<&Path>,
    out_dir: &Path,
    config: Option<&Path>,
) -> Result<serde_json::Value, String> {
    let text = validate_preview_text(text)?;
    if !(0.5..=2.0).contains(&pace) {
        return Err("pace must be in 0.5..=2.0".to_string());
    }
    if !(0.0..=1.0).contains(&pitch.abs()) || !pitch.is_finite() {
        return Err("pitch must be in -1.0..=1.0".to_string());
    }

    let base_dir: PathBuf = project
        .map(|p| j2v_types::project_base_dir(p).to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    j2v_audio::load_dotenv_dir(&base_dir);
    j2v_audio::load_dotenv_cwd();

    // Same routing as render: project TTS config wins.
    let proj_tts = project
        .and_then(|p| j2v_types::load_project_file(p).ok())
        .and_then(|proj| proj.get_tts_config().cloned());
    let mut app_config = j2v_types::J2vConfig::load_resolved(Some(&base_dir), config);
    if let Some(cfg) = proj_tts.as_ref() {
        app_config.merge_tts(cfg);
    }
    let tts_cfg = app_config.get_tts_config();
    let registry = j2v_audio::TtsRegistry::from_config(tts_cfg);
    let req = j2v_audio::TtsRequest {
        text: text.clone(),
        lang: lang.to_string(),
        voice: voice.map(|v| v.to_string()),
        pace,
        pitch,
        model: model.map(|m| m.to_string()),
    };
    let resolved = registry
        .resolve_request(&req)
        .map_err(|e| format!("TTS voice resolution failed: {}", e))?;
    let (_, stripped_audio_tags) =
        registry.prepare_tts_text(&resolved.service_id, &resolved.model, &text);

    // Project-scoped preview warms <project_dir>/assets/tts/preview-hash_<key>.wav;
    // project-less preview falls back to OS global cache so arbitrary CWDs stay clean.
    let cache_dir: PathBuf = if project.is_some() {
        j2v_audio::resolve_tts_cache_dir(
            tts_cfg.and_then(|c| c.cache_dir.as_deref()),
            &base_dir,
        )
    } else {
        j2v_audio::resolve_tts_cache_dir_unscoped(
            tts_cfg.and_then(|c| c.cache_dir.as_deref()),
            &base_dir,
        )
    };
    let cache = j2v_audio::TtsCache::new(&cache_dir);
    let key = j2v_audio::TtsCache::compute_key_for_service(
        &resolved.service_id,
        &resolved.model,
        &resolved.lang,
        Some(&resolved.voice),
        resolved.pace,
        resolved.pitch,
        &resolved.text,
        registry.get_service(&resolved.service_id),
    );

    let (bytes, cache_hit) = match cache
        .resolve_existing_path(Some("preview"), &key)
        .and_then(|p| std::fs::read(p).ok())
    {
        Some(b) => (b, true),
        None => {
            let b = registry
                .synthesize(&req)
                .map_err(|e| format!("TTS synthesis failed: {}", e))?;
            let (b, _) = j2v_audio::normalize_tts_bytes(b);
            cache
                .write_for_node(Some("preview"), &key, &b)
                .map_err(|e| format!("cannot write TTS cache: {}", e))?;
            (b, false)
        }
    };

    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("cannot create {}: {}", out_dir.display(), e))?;
    let voice_slug = slugify(&resolved.voice);
    let dest = out_dir.join(format!("preview-{}-{}.wav", voice_slug, &key[..8]));
    std::fs::write(&dest, &bytes)
        .map_err(|e| format!("cannot write {}: {}", dest.display(), e))?;
    let duration = j2v_audio::read_wav_file_duration(&dest);
    let rel = dest.to_string_lossy().replace('\\', "/");
    let mut payload = serde_json::json!({
        "narratorAttrs": {
            "text": text,
            "lang": lang,
            "model": format!("{}:{}", resolved.service_id, resolved.model),
            "voice": resolved.voice,
            "pace": pace,
            "pitch": pitch,
        },
        "durationSecs": duration,
        "cacheHit": cache_hit,
        "service": resolved.service_id,
        "model": resolved.model,
        "supportsAudioTags": registry.supports_audio_tags(&resolved.service_id, &resolved.model),
        "effectiveText": resolved.text,
        "previewPath": rel,
        "path": rel,
        "bytes": bytes.len(),
        "intent": "Audition/preview model voice and language selection only — NOT for generating video TTS files.",
        "hint": "Copy narratorAttrs into a 'narrator' node and OMIT 'src' (do NOT set attrs.src to previewPath/path — J2V synthesizes and persists video TTS in assets/tts/ automatically).",
    });
    if !stripped_audio_tags.is_empty() {
        payload["strippedAudioTags"] = serde_json::json!(stripped_audio_tags);
    }
    Ok(payload)
}

// ---------------------------------------------------------------------------
// music
// ---------------------------------------------------------------------------

pub fn music_to_dir(
    mood: &str,
    out_dir: &Path,
    force: bool,
) -> Result<serde_json::Value, String> {
    let spec = mood_spec(mood)
        .ok_or_else(|| format!("unknown mood '{}'. Use --list to see moods.", mood))?;
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("cannot create {}: {}", out_dir.display(), e))?;
    let name = format!("bed-{}.wav", spec.mood);
    let dest = out_dir.join(&name);
    if dest.exists() && !force {
        return Err(format!("{} exists (pass --force to overwrite)", dest.display()));
    }
    std::fs::write(&dest, spec.bytes)
        .map_err(|e| format!("cannot write {}: {}", dest.display(), e))?;
    let rel = dest.to_string_lossy().replace('\\', "/");
    Ok(serde_json::json!({
        "path": rel,
        "mood": spec.mood,
        "genres": spec.genres,
        "bytes": spec.bytes.len(),
        "durationSecs": BED_DURATION_SECS,
        "audioSnippet": {
            "src": rel,
            "volume": spec.volume,
            "loop": true,
            "ducking": { "depth": spec.depth, "attack": spec.attack, "release": spec.release },
        },
        "hint": "merge audioSnippet into project.audio; validate warns if no narrator is present",
    }))
}

// ---------------------------------------------------------------------------
// CLI dispatch
// ---------------------------------------------------------------------------

pub fn run_assets(
    action: AssetsAction,
    config: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        AssetsAction::FetchPhoto { query, limit, out, force, json } => {
            let dir = out.unwrap_or_else(|| PathBuf::from(".j2v/assets"));
            let val = fetch_photo_to_dir(&query, limit, &dir, force).map_err(|e| e)?;
            emit(val, json, |v| {
                println!("Saved {} photo(s) for '{}':", v["count"], v["query"]);
                for f in v["files"].as_array().cloned().unwrap_or_default() {
                    println!("  • {} ({}x{}, {}KB, {})", f["path"], f["width"], f["height"], f["bytes"].as_u64().unwrap_or(0) / 1024, f["license"]);
                    println!("    credit: {}", f["snippet"]["credit"]);
                }
            });
        }
        AssetsAction::PreviewVoice { text, lang, model, voice, pace, pitch, project, out, json } => {
            let dir = out.unwrap_or_else(|| PathBuf::from(".j2v"));
            let val = preview_voice_to_dir(&text, &lang, model.as_deref(), voice.as_deref(), pace, pitch, project.as_deref(), &dir, config.as_deref()).map_err(|e| e)?;
            emit(val, json, |v| {
                println!("Voice preview: {} ({}s, cache_hit={})", v["path"], v["durationSecs"], v["cacheHit"]);
            });
        }
        AssetsAction::Music { mood, list, out, force, json } => {
            if list {
                let rows: Vec<serde_json::Value> = all_moods()
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "mood": m.mood, "genres": m.genres,
                            "volume": m.volume,
                            "ducking": { "depth": m.depth, "attack": m.attack, "release": m.release },
                        })
                    })
                    .collect();
                let val = serde_json::json!({ "moods": rows });
                emit(val, json, |v| {
                    println!("Bundled music beds (8s seamless loops):");
                    for m in v["moods"].as_array().cloned().unwrap_or_default() {
                        println!("  • {:<10} vol={:<5} duck_depth={}  ({})", m["mood"], m["volume"], m["ducking"]["depth"], m["genres"]);
                    }
                });
            } else {
                let dir = out.unwrap_or_else(|| PathBuf::from(".j2v/assets"));
                let val = music_to_dir(&mood, &dir, force).map_err(|e| e)?;
                emit(val, json, |v| {
                    println!("Music bed: {} (mood={}, vol={}, duck to {})", v["path"], v["mood"], v["audioSnippet"]["volume"], v["audioSnippet"]["ducking"]["depth"]);
                });
            }
        }
    }
    Ok(())
}

fn emit(val: serde_json::Value, json: bool, human: impl FnOnce(&serde_json::Value)) {
    if json {
        println!("{}", serde_json::to_string_pretty(&val).unwrap());
    } else {
        human(&val);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify_basic() {
        assert_eq!(slugify("Tokyo Skyline at Night!"), "tokyo-skyline-at-night");
        assert_eq!(slugify("  spaces  "), "spaces");
        assert_eq!(slugify("!!!"), "asset");
    }

    #[test]
    fn test_percent_encode_query() {
        assert_eq!(percent_encode("tokyo skyline"), "tokyo%20skyline");
        assert!(commons_search_url("tokyo", 3).contains("gsrsearch=tokyo%20filetype:bitmap"));
    }

    #[test]
    fn test_license_gate_allows_free() {
        let v = serde_json::json!({"LicenseShortName": {"value": "CC BY-SA 4.0"}});
        assert!(license_gate(&v).0);
        let v = serde_json::json!({"LicenseShortName": {"value": "Public domain"}});
        assert!(license_gate(&v).0);
    }

    #[test]
    fn test_license_gate_denies_nonfree() {
        let v = serde_json::json!({"LicenseShortName": {"value": "Fair use"}});
        let (ok, _) = license_gate(&v);
        assert!(!ok);
        assert!(!license_gate(&serde_json::Value::Null).0);
    }

    #[test]
    fn test_mood_table_matches_sound_docs() {
        // Volumes mirror docs/agent/sound-and-voice.md §3 genre bands.
        assert_eq!(mood_spec("promo").unwrap().volume, 0.16);
        assert_eq!(mood_spec("news").unwrap().volume, 0.07);
        assert!(mood_spec("lofi").is_none());
        assert_eq!(all_moods().len(), 4);
    }

    #[test]
    fn test_bundled_beds_are_valid_wavs() {
        for m in all_moods() {
            assert!(m.bytes.len() > MIN_PHOTO_BYTES, "bed {} too small", m.mood);
            assert_eq!(&m.bytes[0..4], b"RIFF");
        }
    }

    #[test]
    fn test_preview_text_cap() {
        assert!(validate_preview_text("").is_err());
        assert!(validate_preview_text(&"x".repeat(201)).is_err());
        assert!(validate_preview_text("Hello world.").is_ok());
    }

    #[test]
    fn test_photo_snippet_shape() {
        let s = photo_snippet(".j2v/assets/tokyo-ab12cd34.jpg", "Tokyo", "PHOTO: Tokyo / Wikimedia Commons");
        assert_eq!(s["imgNode"]["tag"], "img");
        assert_eq!(s["imgNode"]["style"]["objectFit"], "cover");
    }

    #[test]
    fn test_music_snippet_has_ducking() {
        let dir = std::env::temp_dir().join(format!("j2v_music_test_{}", std::process::id()));
        let v = music_to_dir("news", &dir, true).unwrap();
        assert_eq!(v["audioSnippet"]["loop"], true);
        assert_eq!(v["audioSnippet"]["ducking"]["depth"], 0.2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_clean_title() {
        assert_eq!(clean_title("File:Tokyo Tower, Minato City.jpg"), "Tokyo Tower, Minato City");
        assert_eq!(clean_title("Tokyo"), "Tokyo");
    }

    #[test]
    fn test_license_gate_ignores_copyrighted_false_field() {
        // Real Commons shape: a "Copyrighted": {"value": "False"} field sits
        // beside a free license. The gate must not misfire on the field name.
        let v = serde_json::json!({
            "LicenseShortName": {"value": "CC BY-SA 4.0"},
            "UsageTerms": {"value": "Creative Commons Attribution-Share Alike 4.0"},
            "Copyrighted": {"value": "False"},
        });
        let (ok, label) = license_gate(&v);
        assert!(ok, "label={}", label);
    }
}
