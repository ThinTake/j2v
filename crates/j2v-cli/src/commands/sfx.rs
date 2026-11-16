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
/// Returns the JSON payload shared by the CLI `--json` output and the MCP
/// `preview_sfx` tool (never a binary blob — just the file path + metadata).
pub fn synthesize_to_wav(
    name: &str,
    pitch: Option<f32>,
    duration: Option<f32>,
    output: Option<PathBuf>,
) -> Result<serde_json::Value, String> {
    let info = find_sfx(name).ok_or_else(|| {
        let suggestion = j2v_types::suggest_sfx(name)
            .map(|s| format!(" Did you mean '{}'?", s))
            .unwrap_or_default();
        format!("Unknown sound effect '{}'.{} Valid: {}.", name, suggestion, sfx_names().join(", "))
    })?;

    let mut attrs = HashMap::new();
    attrs.insert("sfx".to_string(), serde_json::json!(info.name));
    if let Some(p) = pitch {
        attrs.insert("pitch".to_string(), serde_json::json!(p));
    }
    if let Some(d) = duration {
        attrs.insert("duration".to_string(), serde_json::json!(d));
    }
    let spec = SfxSpec::parse_attrs(&attrs)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Unknown sound effect '{}'.", name))?;
    drop(attrs);

    let sample_rate = j2v_audio::DEFAULT_SAMPLE_RATE;
    let clip = j2v_audio::sfx::synthesize(&spec, sample_rate).map_err(|e| e.to_string())?;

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
    j2v_audio::write_stereo_f32_wav(&out, &samples, sample_rate)
        .map_err(|e| format!("Failed to write {}: {}", out.display(), e))?;

    Ok(json!({
        "name": info.name,
        "file": out.display().to_string(),
        "duration": clip.duration,
        "sampleRate": sample_rate,
        "cacheKey": spec.cache_key(),
    }))
}

/// Synthesize one effect and write a WAV file.
pub fn sfx_preview(name: String, pitch: Option<f32>, duration: Option<f32>, output: Option<PathBuf>, json: bool) {
    match synthesize_to_wav(&name, pitch, duration, output) {
        Ok(v) => {
            if json {
                print_json(&v);
            } else {
                println!("\x1b[1;32m✓ Synthesized '{}' ({:.2}s @ {} Hz)\x1b[0m", v["name"].as_str().unwrap_or(&name), v["duration"].as_f64().unwrap_or(0.0), v["sampleRate"].as_u64().unwrap_or(0));
                println!("  File: {}", v["file"].as_str().unwrap_or(""));
            }
        }
        Err(e) => {
            if json {
                print_json(&json!({ "error": e }));
            } else {
                eprintln!("Error: {}", e);
            }
            std::process::exit(1);
        }
    }
}
