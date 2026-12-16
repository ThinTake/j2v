//! Single-source J2V documentation served to agents and humans.
//!
//! All of `docs/**/*.md` is embedded into the binary at compile time
//! (`build.rs`) and loaded lazily on first use — zero cost until a docs tool
//! is called. Set `J2V_DOCS_DIR` to a docs checkout (the directory that
//! contains `agent/` + `reference/`, or its parent holding `docs/`) to read
//! from the filesystem instead (docs development without rebuilding).
//!
//! Query model (deliberately dependency-free):
//! - `list_docs` — catalog with token estimates for context budgeting.
//! - `get_doc` — one page, optionally sliced to a `## ` section and capped
//!   with `max_chars` (reports `truncated`).
//! - `search_docs` — weighted keyword rank (title x3, headings x2, body x1)
//!   with excerpts. No Tantivy: 60 pages do not need a search engine; the
//!   response shape stays stable if a backend is ever swapped in.
//! - `list_nodes` / `get_node` — node-group views over `reference/nodes/` +
//!   `agent/nodes/` (cheatsheet preferred, full reference linked).
//! - `list_styles` / `search_styles` — section views over the CSS docs so
//!   agents never have to swallow the 34KB `css-styles.md` whole.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/manifest.rs"));

/// One docs page.
#[derive(Debug, Clone)]
pub struct Doc {
    pub id: String,
    pub title: String,
    /// Repo-relative path, e.g. `agent/spec.md`.
    pub path: String,
    /// `agent` or `human`.
    pub audience: String,
    pub tokens_est: usize,
    pub content: String,
}

/// A ranked search result with an excerpt.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub path: String,
    /// The `## ` section the excerpt was drawn from (if any) — feed it to
    /// `get_doc` as `section` to deep-jump without guessing heading names.
    pub section: Option<String>,
    pub excerpt: String,
    pub score: f64,
}

/// A `## ` section inside a page (for style navigation).
#[derive(Debug, Clone)]
pub struct DocSection {
    pub heading: String,
    pub preview: String,
}

fn tokens_est_for(chars: usize) -> usize {
    (chars / 4).max(1)
}

/// Name of the installed primary video skill directory: `<skills-dir>/j2v-video/`.
pub const SKILL_DIR_NAME: &str = "j2v-video";
/// Filename written by `skill install`.
pub const SKILL_FILE_NAME: &str = "SKILL.md";

fn normalize_rel(rel: &str) -> String {
    rel.replace('\\', "/")
        .trim_start_matches(|c| c == '.' || c == '/')
        .to_string()
}

fn docs_root_override() -> Option<PathBuf> {
    let raw = std::env::var("J2V_DOCS_DIR").ok()?;
    let base = PathBuf::from(raw);
    // Accept either the docs root itself (contains `agent/`) or its parent
    // (contains `docs/`).
    if base.join("agent").join("SKILL.md").exists() {
        return Some(base);
    }
    let nested = base.join("docs");
    if nested.join("agent").join("SKILL.md").exists() {
        return Some(nested);
    }
    None
}

/// Docs subdirectories that are internal-only and never served.
const EXCLUDED_DOC_DIRS: &[&str] = &["plans"];

