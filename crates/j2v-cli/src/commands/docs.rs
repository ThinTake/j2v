//! `j2v docs|nodes|styles|skill` — the same single-source knowledge as the
//! MCP docs tools, for agents running on CLI without an MCP connection.

use std::path::PathBuf;

fn print_json(value: &serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
}

// --- docs ---

pub fn docs_list(audience: Option<String>, json: bool) {
    let docs = j2v_docs::list_docs(audience.as_deref());
    if json {
        print_json(&serde_json::json!({
            "docsVersion": j2v_docs::docs_version(),
            "count": docs.len(),
            "docs": docs.iter().map(|d| serde_json::json!({
                "id": d.id, "title": d.title, "path": d.path,
                "audience": d.audience, "tokensEst": d.tokens_est,
            })).collect::<Vec<_>>(),
        }));
        return;
    }
    println!("J2V docs ({})", j2v_docs::docs_version());
    let mut last_group = String::new();
    for d in &docs {
        let group = d.id.split('/').next().unwrap_or("");
        if group != last_group {
            println!("\n[{group}]");
            last_group = group.to_string();
        }
        println!(
            "  {:<32} {} (~{} tok)",
            d.id, d.title, d.tokens_est
        );
    }
}

pub fn docs_show(id: String, section: Option<String>, max_chars: Option<usize>, json: bool) {
    match j2v_docs::get_doc(&id, section.as_deref(), max_chars) {
        Ok((doc, body, truncated)) => {
            if json {
                print_json(&serde_json::json!({
                    "id": doc.id, "title": doc.title, "path": doc.path,
                    "audience": doc.audience, "tokensEst": doc.tokens_est,
                    "truncated": truncated, "body": body,
                }));
            } else {
                println!("# {} ({})", doc.title, doc.id);
                if truncated {
                    println!("(truncated to body chars — re-run with --max-chars)");
                }
                println!();
                print!("{body}");
                if !body.ends_with('\n') {
                    println!();
                }
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

pub fn docs_search(query: String, top_k: usize, json: bool) {
    let hits = j2v_docs::search_docs(&query, top_k);
    if json {
        print_json(&serde_json::json!({
            "query": query, "count": hits.len(),
            "hits": hits.iter().map(|h| serde_json::json!({
                "id": h.id, "title": h.title, "path": h.path,
                "section": h.section,
                "score": (h.score * 100.0).round() / 100.0, "excerpt": h.excerpt,
            })).collect::<Vec<_>>(),
        }));
        return;
    }
    if hits.is_empty() {
        println!("no docs hits for '{query}' — try fewer keywords or `j2v docs list`");
        return;
    }
    for (i, h) in hits.iter().enumerate() {
        println!("{}. {} [{}] (score {:.1})", i + 1, h.title, h.id, h.score);
        if let Some(sec) = h.section.as_deref() {
            println!("   deep-jump: j2v docs show {} --section \"{sec}\"", h.id);
        }
        println!("   {}", h.excerpt.replace('\n', " "));
        println!();
    }
}

// --- nodes ---

pub fn nodes_list(query: Option<String>, json: bool) {
    let nodes = j2v_docs::list_nodes(query.as_deref());
    if json {
        print_json(&serde_json::json!({
            "count": nodes.len(),
            "nodes": nodes.iter().map(|d| serde_json::json!({
                "name": d.id.rsplit('/').next().unwrap_or(&d.id),
                "id": d.id, "title": d.title, "tokensEst": d.tokens_est,
            })).collect::<Vec<_>>(),
        }));
        return;
    }
    println!("J2V node groups:");
    for d in &nodes {
        println!(
            "  {:<20} {} (~{} tok)",
            d.id.rsplit('/').next().unwrap_or(&d.id),
            d.title,
            d.tokens_est
        );
    }
}

pub fn nodes_show(name: String, max_chars: Option<usize>, json: bool) {
    match j2v_docs::get_node(&name, max_chars) {
        Ok((doc, body, truncated)) => {
            if json {
                print_json(&serde_json::json!({
                    "name": doc.id.rsplit('/').next().unwrap_or(&doc.id),
                    "id": doc.id, "title": doc.title,
                    "tokensEst": doc.tokens_est, "truncated": truncated, "body": body,
                }));
            } else {
                println!("# {} ({})", doc.title, doc.id);
                if truncated {
                    println!("(truncated — re-run with --max-chars)");
                }
                println!();
                print!("{body}");
                if !body.ends_with('\n') {
                    println!();
                }
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

// --- styles ---

pub fn styles_list(json: bool) {
    let sections = j2v_docs::list_style_sections();
    if json {
        print_json(&serde_json::json!({
            "count": sections.len(),
            "sections": sections.iter().map(|s| serde_json::json!({
                "heading": s.heading, "preview": s.preview,
            })).collect::<Vec<_>>(),
        }));
        return;
    }
    println!("J2V CSS sections:");
    for s in &sections {
        println!("  {}", s.heading);
        if !s.preview.is_empty() {
            println!("    {}", s.preview);
        }
    }
}

pub fn styles_search(query: String, top_k: usize, json: bool) {
    let hits = j2v_docs::search_styles(&query, top_k);
    if json {
        print_json(&serde_json::json!({
            "query": query, "count": hits.len(),
            "hits": hits.iter().map(|h| serde_json::json!({
                "section": h.id, "id": h.id, "title": h.title, "path": h.path,
                "score": (h.score * 100.0).round() / 100.0, "excerpt": h.excerpt,
            })).collect::<Vec<_>>(),
        }));
        return;
    }
    if hits.is_empty() {
        println!("no style hits for '{query}'");
        return;
    }
    for (i, h) in hits.iter().enumerate() {
        println!("{}. {} (score {:.1})", i + 1, h.title, h.score);
        println!("   {}", h.excerpt.replace('\n', " "));
        println!();
    }
}

// --- skill ---

/// Default skills root, relative to the caller's working directory.
pub fn default_skills_dir() -> PathBuf {
    PathBuf::from(".agents/skills")
}

pub fn skill_install(dir: Option<PathBuf>, skill: Option<String>, force: bool, json: bool) {
    let base = dir.unwrap_or_else(default_skills_dir);
    let which = skill.unwrap_or_else(|| "all".to_string());
    match j2v_docs::install_skill_named(&base, &which, force) {
        Ok(dests) => {
            if json {
                let mut out = serde_json::json!({
                    "success": true,
                    "paths": dests.iter().map(|d| d.to_string_lossy()).collect::<Vec<_>>(),
                    "docsVersion": j2v_docs::docs_version(),
                });
                // Back-compat with the single-skill shape: `path` when exactly one.
                if let [only] = dests.as_slice() {
                    out["path"] = serde_json::json!(only.to_string_lossy());
                }
                print_json(&out);
            } else {
                for dest in &dests {
                    println!("installed skill → {}", dest.display());
                }
                println!("docs: {} (embedded — no reinstall needed for content updates)", j2v_docs::docs_version());
            }
        }
        Err(e) => {
            if json {
                print_json(&serde_json::json!({ "success": false, "error": e }));
            } else {
                eprintln!("error: {e}");
            }
            std::process::exit(1);
        }
    }
}

pub fn skill_show(skill: Option<String>, json: bool) {
    let which = skill.unwrap_or_else(|| j2v_docs::SKILL_DIR_NAME.to_string());
    match j2v_docs::skill_stub_for(&which) {
        Ok(stub) => {
            if json {
                let info = j2v_docs::skill_info(&which).map(|i| i.name).unwrap_or(&which);
                print_json(&serde_json::json!({
                    "name": info,
                    "docsVersion": j2v_docs::docs_version(),
                    "body": stub,
                }));
            } else {
                print!("{stub}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
