//! Compile-time manifest of every `docs/**/*.md` file.
//!
//! The build script walks `../../docs`, copies each markdown file into
//! `OUT_DIR/docs/<relpath>`, and generates this manifest with one arm per
//! file. Titles come from the first `# ` heading; `audience` is `agent` for
//! `agent/**` and `human` otherwise. No frontmatter required.

use std::fs;
use std::path::{Path, PathBuf};

fn title_of(text: &str, stem_fallback: &str) -> String {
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

/// Docs subdirectories that are internal-only and never embedded in the binary.
const EXCLUDED_DOC_DIRS: &[&str] = &["plans"];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut sorted: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    sorted.sort();
    for p in sorted {
        if p.is_dir() {
            // Skip scratch/internal dirs that must never ship inside the binary.
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.starts_with('.') || EXCLUDED_DOC_DIRS.contains(&name) {
                    continue;
                }
            }
            walk(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let docs_root = manifest_dir.join("..").join("..").join("docs");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let stage = out_dir.join("docs");

    println!("cargo:rerun-if-changed=../../docs");

    let mut files: Vec<PathBuf> = Vec::new();
    walk(&docs_root, &mut files);

    let mut manifest = String::from(
        "/// (id, title, relpath, audience) for every embedded docs page.\n\
         pub(crate) const MANIFEST: &[(&str, &str, &str, &str)] = &[\n",
    );
    let mut loader = String::from(
        "/// Returns the embedded content of a docs page by repo-relative path.\n\
         pub(crate) fn embedded_content(rel: &str) -> Option<&'static str> {\n    Some(match rel {\n",
    );

    for abs in &files {
        let rel = abs
            .strip_prefix(&docs_root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let stem = abs
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("untitled");
        let text = fs::read_to_string(abs).unwrap_or_default();
        let title = title_of(&text, stem).replace('"', "'");
        let audience = if rel.starts_with("agent/") {
            "agent"
        } else {
            "human"
        };
        let id = rel.strip_suffix(".md").unwrap_or(&rel);

        // Stage a byte-identical copy for include_str!.
        let dest = stage.join(&rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).expect("create staged docs dir");
        }
        fs::write(&dest, text).expect("stage docs file");

        manifest.push_str(&format!(
            "    (\"{}\", \"{}\", \"{}\", \"{}\"),\n",
            id, title, rel, audience
        ));
        loader.push_str(&format!(
            "        \"{}\" => include_str!(concat!(env!(\"OUT_DIR\"), \"/docs/{}\")),\n",
            rel, rel
        ));
    }

    manifest.push_str("];\n");
    loader.push_str("        _ => return None,\n    })\n}\n");

    fs::write(out_dir.join("manifest.rs"), manifest + &loader)
        .expect("write docs manifest");
}
