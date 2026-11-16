//! `j2v sfx <list|preview>` — discover and audition procedural UI sound effects.
//!
//! `list` prints the `SFX_CATALOG` (same source the validator and MCP use).
//! `preview` synthesizes one entry at 48 kHz and writes a float WAV for
//! auditioning (default: `.j2v/sfx/<name>.wav`).

use std::collections::HashMap;
use std::path::PathBuf;

use j2v_types::{find_sfx, sfx_names, SfxSpec, SFX_CATALOG};
use serde_json::json;

fn print_json(value: &serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
}

/// List all procedural sound effects with descriptions and defaults.
pub fn sfx_list(json: bool) {
    if json {
        print_json(&json!({
            "count": SFX_CATALOG.len(),
            "effects": SFX_CATALOG.iter().map(|info| json!({
                "name": info.name,
                "aliases": info.aliases,
                "description": info.description,
                "defaultDuration": info.default_duration,
                "tags": info.tags,
            })).collect::<Vec<_>>(),
        }));
        return;
    }

    println!("Procedural UI Sound Effects ({})", SFX_CATALOG.len());
    println!();
    println!("{:<14} {:<10} {:<40} {}", "NAME", "LENGTH", "DESCRIPTION", "ALIASES");
    println!("{:-<95}", "");
    for info in SFX_CATALOG {
        println!(
            "{:<14} {:<10} {:<40} {}",
            info.name,
            format!("{:.2}s", info.default_duration),
            info.description,
            if info.aliases.is_empty() {
                "-".to_string()
            } else {
                info.aliases.join(",")
            }
        );
    }
    println!();
    println!("Author with an audio node: {{\"tag\": \"audio\", \"attrs\": {{\"sfx\": \"whoosh\"}}}}");
    println!("Audition with: j2v sfx preview <name> [-o .j2v/sfx/<name>.wav]");
}

/// Synthesize one effect and write a WAV file.
pub fn sfx_preview(name: String, pitch: Option<f32>, duration: Option<f32>, output: Option<PathBuf>, json: bool) {
    let info = match find_sfx(&name) {
        Some(info) => info,
        None => {
            let suggestion = j2v_types::suggest_sfx(&name)
                .map(|s| format!(" Did you mean '{}'?", s))
                .unwrap_or_default();
            if json {
                print_json(&json!({
                    "error": format!("Unknown sound effect '{}'.{}", name, suggestion),
                    "valid": sfx_names(),
                }));
            } else {
                eprintln!("Error: Unknown sound effect '{}'.{}", name, suggestion);
                eprintln!("Valid: {}", sfx_names().join(", "));
            }
            std::process::exit(1);
        }
    };

    let mut attrs = HashMap::new();
    attrs.insert("sfx".to_string(), serde_json::json!(info.name));
    if let Some(p) = pitch {
        attrs.insert("pitch".to_string(), serde_json::json!(p));
    }
    if let Some(d) = duration {
        attrs.insert("duration".to_string(), serde_json::json!(d));
    }
    let spec = SfxSpec::parse_attrs(&attrs).unwrap_or_else(|e| {
        if json {
            print_json(&json!({ "error": e.to_string() }));
        } else {
            eprintln!("Error: {}", e);
        }
        std::process::exit(1);
    }).expect("sfx present");
    drop(attrs);

    let sample_rate = j2v_audio::DEFAULT_SAMPLE_RATE;
    let clip = j2v_audio::sfx::synthesize(&spec, sample_rate).unwrap_or_else(|e| {
        if json {
            print_json(&json!({ "error": e.to_string() }));
        } else {
            eprintln!("Error synthesizing '{}': {}", info.name, e);
        }
        std::process::exit(1);
    });

    let out = output.unwrap_or_else(|| PathBuf::from(format!(".j2v/sfx/{}.wav", info.name)));
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    // Interleave stereo frames.
    let n = clip.frames[0].len();
    let mut samples = Vec::with_capacity(n * 2);
    for i in 0..n {
        samples.push(clip.frames[0][i]);
        samples.push(clip.frames[1].get(i).copied().unwrap_or(clip.frames[0][i]));
    }
    if let Err(e) = j2v_audio::write_stereo_f32_wav(&out, &samples, sample_rate) {
        if json {
            print_json(&json!({ "error": format!("Failed to write {}: {}", out.display(), e) }));
        } else {
            eprintln!("Error writing {}: {}", out.display(), e);
        }
        std::process::exit(1);
    }

    if json {
        print_json(&json!({
            "name": info.name,
            "file": out.display().to_string(),
            "duration": clip.duration,
            "sampleRate": sample_rate,
            "cacheKey": spec.cache_key(),
        }));
    } else {
        println!("\x1b[1;32m✓ Synthesized '{}' ({:.2}s @ {} Hz)\x1b[0m", info.name, clip.duration, sample_rate);
        println!("  File: {}", out.display());
    }
}
