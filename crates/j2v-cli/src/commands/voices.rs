use std::path::PathBuf;
use j2v_audio::{load_dotenv_dir, TtsAudioTagFilter, TtsLanguageFilter, TtsRegistry, TtsVoiceFilter};
use j2v_types::load_project_file;
use serde_json::json;

#[allow(clippy::too_many_arguments)]
pub fn run_voices(
    language: Option<String>,
    project: Option<PathBuf>,
    gender: Option<String>,
    model: Option<String>,
    service: Option<String>,
    query: Option<String>,
    list_languages: bool,
    audio_tags: bool,
    category: Option<String>,
    include_disabled: bool,
    json: bool,
    config: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let base_dir = project
        .as_ref()
        .and_then(|p| p.parent().filter(|d| !d.as_os_str().is_empty()))
        .unwrap_or_else(|| std::path::Path::new("."));
    load_dotenv_dir(base_dir);

    // 1. Resolve project configuration if project path given
    let proj = if let Some(p) = &project {
        match load_project_file(p) {
            Ok(loaded) => Some(loaded),
            Err(e) => {
                if json {
                    println!("{}", json!({ "error": format!("Failed to load project '{}': {}", p.display(), e) }));
                    std::process::exit(1);
                } else {
                    eprintln!("Warning: Failed to load project '{}': {}. Using default TTS configuration.", p.display(), e);
                    None
                }
            }
        }
    } else {
        None
    };

    let mut app_config = j2v_types::J2vConfig::load_resolved(Some(base_dir), config.as_deref());
    if let Some(proj_tts) = proj.as_ref().and_then(|p| p.get_tts_config()) {
        app_config.merge_tts(proj_tts);
    }
    let registry = TtsRegistry::from_config(app_config.get_tts_config());

    // 2a. Audio tag catalog (--audio-tags)
    if audio_tags {
        let models = registry.list_audio_tags(&TtsAudioTagFilter {
            service: service.clone(),
            model: model.clone(),
            category: category.clone(),
            query: query.clone(),
            include_disabled,
        });
        if json {
            let output = json!({
                "defaultModel": registry.default_model(),
                "modelCount": models.len(),
                "models": models,
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        } else {
            println!("TTS Models & Speech Audio Tags ({}):", models.len());
            println!(
                "Default Model: {}\n",
                registry
                    .default_model()
                    .unwrap_or("(none — set tts.defaultModel)")
            );
            for m in &models {
                let status = if m.supports_audio_tags {
                    format!("{} tag(s)", m.audio_tag_count)
                } else {
                    "audioTags: unsupported (tags stripped)".to_string()
                };
                println!("  • {}:{} [{}] — {}", m.service, m.model, m.kind, status);
                for t in &m.audio_tags {
                    let cat = t
                        .category
                        .as_deref()
                        .map(|c| format!(" ({})", c))
                        .unwrap_or_default();
                    let desc = t
                        .description
                        .as_deref()
                        .map(|d| format!(" — {}", d))
                        .unwrap_or_default();
                    println!("      {}{}{}", t.syntax, cat, desc);
                }
            }
        }
        return Ok(());
    }

    // 2b. Language catalog (default when no voice filters are given).
    let want_voices = language.is_some()
        || service.is_some()
        || model.is_some()
        || gender.is_some()
        || query.is_some();
    if list_languages || !want_voices {
        let langs = registry.list_all_languages(&TtsLanguageFilter {
            query: query.clone(),
            include_disabled,
        });

        if json {
            let output = json!({
                "defaultModel": registry.default_model(),
                "languageCount": langs.len(),
                "languages": langs.iter().map(|l| {
                    json!({
                        "code": l.code,
                        "name": l.name,
                        "nativeName": l.native_name,
                        "service": l.service,
                        "model": l.model,
                    })
                }).collect::<Vec<_>>()
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        } else {
            println!("Supported TTS Languages ({}):", langs.len());
            println!("Default Model: {}\n", registry.default_model().unwrap_or("(none — set tts.defaultModel)"));
            println!("{:<10} {:<24} {:<20} {:<24}", "CODE", "LANGUAGE", "NATIVE NAME", "SERVICE:MODEL");
            println!("{:-<82}", "");
            for l in &langs {
                println!(
                    "{:<10} {:<24} {:<20} {:<24}",
                    l.code,
                    truncate(&l.name, 24),
                    truncate(l.native_name.as_deref().unwrap_or("-"), 20),
                    format!("{}:{}", l.service, l.model),
                );
            }
            println!("\nTip: To list voices, run: j2v voices --language <code> [--service <id> --model <name>]");
        }
        return Ok(());
    }

    // 3. Voice listing with optional filters.
    let filter = TtsVoiceFilter {
        service: service.clone(),
        model: model.clone(),
        language: language.clone(),
        gender,
        query,
        include_disabled,
    };
    let voices = registry.list_voices(&filter);
    let models = registry.summarize_models_for_voices(&voices, include_disabled);
    let lang_label = language.clone().unwrap_or_default();

    if json {
        let mut service_ids: Vec<&str> = voices.iter().map(|v| v.service.as_str()).collect();
        service_ids.sort_unstable();
        service_ids.dedup();
        let services: Vec<_> = registry
            .describe_services(include_disabled)
            .into_iter()
            .filter(|s| service_ids.contains(&s.id.as_str()))
            .collect();
        let output = json!({
            "language": language,
            "service": service,
            "model": model,
            "voiceCount": voices.len(),
            "services": services,
            "models": models,
            "voices": voices
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        if service.is_some() || model.is_some() {
            println!(
                "Available Voices{} ({}):\n",
                describe_scope(&service, &model, &Some(lang_label)),
                voices.len()
            );
        } else {
            println!("Available Voices for '{}' ({}):\n", lang_label, voices.len());
        }

        if voices.is_empty() {
            println!("  No matching voices found for the specified filters.");
        } else {
            for v in &voices {
                println!(
                    "  • {:<24} [{:<6}] {}:{} - {}",
                    v.id, v.gender, v.service, v.model, v.name
                );
                if !v.description.is_empty() {
                    println!("    Description : {}", v.description);
                }
                if !v.use_cases.is_empty() {
                    println!("    Use Cases   : {}", v.use_cases);
                }
            }
        }
    }
    Ok(())
}

fn describe_scope(service: &Option<String>, model: &Option<String>, language: &Option<String>) -> String {
    let mut parts = Vec::new();
    if let Some(s) = service {
        parts.push(format!("service={}", s));
    }
    if let Some(m) = model {
        parts.push(format!("model={}", m));
    }
    if let Some(l) = language {
        if !l.is_empty() {
            parts.push(format!("language={}", l));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{}.", t)
    }
}