fn walk_md(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut sorted: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    sorted.sort();
    for p in sorted {
        if p.is_dir() {
            if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                if n.starts_with('.') || EXCLUDED_DOC_DIRS.contains(&n) {
                    continue;
                }
            }
            walk_md(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

fn title_from(text: &str, stem_fallback: &str) -> String {
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("# ") {
            let clean = rest.trim();
            if !clean.is_empty() {
                return clean.to_string();
            }
        }
    }
    stem_fallback.to_string()
}

fn load_from_fs(root: &Path) -> Vec<Doc> {
    let mut files = Vec::new();
    walk_md(root, &mut files);
    let mut docs = Vec::new();
    for abs in files {
        let rel = match abs.strip_prefix(root) {
            Ok(r) => normalize_rel(&r.to_string_lossy()),
            Err(_) => continue,
        };
        let content = match std::fs::read_to_string(&abs) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let stem = abs
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("untitled");
        let id = rel.strip_suffix(".md").unwrap_or(&rel).to_string();
        let audience = if rel.starts_with("agent/") {
            "agent"
        } else {
            "human"
        };
        let tokens_est = tokens_est_for(content.chars().count());
        docs.push(Doc {
            title: title_from(&content, stem),
            id,
            path: rel,
            audience: audience.to_string(),
            tokens_est,
            content,
        });
    }
    docs.sort_by(|a, b| a.id.cmp(&b.id));
    docs
}

fn load_embedded() -> Vec<Doc> {
    let mut docs: Vec<Doc> = MANIFEST
        .iter()
        .filter_map(|(id, title, rel, audience)| {
            embedded_content(rel).map(|content| Doc {
                id: id.to_string(),
                title: title.to_string(),
                path: rel.to_string(),
                audience: audience.to_string(),
                tokens_est: tokens_est_for(content.chars().count()),
                content: content.to_string(),
            })
        })
        .collect();
    docs.sort_by(|a, b| a.id.cmp(&b.id));
    docs
}

fn all_docs_cached() -> &'static Vec<Doc> {
    static CACHE: OnceLock<Vec<Doc>> = OnceLock::new();
    CACHE.get_or_init(|| match docs_root_override() {
        Some(root) => {
            let fs_docs = load_from_fs(&root);
            if fs_docs.is_empty() {
                load_embedded()
            } else {
                fs_docs
            }
        }
        None => load_embedded(),
    })
}

/// `0.1.0 (63 files)` — version plus live page count.
pub fn docs_version() -> String {
    format!(
        "{} ({} pages)",
        env!("CARGO_PKG_VERSION"),
        all_docs_cached().len()
    )
}

/// Full catalog, optionally filtered by `audience` (`agent` | `human`).
pub fn list_docs(audience: Option<&str>) -> Vec<Doc> {
    all_docs_cached()
        .iter()
        .filter(|d| match audience {
            Some(a) if !a.is_empty() && !a.eq_ignore_ascii_case("all") => {
                d.audience.eq_ignore_ascii_case(a)
            }
            _ => true,
        })
        .cloned()
        .collect()
}

fn find_doc(id_or_path: &str) -> Option<Doc> {
    let q = normalize_rel(id_or_path);
    let q = q.strip_suffix(".md").unwrap_or(&q);
    let docs = all_docs_cached();
    // Exact id, then exact path stem, then unique substring.
    if let Some(d) = docs.iter().find(|d| d.id.eq_ignore_ascii_case(q)) {
        return Some(d.clone());
    }
    if let Some(d) = docs.iter().find(|d| {
        d.path
            .strip_suffix(".md")
            .unwrap_or(&d.path)
            .eq_ignore_ascii_case(q)
    }) {
        return Some(d.clone());
    }
    let mut hits = docs.iter().filter(|d| {
        d.id.eq_ignore_ascii_case(q)
            || d.id
                .rsplit('/')
                .next()
                .unwrap_or("")
                .eq_ignore_ascii_case(q)
    });
    hits.next().cloned()
}

/// Split page content into `(heading, body)` sections on `## ` lines.
/// Text before the first `## ` is returned with heading `""`.
pub fn split_sections(content: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
    for line in content.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            out.push((h.trim().to_string(), String::new()));
        } else {
            let last = out.len() - 1;
            if !out[last].1.is_empty() {
                out[last].1.push('\n');
            }
            out[last].1.push_str(line);
        }
    }
    out
}

fn cap_chars(text: &str, max_chars: Option<usize>) -> (String, bool) {
    match max_chars {
        Some(n) if text.chars().count() > n => {
            (text.chars().take(n).collect(), true)
        }
        _ => (text.to_string(), false),
    }
}

/// Fetch one page; `section` matches a `## ` heading substring
/// (case-insensitive). Returns `(doc, body, truncated)`.
pub fn get_doc(
    id_or_path: &str,
    section: Option<&str>,
    max_chars: Option<usize>,
) -> Result<(Doc, String, bool), String> {
    let doc = find_doc(id_or_path).ok_or_else(|| {
        format!(
            "docs page not found: '{}'. Run list_docs (j2v docs list) for the catalog.",
            id_or_path
        )
    })?;
    let body = match section {
        Some(s) if !s.trim().is_empty() => {
            let needle = s.trim().to_lowercase();
            let sections = split_sections(&doc.content);
            let hit = sections.iter().find(|(h, _)| h.to_lowercase().contains(&needle));
            match hit {
                Some((h, b)) => format!("## {}\n{}", h, b),
                None => {
                    let available: Vec<&str> = sections
                        .iter()
                        .filter(|(h, _)| !h.is_empty())
                        .map(|(h, _)| h.as_str())
                        .collect();
                    return Err(format!(
                        "section '{}' not found in '{}'. Available sections: {}",
                        s,
                        doc.id,
                        if available.is_empty() {
                            "(none — page has no ## headings)".to_string()
                        } else {
                            available.join(" | ")
                        }
                    ));
                }
            }
        }
        _ => doc.content.clone(),
    };
    let (capped, truncated) = cap_chars(&body, max_chars);
    Ok((doc, capped, truncated))
}

