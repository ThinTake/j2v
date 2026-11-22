use std::path::{Path, PathBuf};
use clap::Subcommand;
use j2v_types::J2vConfig;
use serde_json::json;

#[derive(Subcommand, Debug, Clone)]
pub enum ConfigAction {
    /// Set a configuration value (e.g. j2v config set tts.services.sarvam.apiKey sk_...)
    Set {
        /// Configuration property key (e.g. tts.services.sarvam.apiKey, align.endpoint)
        key: String,

        /// Value to assign
        value: String,

        /// Save to global user configuration (default)
        #[arg(short = 'g', long, conflicts_with_all = ["local", "file"])]
        global: bool,

        /// Save to local project configuration (.j2v/config.json)
        #[arg(short = 'l', long, conflicts_with_all = ["global", "file"])]
        local: bool,

        /// Explicit target config file path
        #[arg(short = 'f', long, conflicts_with_all = ["global", "local"])]
        file: Option<PathBuf>,
    },

    /// Get a resolved configuration value
    Get {
        /// Configuration property key (e.g. tts.services.sarvam.apiKey, align.endpoint)
        key: String,

        /// Reveal secret API keys instead of masking them
        #[arg(short = 'r', long)]
        reveal: bool,

        /// Show configuration source (global, local, env)
        #[arg(short = 's', long)]
        source: bool,

        /// Explicit config file to inspect
        #[arg(short = 'f', long)]
        file: Option<PathBuf>,
    },

    /// Remove a configuration key from a config file
    Unset {
        /// Configuration property key to remove
        key: String,

        /// Remove from global user configuration (default)
        #[arg(short = 'g', long, conflicts_with_all = ["local", "file"])]
        global: bool,

        /// Remove from local project configuration (.j2v/config.json)
        #[arg(short = 'l', long, conflicts_with_all = ["global", "file"])]
        local: bool,

        /// Explicit target config file path
        #[arg(short = 'f', long, conflicts_with_all = ["global", "local"])]
        file: Option<PathBuf>,
    },

    /// List active configuration settings
    List {
        /// Output results in JSON format
        #[arg(long)]
        json: bool,

        /// Reveal secret API keys instead of masking them
        #[arg(short = 'r', long)]
        reveal: bool,

        /// Explicit config file to list
        #[arg(short = 'f', long)]
        file: Option<PathBuf>,
    },

    /// Print configuration file paths and existence status
    Path {
        /// Only show global user configuration path
        #[arg(short = 'g', long, conflicts_with = "local")]
        global: bool,

        /// Only show local project configuration path
        #[arg(short = 'l', long, conflicts_with = "global")]
        local: bool,
    },

    /// Initialize a new config file template with default service keys
    Init {
        /// Create in global user configuration location (default)
        #[arg(short = 'g', long, conflicts_with_all = ["local", "file"])]
        global: bool,

        /// Create in local project configuration location (.j2v/config.json)
        #[arg(short = 'l', long, conflicts_with_all = ["global", "file"])]
        local: bool,

        /// Explicit target file path
        #[arg(short = 'f', long, conflicts_with_all = ["global", "local"])]
        file: Option<PathBuf>,

        /// Overwrite existing file if present
        #[arg(long)]
        force: bool,
    },
}

pub fn mask_secret(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.len() >= 12 {
        format!("{}****{}", &trimmed[..4], &trimmed[trimmed.len() - 4..])
    } else {
        "****".to_string()
    }
}

pub fn is_secret_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("apikey") || lower.contains("key") || lower.contains("token") || lower.contains("secret")
}

fn determine_target_path(
    _global: bool,
    local: bool,
    file: Option<PathBuf>,
    global_override: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(f) = file {
        return Ok(f);
    }
    if local {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        return Ok(J2vConfig::local_config_path(&cwd));
    }
    if let Some(exp) = global_override {
        return Ok(exp.to_path_buf());
    }
    J2vConfig::global_config_path().ok_or_else(|| {
        "Could not determine global config directory. Use --file or --local instead.".to_string()
    })
}

