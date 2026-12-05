//! `j2v templates <list|search|show|paths>` — discover, search, inspect, and
//! instantiate reusable node templates across all supported paths and built-ins.

use std::path::PathBuf;
use j2v_template::{
    category_description, category_counts, create_engine, standard_template_search_dirs,
    TemplateDiscoveryInfo, TemplateRegistry,
};
use serde_json::json;

fn print_json(value: &serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
}

/// List all available templates across all search directories and built-ins,
/// optionally filtered by category (`devices`, `layout`, `general`, …).
pub fn templates_list(project: Option<PathBuf>, category: Option<String>, json: bool) {
    let engine = create_engine();
    let all = TemplateRegistry::discover_all(project.as_deref(), &engine);
    let search_dirs = standard_template_search_dirs(project.as_deref());
    let counts = category_counts(&all);

    let filter = category
        .as_deref()
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty());
    let templates: Vec<&TemplateDiscoveryInfo> = match filter.as_deref() {
        Some(f) => all.iter().filter(|t| t.category == f).collect(),
        None => all.iter().collect(),
    };

    if let Some(f) = filter.as_deref() {
        if templates.is_empty() {
            let known: Vec<String> = counts.iter().map(|(n, _)| n.clone()).collect();
            if json {
                print_json(&json!({
                    "count": 0,
                    "category": f,
                    "categories": counts.iter().map(|(n, c)| json!({
                        "name": n,
                        "description": category_description(n),
                        "count": c
                    })).collect::<Vec<_>>(),
                    "searchPaths": search_dirs.iter().map(|(p, k)| json!({
                        "path": p.display().to_string(),
                        "source": k.to_string(),
                        "exists": p.is_dir()
                    })).collect::<Vec<_>>(),
                    "templates": Vec::<&TemplateDiscoveryInfo>::new(),
                    "suggestion": format!("Unknown or empty category '{}'. Known categories: {}", f, known.join(", "))
                }));
                return;
            }
            eprintln!("No templates in category '{}'. Known categories: {}", f, known.join(", "));
            return;
        }
    }

    if json {
        print_json(&json!({
            "count": templates.len(),
            "category": filter,
            "categories": counts.iter().map(|(n, c)| json!({
                "name": n,
                "description": category_description(n),
                "count": c
            })).collect::<Vec<_>>(),
            "searchPaths": search_dirs.iter().map(|(p, k)| json!({
                "path": p.display().to_string(),
                "source": k.to_string(),
                "exists": p.is_dir()
            })).collect::<Vec<_>>(),
            "templates": templates
        }));
        return;
    }

    match filter.as_deref() {
        Some(f) => {
            println!("Available J2V Templates [{}] ({})", f, templates.len());
            println!("{}", category_description(f));
        }
        None => println!("Available J2V Templates ({})", templates.len()),
    }
    println!();

    // Group by category in catalog order so devices/layout read as sections.
    let mut groups: Vec<(String, Vec<&TemplateDiscoveryInfo>)> = Vec::new();
    for t in &templates {
        match groups.iter_mut().find(|(c, _)| c == &t.category) {
            Some((_, items)) => items.push(*t),
            None => groups.push((t.category.clone(), vec![*t])),
        }
    }
    groups.sort_by(|a, b| {
        let order = |c: &str| match c {
            "devices" => 0,
            "layout" => 1,
            "scenes" => 2,
            "general" => 3,
            _ => 4,
        };
        order(&a.0).cmp(&order(&b.0)).then_with(|| a.0.cmp(&b.0))
    });

    for (cat, items) in &groups {
        if filter.is_none() {
            println!("[{}] — {}", cat, category_description(cat));
        }
        println!(
            "{:<14} {:<10} {:<6} {:<10} {}",
            "TAG", "SOURCE", "PROPS", "SLOTS", "DESCRIPTION"
        );
        println!("{:-<85}", "");
        for t in items {
            let slots_summary = if t.slots.is_empty() {
                "-".to_string()
            } else {
                t.slots.join(",")
            };
            println!(
                "{:<14} {:<10} {:<6} {:<10} {}",
                t.tag,
                t.source_kind.to_string(),
                t.props.len(),
                slots_summary,
                t.description
            );
        }
        println!();
    }

    println!("Tip: Run `j2v templates show <tag>` for props, slots, and snippet examples.");
    if filter.is_none() {
        println!("Tip: Run `j2v templates list --category <name>` to filter (e.g. devices, layout, scenes).");
    }
}