fn tokenize(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() > 1)
        .map(|t| t.to_string())
        .collect()
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.matches(needle).count()
}

fn score_page(query: &str, tokens: &[String], doc: &Doc) -> f64 {
    if tokens.is_empty() {
        return 0.0;
    }
    let title_lc = doc.title.to_lowercase();
    let query_lc = query.to_lowercase();
    let sections = split_sections(&doc.content);
    let headings_lc: Vec<String> = sections
        .iter()
        .filter(|(h, _)| !h.is_empty())
        .map(|(h, _)| h.to_lowercase())
        .collect();
    let body_lc = doc.content.to_lowercase();

    let mut score = 0.0;
    if title_lc.contains(&query_lc) {
        score += 5.0;
    }
    for tok in tokens {
        score += (count_occurrences(&title_lc, tok) as f64) * 3.0;
        score += headings_lc.iter().map(|h| count_occurrences(h, tok) as f64).sum::<f64>() * 2.0;
        score += (count_occurrences(&body_lc, tok).min(5) as f64) * 1.0;
    }
    if body_lc.contains(&query_lc) {
        score += 2.0;
    }
    // Agent cheatsheets win ties — but only when the page matched at all,
    // so zero-match queries return zero hits instead of junk.
    if score > 0.0 && doc.audience == "agent" {
        score += 0.5;
    }
    score
}

/// Heading of the `## ` section containing byte `pos` in `content`.
fn section_at(content: &str, pos: usize) -> Option<String> {
    let mut current: Option<String> = None;
    let mut offset = 0;
    for line in content.split_inclusive('\n') {
        if pos < offset + line.len() {
            return current;
        }
        offset += line.len();
        let trimmed = line.trim();
        if let Some(h) = trimmed.strip_prefix("## ") {
            let h = h.trim();
            if !h.is_empty() {
                current = Some(h.to_string());
            }
        }
    }
    current
}

/// Byte offset of the earliest query-token occurrence in lowercased text.
fn best_match_pos(content_lc: &str, tokens: &[String]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for tok in tokens {
        if let Some(pos) = content_lc.find(tok) {
            best = Some(best.map_or(pos, |b| b.min(pos)));
        }
    }
    best
}

/// Windowed excerpt around the first query-token occurrence.
fn excerpt_for(content: &str, tokens: &[String], width: usize) -> String {
    let lc = content.to_lowercase();
    let best = best_match_pos(&lc, tokens);
    let chars: Vec<char> = content.chars().collect();
    let start_char = match best {
        Some(byte_pos) => {
            let prefix = &content[..byte_pos];
            let prefix_chars = prefix.chars().count();
            prefix_chars.saturating_sub(width / 2)
        }
        None => 0,
    };
    let end_char = (start_char + width).min(chars.len());
    let mut s: String = chars[start_char..end_char].iter().collect();
    if start_char > 0 {
        s = format!("…{}", s.trim_start());
    }
    if end_char < chars.len() {
        s = format!("{}…", s.trim_end());
    }
    s
}

/// Ranked keyword search over all pages. Returns at most `top_k` hits.
pub fn search_docs(query: &str, top_k: usize) -> Vec<SearchHit> {
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let top_k = top_k.clamp(1, 20);
    let mut hits: Vec<SearchHit> = all_docs_cached()
        .iter()
        .map(|d| {
            let score = score_page(query, &tokens, d);
            let (section, excerpt) = if score > 0.0 {
                let lc = d.content.to_lowercase();
                let section = best_match_pos(&lc, &tokens).and_then(|p| section_at(&d.content, p));
                (section, excerpt_for(&d.content, &tokens, 600))
            } else {
                (None, String::new())
            };
            SearchHit {
                id: d.id.clone(),
                title: d.title.clone(),
                path: d.path.clone(),
                section,
                excerpt,
                score,
            }
        })
        .filter(|h| h.score > 0.0)
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits.truncate(top_k);
    hits
}

