//! `j2v icons <list|search|get|sheet>` — CLI parity for the icon MCP tools.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand, Debug, Clone)]
pub enum IconsAction {
    /// List vendored icon packs with counts, variants, and licenses
    List {
        /// Filter to one set
        #[arg(long)]
        set: Option<String>,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Search vendored icons by keyword
    Search {
        /// Search query, e.g. "terminal", "arrow left", "github"
        query: String,
        /// Icon set filter
        #[arg(long)]
        set: Option<String>,
        /// Variant filter
        #[arg(long)]
        variant: Option<String>,
        /// Maximum results (default 20, max 100)
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Result offset
        #[arg(long, default_value_t = 0)]
        offset: usize,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Get one icon as SVG and/or a paste-ready node
    Get {
        /// Icon as `set:name` (e.g. `lucide:terminal`) or bare name with --set
        icon: String,
        /// Icon set (when `icon` is a bare name)
        #[arg(long)]
        set: Option<String>,
        /// Variant
        #[arg(long)]
        variant: Option<String>,
        /// Color override (#hex, or "brand" for Simple Icons)
        #[arg(long)]
        color: Option<String>,
        /// Stroke width for stroke sets
        #[arg(long)]
        stroke_width: Option<f32>,
        /// Output format: svg, node, or json (default: svg markup to stdout)
        #[arg(long, default_value = "svg")]
        format: String,
        /// Output results in JSON format (envelope with metadata)
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Render a labeled PNG contact sheet for a query or icon list
    Sheet {
        /// Search query to preview (mutually exclusive with --icons)
        #[arg(long)]
        query: Option<String>,
        /// Explicit comma-separated `set:name` list
        #[arg(long)]
        icons: Option<String>,
        /// Icon set filter for query mode
        #[arg(long)]
        set: Option<String>,
        /// Variant filter
        #[arg(long)]
        variant: Option<String>,
        /// Max icons (default 24, max 96)
        #[arg(long, default_value_t = 24)]
        limit: usize,
        /// Grid columns (default 6)
        #[arg(long, default_value_t = 6)]
        columns: usize,
        /// Cell size in px (default 128)
        #[arg(long, default_value_t = 128)]
        size: u32,
        /// Icon color (default #E2E8F0)
        #[arg(long, default_value = "#E2E8F0")]
        color: String,
        /// Sheet background (default #0B1220)
        #[arg(long, default_value = "#0B1220")]
        background: String,
        /// Destination PNG file
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Output results in JSON format
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

fn print_json(value: &serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
}

pub fn run_icons_command(action: IconsAction) {
    match action {
        IconsAction::List { set, json } => {
            let mut sets: Vec<serde_json::Value> = j2v_icons::sets()
                .iter()
                .filter(|m| set.as_deref().map(|s| s.eq_ignore_ascii_case(m.id)).unwrap_or(true))
                .map(|m| {
                    serde_json::json!({
                        "set": m.id,
                        "title": m.title,
                        "icons": j2v_icons::count(m.id, None),
                        "variants": m.variants,
                        "defaultVariant": m.default_variant,
                        "license": m.license,
                    })
                })
                .collect();
            sets.sort_by(|a, b| a["set"].as_str().cmp(&b["set"].as_str()));
            if json {
                print_json(&serde_json::json!({ "totalIcons": j2v_icons::total_icons(), "sets": sets }));
            } else {
                println!("Vendored icon packs ({} icons):", j2v_icons::total_icons());
                for s in &sets {
                    println!(
                        "  {:<8} {:>5} icons  variants: {:<24} license: {}",
                        s["set"].as_str().unwrap_or("?"),
                        s["icons"].as_u64().unwrap_or(0),
                        s["variants"]
                            .as_array()
                            .map(|v| v.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(","))
                            .unwrap_or_default(),
                        s["license"].as_str().unwrap_or("?")
                    );
                }
            }
        }
        IconsAction::Search { query, set, variant, limit, offset, json } => {
            let limit = limit.clamp(1, 100);
            let hits = j2v_icons::search(&query, set.as_deref(), variant.as_deref(), limit, offset);
            if json {
                print_json(&serde_json::json!({
                    "query": query,
                    "count": hits.len(),
                    "offset": offset,
                    "icons": hits.iter().map(|h| serde_json::json!({
                        "set": h.icon.set, "name": h.icon.name,
                        "variant": h.icon.variant, "score": h.score,
                    })).collect::<Vec<_>>(),
                }));
            } else {
                if hits.is_empty() {
                    println!("No icons matched \"{query}\".");
                } else {
                    for h in &hits {
                        println!("  {}:{} [{}] (score {})", h.icon.set, h.icon.name, h.icon.variant, h.score);
                    }
                }
            }
        }
        IconsAction::Get { icon, set, variant, color, stroke_width, format, json } => {
            let (eff_set, eff_name) = parse_icon_arg(&icon, set.as_deref());
            let icon_res = j2v_icons::get(&eff_set, &eff_name, variant.as_deref());
            let found = match icon_res {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let color_ref = color.as_deref().unwrap_or("#FFFFFF");
            // Resolve the "brand" keyword against the pack's official hex here
            // (the render path does this in icon_node::resolve_color).
            let resolved_color: String = if color_ref.eq_ignore_ascii_case("brand") {
                match found.brand_hex {
                    Some(hex) => hex.to_string(),
                    None => {
                        eprintln!("Error: icon \"{}:{}\" has no brand color; set color explicitly.", found.set, found.name);
                        std::process::exit(1);
                    }
                }
            } else {
                color_ref.to_string()
            };
            let svg_text = j2v_icons::svg(&found, &resolved_color, stroke_width);
            if json {
                let mut node_attrs = serde_json::json!({
                    "set": found.set, "name": found.name, "variant": found.variant,
                });
                if let Some(c) = color.clone() {
                    node_attrs["color"] = serde_json::Value::String(c);
                }
                if let Some(sw) = stroke_width {
                    node_attrs["strokeWidth"] = serde_json::json!(sw);
                }
                print_json(&serde_json::json!({
                    "set": found.set, "name": found.name, "variant": found.variant,
                    "viewBox": found.view_box, "brandHex": found.brand_hex,
                    "svg": svg_text,
                    "node": { "tag": "icon", "attrs": node_attrs },
                }));
            } else if format == "node" {
                let mut node_attrs = serde_json::json!({
                    "set": found.set, "name": found.name, "variant": found.variant,
                });
                if let Some(c) = color.clone() {
                    node_attrs["color"] = serde_json::Value::String(c);
                }
                if let Some(sw) = stroke_width {
                    node_attrs["strokeWidth"] = serde_json::json!(sw);
                }
                print_json(&serde_json::json!({ "tag": "icon", "attrs": node_attrs }));
            } else {
                // `svg` (default) prints raw markup for piping into design tools.
                println!("{svg_text}");
            }
        }
        IconsAction::Sheet { query, icons, set, variant, limit, columns, size, color, background, output, json } => {
            let limit = limit.clamp(1, 96);
            let mut items: Vec<j2v_render::IconSheetItem> = Vec::new();
            if let Some(list) = icons.as_deref() {
                let variant_opt = variant.as_deref().filter(|v| !v.trim().is_empty());
                for entry in list.split(',').map(str::trim).filter(|s| !s.is_empty()).take(limit) {
                    let (prefix_set, rest) = j2v_icons::split_set_prefix(entry);
                    let (s, n): (String, String) = match prefix_set {
                        Some(p) => (p.to_string(), rest.trim().to_string()),
                        None => {
                            if let Some(colon) = entry.find(':') {
                                (entry[..colon].trim().to_string(), entry[colon + 1..].trim().to_string())
                            } else if let Some(ds) = set.as_deref() {
                                (ds.to_string(), entry.to_string())
                            } else {
                                let mut found = None;
                                for m in j2v_icons::sets() {
                                    if let Ok(ic) = j2v_icons::get(m.id, entry, variant_opt) {
                                        found = Some((ic.set.to_string(), ic.name.to_string()));
                                        break;
                                    }
                                }
                                match found {
                                    Some(p) => p,
                                    None => {
                                        eprintln!("warning: no icon matched \"{entry}\", skipping");
                                        continue;
                                    }
                                }
                            }
                        }
                    };
                    match j2v_icons::get(&s, &n, variant_opt) {
                        Ok(ic) => {
                            if color.trim().eq_ignore_ascii_case("brand") && ic.brand_hex.is_none() {
                                eprintln!("warning: \"{s}:{n}\" has no brand color, skipping");
                                continue;
                            }
                            items.push(j2v_render::IconSheetItem {
                                set: ic.set.to_string(),
                                name: ic.name.to_string(),
                                variant: ic.variant.to_string(),
                            })
                        }
                        Err(e) => eprintln!("warning: {e}, skipping"),
                    }
                }
            } else if let Some(q) = query.as_deref() {
                let brand_only = color.trim().eq_ignore_ascii_case("brand");
                for h in j2v_icons::search(q, set.as_deref(), variant.as_deref(), limit, 0) {
                    if brand_only && h.icon.brand_hex.is_none() {
                        continue;
                    }
                    items.push(j2v_render::IconSheetItem {
                        set: h.icon.set.to_string(),
                        name: h.icon.name.to_string(),
                        variant: h.icon.variant.to_string(),
                    });
                }
            } else {
                eprintln!("Error: provide either --query or --icons.");
                std::process::exit(1);
            }
            if items.is_empty() {
                eprintln!("Error: no icons matched.");
                std::process::exit(1);
            }
            let opts = j2v_render::IconSheetOptions {
                columns: columns.clamp(1, 12),
                cell: size.clamp(64, 256),
                gap: 12,
                pad: 20,
                color: color.clone(),
                background: background.clone(),
                labels: true,
            };
            let svg_cache = j2v_render::SvgCache::new();
            let png = match j2v_render::render_icon_sheet(&items, &opts, &svg_cache) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let out = output.unwrap_or_else(|| PathBuf::from(".j2v/icons-sheet.png"));
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            if let Err(e) = std::fs::write(&out, &png) {
                eprintln!("Error writing {}: {e}", out.display());
                std::process::exit(1);
            }
            if json {
                print_json(&serde_json::json!({
                    "outputPath": out.to_string_lossy(),
                    "count": items.len(), "bytes": png.len(),
                }));
            } else {
                println!("Wrote {} ({} icons, {} bytes)", out.display(), items.len(), png.len());
            }
        }
    }
}

fn parse_icon_arg<'a>(icon: &'a str, set: Option<&'a str>) -> (String, String) {
    let (prefix_set, rest) = j2v_icons::split_set_prefix(icon);
    if let Some(s) = prefix_set {
        return (s.to_string(), rest.trim().to_string());
    }
    if let Some(colon) = icon.find(':') {
        return (icon[..colon].trim().to_string(), icon[colon + 1..].trim().to_string());
    }
    (set.unwrap_or("lucide").to_string(), icon.trim().to_string())
}
