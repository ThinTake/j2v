use std::path::PathBuf;
use j2v_audio::{load_dotenv_dir, RoutedTtsService, TtsLanguageFilter, TtsVoiceFilter};
use j2v_types::load_project_file;
use serde_json::json;

pub fn run_voices(
    language: Option<String>,
    project: Option<PathBuf>,
    gender: Option<String>,
    model: Option<String>,
    query: Option<String>,
    list_languages: bool,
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
    let service = RoutedTtsService::from_config(app_config.get_tts_config());

    // 2. If list_languages flag is set, or if no language is specified, list supported languages
    if list_languages || language.is_none() {
        let langs = service.list_all_languages(&TtsLanguageFilter { query });

        if json {
            let output = json!({
                "defaultService": service.default_service(),
                "languageCount": langs.len(),
                "languages": langs.iter().map(|l| {
                    json!({
                        "code": l.code,
                        "name": l.name,
                        "nativeName": l.native_name,
                        "activeService": service.resolve_service_id(&l.code),
                    })
                }).collect::<Vec<_>>()
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        } else {
            println!("Supported TTS Languages ({}):", langs.len());
            println!("Default Provider: {}\n", service.default_service());
            println!("{:<10} {:<24} {:<20} {:<12}", "CODE", "LANGUAGE", "NATIVE NAME", "ACTIVE SERVICE");
            println!("{:-<70}", "");
            for l in &langs {
                let active = service.resolve_service_id(&l.code);
                println!(
                    "{:<10} {:<24} {:<20} {:<12}",
                    l.code,
                    l.name,
                    l.native_name.as_deref().unwrap_or("-"),
                    active
                );
            }
            println!("\nTip: To list voices for a language, run: j2v voices --language <code>");
        }
        return Ok(());
    }

    // 3. Language is specified: query voices for enabled provider
    let lang = language.unwrap();
    let filter = TtsVoiceFilter { gender, model, query };

    match service.list_voices_for_language(&lang, &filter) {
        Ok((provider, voices)) => {
            if json {
                let output = json!({
                    "language": lang,
                    "provider": {
                        "id": provider.id(),
                        "name": provider.name(),
                    },
                    "voiceCount": voices.len(),
                    "voices": voices
                });
                println!("{}", serde_json::to_string_pretty(&output)?);
            } else {
                println!("Active TTS Provider for '{}': {} ({})", lang, provider.name(), provider.id());
                println!("Available Voices ({}):\n", voices.len());

                if voices.is_empty() {
                    println!("  No matching voices found for the specified filters.");
                } else {
                    for v in &voices {
                        println!(
                            "  • {:<24} [{:<6}] model: {:<16} - {}",
                            v.id,
                            v.gender,
                            v.model,
                            v.name
                        );
                        if !v.description.is_empty() {
                            println!("    Description : {}", v.description);
                        }
                        if !v.use_cases.is_empty() {
                            println!("    Use Cases   : {}", v.use_cases);
                        }
                        println!();
                    }
                }
            }
            Ok(())
        }
        Err(e) => {
            if json {
                println!("{}", json!({ "error": e.to_string(), "language": lang }));
            } else {
                eprintln!("Error: {}", e);
            }
            std::process::exit(1);
        }
    }
}