fn node_stem(doc: &Doc) -> Option<String> {
    let rel = doc.path.strip_suffix(".md")?;
    let (dir, stem) = match rel.rsplit_once('/') {
        Some((d, s)) => (d, s),
        None => ("", rel),
    };
    if dir == "reference/nodes" || dir == "agent/nodes" {
        // The nodes README is a catalog, not a group — keep it out of the
        // group list and the get_node error hints.
        if stem.eq_ignore_ascii_case("readme") {
            return None;
        }
        Some(stem.to_string())
    } else {
        None
    }
}

/// Node-group catalog (union of `reference/nodes/` + `agent/nodes/`
/// cheatsheets), optionally filtered by substring.
pub fn list_nodes(query: Option<&str>) -> Vec<Doc> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    // Cheatsheets first (progressive disclosure), then full references.
    let mut docs: Vec<&Doc> = all_docs_cached().iter().collect();
    docs.sort_by_key(|d| {
        (
            if d.path.starts_with("agent/") {
                0
            } else {
                1
            },
            d.id.clone(),
        )
    });
    for d in docs {
        if let Some(stem) = node_stem(d) {
            if !seen.insert(stem.clone()) {
                continue;
            }
            if let Some(q) = query {
                let q = q.trim().to_lowercase();
                if !q.is_empty()
                    && !stem.to_lowercase().contains(&q)
                    && !d.title.to_lowercase().contains(&q)
                {
                    continue;
                }
            }
            out.push(d.clone());
        }
    }
    out
}

/// Fetch one node group by file stem (`media`, `tables`, …) or title keyword.
/// Prefers the agent cheatsheet and links the full reference.
pub fn get_node(name: &str, max_chars: Option<usize>) -> Result<(Doc, String, bool), String> {
    let q = name.trim().to_lowercase();
    let nodes = list_nodes(None);
    let hit = nodes
        .iter()
        .find(|d| {
            node_stem(d)
                .map(|s| s.eq_ignore_ascii_case(&q))
                .unwrap_or(false)
        })
        .or_else(|| {
            nodes
                .iter()
                .find(|d| d.title.to_lowercase().contains(&q))
        })
        .ok_or_else(|| {
            let names: Vec<String> = nodes
                .iter()
                .filter_map(|d| node_stem(d))
                .collect();
            format!(
                "node group '{}' not found. Available: {}",
                name,
                names.join(", ")
            )
        })?;
    let mut body = hit.content.clone();
    // Link the full reference when returning the cheatsheet and vice versa.
    let stem = node_stem(hit).unwrap_or_default();
    let counterpart = if hit.path.starts_with("agent/") {
        format!("reference/nodes/{}.md", stem)
    } else {
        format!("agent/nodes/{}.md", stem)
    };
    if find_doc(&counterpart).is_some() {
        body.push_str(&format!(
            "\n\n---\nFull detail: `j2v docs show {}` (MCP: `get_doc`)",
            counterpart.strip_suffix(".md").unwrap_or(&counterpart)
        ));
    }
    let (capped, truncated) = cap_chars(&body, max_chars);
    Ok((hit.clone(), capped, truncated))
}

/// `## ` sections of the CSS docs (reference + agent cheatsheet).
pub fn list_style_sections() -> Vec<DocSection> {
    let mut out = Vec::new();
    for id in ["reference/css-styles", "agent/css-styles"] {
        if let Ok((doc, _, _)) = get_doc(id, None, None) {
            for (heading, body) in split_sections(&doc.content) {
                if heading.is_empty() {
                    continue;
                }
                let preview: String = body
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut preview: String = preview.chars().take(220).collect();
                if preview.chars().count() >= 220 {
                    preview.push('…');
                }
                out.push(DocSection {
                    heading: format!("{} ({})", heading, doc.id),
                    preview,
                });
            }
        }
    }
    out
}