pub fn run_config(
    action: ConfigAction,
    global_config_flag: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        ConfigAction::Set {
            key,
            value,
            global,
            local,
            file,
        } => {
            let path = determine_target_path(global, local, file, global_config_flag.as_deref())?;
            let mut cfg = if path.exists() {
                J2vConfig::from_file(&path).unwrap_or_default()
            } else {
                J2vConfig::default()
            };

            let norm_key = J2vConfig::normalize_key(&key)
                .map_err(|e| format!("{}", e))?;

            cfg.set_value(&key, &value)
                .map_err(|e| format!("{}", e))?;

            cfg.to_file(&path)
                .map_err(|e| format!("Failed to write config file '{}': {}", path.display(), e))?;

            let display_val = if is_secret_key(&norm_key) {
                mask_secret(&value)
            } else {
                value
            };

            println!(
                "\x1b[32m✔\x1b[0m Set '{}' = '{}' in {}",
                norm_key,
                display_val,
                path.display()
            );
        }

        ConfigAction::Get {
            key,
            reveal,
            source,
            file,
        } => {
            let norm_key = J2vConfig::normalize_key(&key)
                .map_err(|e| format!("{}", e))?;

            let (val, src) = if let Some(f) = file {
                if !f.exists() {
                    return Err(format!("Config file '{}' does not exist", f.display()).into());
                }
                let cfg = J2vConfig::from_file(&f)?;
                (cfg.get_value(&key), format!("file: {}", f.display()))
            } else {
                // Check environment variables first (highest runtime precedence)
                let env_match = match norm_key.as_str() {
                    "tts.services.sarvam.apiKey" => std::env::var("SARVAM_API_KEY").ok(),
                    "tts.services.sarvam.baseUrl" => std::env::var("SARVAM_BASE_URL").ok(),
                    "tts.services.supertonic-local.baseUrl" => std::env::var("SUPERTONIC_ENDPOINT")
                        .ok()
                        .or_else(|| std::env::var("SUPERTONIC_BASE_URL").ok()),
                    "tts.services.eleven.apiKey" | "tts.services.elevenlabs.apiKey" => std::env::var("ELEVENLABS_API_KEY").ok(),
                    "tts.services.openai.apiKey" => std::env::var("OPENAI_API_KEY").ok(),
                    "align.mode" => std::env::var("J2V_ALIGN_MODE").ok(),
                    "align.provider" => std::env::var("J2V_ALIGN_PROVIDER").ok(),
                    "align.endpoint" => std::env::var("J2V_ALIGN_ENDPOINT").ok(),
                    "align.apiKey" => std::env::var("J2V_ALIGN_API_KEY").ok(),
                    "align.timeoutSecs" => std::env::var("J2V_ALIGN_TIMEOUT").ok(),
                    _ => None,
                };

                if let Some(ev) = env_match {
                    (Some(ev), "env".to_string())
                } else {
                    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                    let local_p = J2vConfig::local_config_path(&cwd);
                    let local_val = if local_p.is_file() {
                        J2vConfig::from_file(&local_p).ok().and_then(|c| c.get_value(&key))
                    } else {
                        None
                    };

                    if let Some(lv) = local_val {
                        (Some(lv), format!("local: {}", local_p.display()))
                    } else {
                        let global_p = global_config_flag
                            .clone()
                            .or_else(J2vConfig::global_config_path);
                        let global_val = if let Some(gp) = global_p.as_ref() {
                            if gp.is_file() {
                                J2vConfig::from_file(gp).ok().and_then(|c| c.get_value(&key))
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        if let Some(gv) = global_val {
                            (Some(gv), format!("global: {}", global_p.unwrap().display()))
                        } else {
                            (None, "unset".to_string())
                        }
                    }
                }
            };

            match val {
                Some(v) => {
                    let out = if is_secret_key(&norm_key) && !reveal {
                        mask_secret(&v)
                    } else {
                        v
                    };
                    if source {
                        println!("{} ({})", out, src);
                    } else {
                        println!("{}", out);
                    }
                }
                None => {
                    eprintln!("\x1b[33m(not set)\x1b[0m");
                    std::process::exit(1);
                }
            }
        }

        ConfigAction::Unset {
            key,
            global,
            local,
            file,
        } => {
            let path = determine_target_path(global, local, file, global_config_flag.as_deref())?;
            if !path.exists() {
                println!("Config file '{}' does not exist, nothing to unset.", path.display());
                return Ok(());
            }

            let mut cfg = J2vConfig::from_file(&path)?;
            let norm_key = J2vConfig::normalize_key(&key)
                .map_err(|e| format!("{}", e))?;

            let removed = cfg.unset_value(&key)
                .map_err(|e| format!("{}", e))?;

            if removed {
                cfg.to_file(&path)?;
                println!(
                    "\x1b[32m✔\x1b[0m Removed '{}' from {}",
                    norm_key,
                    path.display()
                );
            } else {
                println!("Key '{}' was not set in {}", norm_key, path.display());
            }
        }

        ConfigAction::List { json: is_json, reveal, file } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let global_path = global_config_flag.or_else(J2vConfig::global_config_path);
            let local_path = J2vConfig::local_config_path(&cwd);

            let resolved = if let Some(ref f) = file {
                if !f.exists() {
                    return Err(format!("Config file '{}' does not exist", f.display()).into());
                }
                J2vConfig::from_file(f)?
            } else {
                J2vConfig::load_resolved(Some(&cwd), None)
            };

            if is_json {
                let mut val = serde_json::to_value(&resolved)?;
                // Mask secrets in JSON unless reveal is requested
                if !reveal {
                    if let Some(obj) = val.as_object_mut() {
                        if let Some(tts_obj) = obj.get_mut("tts").and_then(|t| t.as_object_mut()) {
                            if let Some(svcs) = tts_obj.get_mut("services").and_then(|s| s.as_object_mut()) {
                                for svc in svcs.values_mut() {
                                    if let Some(svc_obj) = svc.as_object_mut() {
                                        if let Some(k) = svc_obj.get("apiKey").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                                            svc_obj.insert("apiKey".to_string(), json!(mask_secret(&k)));
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(align_obj) = obj.get_mut("align").and_then(|a| a.as_object_mut()) {
                            if let Some(k) = align_obj.get("apiKey").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                                align_obj.insert("apiKey".to_string(), json!(mask_secret(&k)));
                            }
                        }
                    }
                }
                println!("{}", serde_json::to_string_pretty(&val)?);
            } else {
                println!("\x1b[1mJ2V Configuration\x1b[0m");
                println!("--------------------------------------------------");

                if let Some(f) = file {
                    println!("  File:   {}", f.display());
                } else {
                    let g_status = global_path
                        .as_ref()
                        .map(|p| if p.exists() { "found" } else { "not created" })
                        .unwrap_or("unavailable");
                    let l_status = if local_path.exists() { "found" } else { "not found" };

                    println!(
                        "  Global: {} ({})",
                        global_path.map(|p| p.display().to_string()).unwrap_or_else(|| "N/A".to_string()),
                        g_status
                    );
                    println!("  Local:  {} ({})", local_path.display(), l_status);
                }
                println!("--------------------------------------------------");

                let pairs = resolved.to_key_value_pairs();
                if pairs.is_empty() {
                    println!("  (No settings configured)");
                } else {
                    for (k, v) in pairs {
                        let display_val = if is_secret_key(&k) && !reveal {
                            mask_secret(&v)
                        } else {
                            v
                        };
                        println!("  \x1b[36m{:<28}\x1b[0m = {}", k, display_val);
                    }
                }
            }
        }

        ConfigAction::Path { global, local } => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let global_path = global_config_flag.or_else(J2vConfig::global_config_path);
            let local_path = J2vConfig::local_config_path(&cwd);

            if global {
                if let Some(p) = global_path {
                    println!("{}", p.display());
                } else {
                    eprintln!("Global config directory unavailable");
                    std::process::exit(1);
                }
            } else if local {
                println!("{}", local_path.display());
            } else {
                let g_str = global_path
                    .as_ref()
                    .map(|p| format!("{} ({})", p.display(), if p.exists() { "exists" } else { "not found" }))
                    .unwrap_or_else(|| "unavailable".to_string());
                let l_str = format!("{} ({})", local_path.display(), if local_path.exists() { "exists" } else { "not found" });

                println!("Global: {}", g_str);
                println!("Local:  {}", l_str);
            }
        }

        ConfigAction::Init { global, local, file, force } => {
            let path = determine_target_path(global, local, file, global_config_flag.as_deref())?;
            if path.exists() && !force {
                return Err(format!(
                    "Config file '{}' already exists. Use --force to overwrite.",
                    path.display()
                ).into());
            }

            let initial_json = json!({
                "tts": {
                    "defaultModel": "supertonic-local:supertonic-3",
                    "defaultVoice": "M1",
                    "services": {
                        "supertonic-local": {
                            "kind": "openaiCompatible",
                            "enabled": true,
                            "baseUrl": "http://127.0.0.1:7788/v1",
                            "timeoutMs": 120000,
                            "defaultModel": "supertonic-3"
                        },
                        "sarvam": {
                            "kind": "sarvam",
                            "enabled": true,
                            "apiKey": "sk_your_sarvam_api_key_here",
                            "baseUrl": "https://api.sarvam.ai",
                            "apiKeyEnv": "SARVAM_API_KEY",
                            "timeoutMs": 30000,
                            "defaultModel": "bulbul:v4-flash"
                        }
                    }
                },
                "align": {
                    "mode": "auto",
                    "endpoint": "http://127.0.0.1:8000/align",
                    "timeoutSecs": 60
                }
            });

            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() && !parent.exists() {
                    std::fs::create_dir_all(parent)?;
                }
            }

            std::fs::write(&path, serde_json::to_string_pretty(&initial_json)?)?;
            println!("\x1b[32m✔\x1b[0m Initialized config file at: {}", path.display());
        }
    }

    Ok(())
}