/// Search templates by keyword matching tag, name, description, props, and slots.
pub fn templates_search(query: String, project: Option<PathBuf>, top_k: usize, json: bool) {
    let engine = create_engine();
    let mut hits = TemplateRegistry::search(&query, project.as_deref(), &engine);
    if hits.len() > top_k {
        hits.truncate(top_k);
    }

    if json {
        print_json(&json!({
            "query": query,
            "count": hits.len(),
            "hits": hits
        }));
        return;
    }

    if hits.is_empty() {
        println!("No templates matching '{}'.", query);
        println!("Run `j2v templates list` to see all available templates.");
        return;
    }

    println!("Template Search Results for '{}' ({}):", query, hits.len());
    println!();

    for (i, t) in hits.iter().enumerate() {
        println!("{}. <{}> — {} [{}]", i + 1, t.tag, t.name, t.source_kind);
        println!("   {}", t.description);
        let prop_names: Vec<&str> = t.props.iter().map(|p| p.name.as_str()).collect();
        let props_str = if prop_names.is_empty() {
            "none".to_string()
        } else {
            prop_names.join(", ")
        };
        println!("   Props: {}", props_str);
        let slots_str = if t.slots.is_empty() {
            "none".to_string()
        } else {
            t.slots.join(", ")
        };
        println!("   Slots: {}", slots_str);
        println!("   Inspect: j2v templates show {}", t.tag);
        println!();
    }
}

/// Inspect details of a single template.
pub fn templates_show(tag: String, project: Option<PathBuf>, json: bool) {
    let engine = create_engine();
    let info = match TemplateRegistry::find_info(&tag, project.as_deref(), &engine) {
        Some(info) => info,
        None => {
            if json {
                print_json(&json!({
                    "error": format!("Template tag '{}' not found", tag),
                    "suggestion": TemplateRegistry::default().suggest(&tag)
                }));
                std::process::exit(1);
            } else {
                eprintln!("Error: Template tag '{}' not found.", tag);
                let all = TemplateRegistry::discover_all(project.as_deref(), &engine);
                let tag_names: Vec<&str> = all.iter().map(|t| t.tag.as_str()).collect();
                if let Some(sug) = j2v_template::error::best_match(&tag, &tag_names, 3) {
                    eprintln!("Did you mean: '{}'?", sug);
                }
                eprintln!("\nRun `j2v templates list` to inspect available templates.");
                std::process::exit(1);
            }
        }
    };

    if json {
        print_json(&json!(info));
        return;
    }

    println!("# Template: <{}>", info.tag);
    println!("Name        : {}", info.name);
    println!("Category    : {} — {}", info.category, category_description(&info.category));
    println!("Source      : {} ({})", info.source_kind, info.source_path);
    println!("Description : {}", info.description);
    println!();

    println!("Declared Slots ({}):", info.slots.len());
    if info.slots.is_empty() {
        println!("  (none)");
    } else {
        for slot in &info.slots {
            println!("  - \"{}\"", slot);
        }
    }
    println!();

    println!("Props ({}):", info.props.len());
    if info.props.is_empty() {
        println!("  (none)");
    } else {
        println!("  {:<16} {:<10} {:<10} {}", "NAME", "TYPE", "REQUIRED", "DEFAULT");
        println!("  {:-<60}", "");
        for p in &info.props {
            let def_str = p
                .default
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".to_string());
            println!(
                "  {:<16} {:<10} {:<10} {}",
                p.name,
                p.prop_type,
                if p.required { "yes" } else { "no" },
                def_str
            );
        }
    }
    println!();

    println!("Usage Example in project.json:");
    println!("```json");
    let mut example_obj = serde_json::Map::new();
    example_obj.insert("tag".to_string(), json!(info.tag));
    example_obj.insert("id".to_string(), json!(format!("{}_demo", info.tag)));

    let mut attrs = serde_json::Map::new();
    for p in &info.props {
        if p.required {
            attrs.insert(p.name.clone(), json!("example_value"));
        }
    }
    if !attrs.is_empty() {
        example_obj.insert("attrs".to_string(), serde_json::Value::Object(attrs));
    }

    if !info.slots.is_empty() {
        example_obj.insert(
            "children".to_string(),
            json!([
                {
                    "tag": "div",
                    "slot": info.slots[0],
                    "content": "Custom screen content here"
                }
            ]),
        );
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::Value::Object(example_obj)).unwrap());
    println!("```");
}

/// Print all template search directories and their resolution status.
pub fn templates_paths(project: Option<PathBuf>, json: bool) {
    let search_dirs = standard_template_search_dirs(project.as_deref());

    if json {
        print_json(&json!({
            "count": search_dirs.len(),
            "paths": search_dirs.iter().map(|(p, k)| json!({
                "path": p.display().to_string(),
                "source": k.to_string(),
                "exists": p.is_dir()
            })).collect::<Vec<_>>()
        }));
        return;
    }

    println!("Supported Template Search Locations:");
    println!();
    println!("{:<12} {:<8} {}", "SOURCE", "EXISTS", "PATH");
    println!("{:-<75}", "");

    for (p, k) in &search_dirs {
        println!(
            "{:<12} {:<8} {}",
            k.to_string(),
            if p.is_dir() { "yes" } else { "no" },
            p.display()
        );
    }
    println!();
    println!("Built-in fallback: yes (devices: iphone, android, desktop, computer, laptop, tablet, browser; layout: bento-grid, bento-card, bento-cards, stack, cluster; scenes: scene-split-explainer, scene-metric-monument, scene-code-walkthrough, scene-comparison-cards, scene-news-chyron, scene-quote-proof)");
}