/// Section-scoped search over the CSS docs.
pub fn search_styles(query: &str, top_k: usize) -> Vec<SearchHit> {
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let top_k = top_k.clamp(1, 20);
    let mut hits = Vec::new();
    for id in ["reference/css-styles", "agent/css-styles"] {
        let (doc, _, _) = match get_doc(id, None, None) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for (heading, body) in split_sections(&doc.content) {
            if heading.is_empty() {
                continue;
            }
            let hl = heading.to_lowercase();
            let bl = body.to_lowercase();
            let mut score = 0.0;
            for tok in &tokens {
                score += (count_occurrences(&hl, tok) as f64) * 4.0;
                score += (count_occurrences(&bl, tok).min(5) as f64) * 1.0;
            }
            if score > 0.0 {
                let excerpt = format!(
                    "## {}\n{}",
                    heading,
                    excerpt_for(&body, &tokens, 500)
                );
                hits.push(SearchHit {
                    id: format!("{}#{}", doc.id, heading),
                    title: heading.clone(),
                    path: doc.path.clone(),
                    section: Some(heading.clone()),
                    excerpt,
                    score: score + if doc.id.starts_with("agent/") { 0.5 } else { 0.0 },
                });
            }
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits.truncate(top_k);
    hits
}

/// One installable agent skill: directory name, stub template page, and the
/// trigger description installed with it.
#[derive(Debug, Clone, Copy)]
pub struct SkillInfo {
    /// Canonical skill name, e.g. `j2v-video`.
    pub name: &'static str,
    /// Directory created under the skills root.
    pub dir: &'static str,
    /// Embedded docs page id of the SKILL.md install template.
    pub template_id: &'static str,
}

/// Every skill served by the single-source docs. Add new skills here and
/// `skill install --skill all` picks them up with zero CLI changes.
pub const SKILLS: &[SkillInfo] = &[
    SkillInfo {
        name: "j2v-video",
        dir: "j2v-video",
        template_id: "agent/SKILL",
    },
    SkillInfo {
        name: "j2v-image",
        dir: "j2v-image",
        template_id: "agent/image-projects",
    },
    SkillInfo {
        name: "j2v-server-video-author",
        dir: "j2v-server-video-author",
        template_id: "agent/server-video-author",
    },
    SkillInfo {
        name: "j2v-rhai-templates",
        dir: "j2v-rhai-templates",
        template_id: "agent/rhai-templates",
    },
];

/// Look up a skill by name or directory (case-insensitive).
/// Accepts legacy `j2v-video-author` as a backwards-compatible alias for `j2v-video`.
pub fn skill_info(name_or_dir: &str) -> Option<&'static SkillInfo> {
    let q = name_or_dir.trim().to_lowercase();
    let canonical = match q.as_str() {
        "j2v-video-author" => "j2v-video",
        other => other,
    };
    SKILLS.iter().find(|s| {
        s.name.eq_ignore_ascii_case(canonical) || s.dir.eq_ignore_ascii_case(canonical)
    })
}

/// The install template for `skills/j2v-video/SKILL.md` (linked into
/// `.agents/skills/` for discovery in the J2V repo).
pub fn skill_stub() -> Result<String, String> {
    skill_stub_for("j2v-video")
}

/// The install template for any registered skill (name or directory).
pub fn skill_stub_for(name_or_dir: &str) -> Result<String, String> {
    let info = skill_info(name_or_dir).ok_or_else(|| {
        format!(
            "unknown skill '{}'. Available: {}",
            name_or_dir,
            SKILLS
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;
    let (_, body, _) = get_doc(info.template_id, None, None)?;
    Ok(body)
}

/// Write the skill stub to `<skills-dir>/j2v-video/SKILL.md`.
/// Fails when the file exists unless `force` is set.
pub fn install_skill(skills_dir: &Path, force: bool) -> Result<PathBuf, String> {
    Ok(install_skill_named(skills_dir, "j2v-video", force)?
        .into_iter()
        .next()
        .expect("single-skill install returns one path"))
}

/// Write one skill (`name`) or every skill (`"all"`) into the skills root.
/// Fails on existing files unless `force` is set. Returns installed paths.
pub fn install_skill_named(
    skills_dir: &Path,
    name_or_all: &str,
    force: bool,
) -> Result<Vec<PathBuf>, String> {
    let targets: Vec<&SkillInfo> = if name_or_all.trim().eq_ignore_ascii_case("all") {
        SKILLS.iter().collect()
    } else {
        match skill_info(name_or_all) {
            Some(info) => vec![info],
            None => {
                return Err(format!(
                    "unknown skill '{}'. Available: all, {}",
                    name_or_all,
                    SKILLS
                        .iter()
                        .map(|s| s.name)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
        }
    };
    let mut installed = Vec::new();
    for info in targets {
        let stub = skill_stub_for(info.name)?;
        let dir = skills_dir.join(info.dir);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
        let dest = dir.join(SKILL_FILE_NAME);
        if dest.exists() && !force {
            return Err(format!(
                "{} already exists. Re-run with --force to overwrite (embedded docs v{}).",
                dest.display(),
                docs_version()
            ));
        }
        std::fs::write(&dest, stub)
            .map_err(|e| format!("cannot write {}: {}", dest.display(), e))?;
        if info.name == SKILL_DIR_NAME {
            let ext_dir = dir.join("extensions");
            std::fs::create_dir_all(&ext_dir)
                .map_err(|e| format!("cannot create {}: {}", ext_dir.display(), e))?;
            for doc in all_docs_cached()
                .iter()
                .filter(|d| d.path.starts_with("agent/extensions/"))
            {
                if let Some(fname) = doc.path.strip_prefix("agent/extensions/") {
                    let ext_dest = ext_dir.join(fname);
                    std::fs::write(&ext_dest, &doc.content)
                        .map_err(|e| format!("cannot write {}: {}", ext_dest.display(), e))?;
                }
            }
        }
        installed.push(dest);
    }
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_not_empty() {
        assert!(
            MANIFEST.len() >= 40,
            "expected all docs pages embedded, got {}",
            MANIFEST.len()
        );
    }

    #[test]
    fn skill_stub_resolves() {
        let stub = skill_stub().expect("agent/SKILL.md must be embedded");
        assert!(stub.contains("j2v-video"));
        assert!(stub.contains("search_docs"));
        assert_eq!(
            skill_info("j2v-video-author").map(|s| s.name),
            Some("j2v-video"),
            "legacy j2v-video-author alias must resolve to j2v-video"
        );
    }

    #[test]
    fn skill_registry_covers_all_skills() {
        assert_eq!(SKILLS.len(), 4);
        for info in SKILLS {
            let stub = skill_stub_for(info.name)
                .unwrap_or_else(|e| panic!("stub for {}: {}", info.name, e));
            assert!(stub.contains(info.name), "stub must name {}", info.name);
            assert!(
                stub.contains("Single-source docs") || stub.contains("single-source docs"),
                "stub must delegate to docs tools"
            );
        }
        assert!(skill_stub_for("nope").is_err());
    }

    #[test]
    fn skill_install_all_round_trips() {
        let root = std::env::temp_dir().join(format!(
            "j2v-skill-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let paths = install_skill_named(&root, "all", false).expect("install all");
        assert_eq!(paths.len(), SKILLS.len());
        for (info, dest) in SKILLS.iter().zip(paths.iter()) {
            let on_disk = std::fs::read_to_string(dest).expect("read back");
            let (doc, _, _) = get_doc(info.template_id, None, None).expect("template page");
            assert_eq!(on_disk, doc.content, "installed stub == embedded page");
        }
        // Reinstall without force must fail cleanly.
        assert!(install_skill_named(&root, "all", false).is_err());
        // Force succeeds and stays identical.
        let again = install_skill_named(&root, "all", true).expect("force reinstall");
        assert_eq!(again.len(), SKILLS.len());
        let ext_dir = root.join("j2v-video").join("extensions");
        assert!(ext_dir.join("promo-launch.md").exists());
        assert!(ext_dir.join("explainer.md").exists());
        assert!(ext_dir.join("coding-tutorial.md").exists());
        assert!(ext_dir.join("business-data.md").exists());
        assert!(ext_dir.join("vertical-short.md").exists());
        assert!(ext_dir.join("stem-lecture.md").exists());
        assert!(ext_dir.join("news-brief.md").exists());
        assert!(ext_dir.join("recap-digest.md").exists());
        assert!(ext_dir.join("saas-reel.md").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn video_type_extensions_resolve() {
        for ext in [
            "agent/extensions/promo-launch",
            "agent/extensions/explainer",
            "agent/extensions/coding-tutorial",
            "agent/extensions/business-data",
            "agent/extensions/vertical-short",
            "agent/extensions/stem-lecture",
            "agent/extensions/news-brief",
            "agent/extensions/recap-digest",
            "agent/extensions/saas-reel",
        ] {
            let (doc, body, _) = get_doc(ext, None, None)
                .unwrap_or_else(|e| panic!("missing extension {ext}: {e}"));
            assert_eq!(doc.audience, "agent");
            assert!(!body.is_empty());
        }
    }

    #[test]
    fn search_finds_word_anchors() {
        let hits = search_docs("word anchor narrator", 5);
        assert!(!hits.is_empty());
        assert!(hits[0].score > 0.0);
    }

    #[test]
    fn search_returns_no_junk_for_nonsense_query() {
        let hits = search_docs("qqqqzzzzxxxx9999", 5);
        assert!(
            hits.is_empty(),
            "junk hits: {:?}",
            hits.iter().map(|h| &h.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn search_hits_carry_deep_jump_section() {
        // Sectioned matches must name their section (deep-jump target).
        // Section-less hits are only valid when the match sits in the page
        // preamble (before the first `## `) or the page has no sections.
        let hits = search_docs("border radius", 5);
        assert!(!hits.is_empty());
        assert!(hits.iter().any(|h| h.section.is_some()));
        let tokens = tokenize("border radius");
        for h in hits.iter().filter(|h| h.section.is_none()) {
            let (doc, _, _) = get_doc(&h.id, None, None).expect("hit resolves");
            let mut first_match: Option<usize> = None;
            let mut first_section: Option<usize> = None;
            for (i, line) in doc.content.lines().enumerate() {
                let ll = line.to_lowercase();
                if first_match.is_none() && tokens.iter().any(|t| ll.contains(t)) {
                    first_match = Some(i);
                }
                if first_section.is_none() && line.trim_start().starts_with("## ") {
                    first_section = Some(i);
                }
            }
            match (first_match, first_section) {
                (Some(m), Some(s)) => assert!(
                    m < s,
                    "hit {} sectionless but first match (line {}) is inside a section (line {})",
                    h.id, m, s
                ),
                _ => {}
            }
        }
    }

    #[test]
    fn node_catalog_excludes_readme() {
        let nodes = list_nodes(None);
        assert!(!nodes.iter().any(|d| d.id.ends_with("/README")));
        // 11 agent cheatsheets (code-and-terminal, containers, data-display,
        // diagram, graphics-and-fx, icons, interactive-and-cues, math-and-3d,
        // media, tables, typography). Reference-only pages dedupe into these
        // stems; README is not a group.
        assert_eq!(nodes.len(), 11);
    }

    #[test]
    fn node_catalog_covers_diagram() {
        let nodes = list_nodes(None);
        assert!(nodes.iter().any(|d| d.id.ends_with("/diagram")));
        let (_, body, _) = get_node("diagram", Some(4000)).expect("diagram node");
        assert!(body.contains("direction") && body.contains("edgeStyle"));
    }

    #[test]
    fn node_catalog_covers_media() {
        let nodes = list_nodes(None);
        assert!(nodes.iter().any(|d| d.id.ends_with("/media")));
        let (_, body, _) = get_node("media", Some(4000)).expect("media node");
        assert!(body.contains("narrator") || body.contains("captions"));
    }

    #[test]
    fn style_search_answers_without_full_dump() {
        let hits = search_styles("border radius", 3);
        assert!(!hits.is_empty());
        assert!(hits[0].excerpt.chars().count() <= 800);
    }

    #[test]
    fn section_slice_and_cap_work() {
        let sections = split_sections(&all_docs_cached()[0].content);
        assert!(!sections.is_empty());
        let (_, body, truncated) =
            get_doc("agent/spec", None, Some(50)).expect("spec page");
        assert!(truncated);
        assert!(body.chars().count() <= 50);
    }

    #[test]
    fn embedded_docs_have_no_file_uris() {
        let offenders: Vec<&str> = all_docs_cached()
            .iter()
            .filter(|d| d.content.contains("file:///"))
            .map(|d| d.path.as_str())
            .collect();
        assert!(
            offenders.is_empty(),
            "embedded docs contain hardcoded file:/// links: {:?}",
            offenders
        );
    }

    #[test]
    fn all_embedded_extensions_are_cataloged() {
        let (_, readme, _) =
            get_doc("agent/extensions/README", None, None).expect("extensions README");
        let (_, agent_readme, _) = get_doc("agent/README", None, None).expect("agent README");
        for doc in all_docs_cached()
            .iter()
            .filter(|d| d.path.starts_with("agent/extensions/") && !d.id.ends_with("/README"))
        {
            let stem = doc.id.rsplit('/').next().unwrap();
            assert!(
                readme.contains(stem),
                "extension '{}' missing from docs/agent/extensions/README.md",
                stem
            );
            assert!(
                agent_readme.contains(stem),
                "extension '{}' missing from docs/agent/README.md",
                stem
            );
        }
    }
}
