use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::project::{AlignConfig, TtsConfig};

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON deserialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Unknown configuration key '{0}'")]
    UnknownKey(String),
    #[error("Invalid value for key '{key}': {message}")]
    InvalidValue { key: String, message: String },
    #[error("Unable to determine global configuration directory")]
    NoConfigDir,
}

/// Standalone J2V application configuration (saved as JSON).
///
/// Can be stored globally (e.g. `~/.j2v/config.json` or `%APPDATA%\j2v\config.json`)
/// or locally per-project (e.g. `<project>/.j2v/config.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct J2vConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<TtsConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignConfig>,
}

/// Canonicalizes `tts.services.<id>.<field...>` preserving the service id case
/// from the caller's key while normalizing the field suffix.
fn canonical_service_key(raw: &str) -> String {
    let mut parts = raw.splitn(4, '.');
    let _tts = parts.next();
    let _services = parts.next();
    let id = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    if rest.is_empty() {
        return format!("tts.services.{}", id);
    }
    let lowered = rest.to_ascii_lowercase();
    let field = match lowered.as_str() {
        "kind" | "driver" | "protocol" => "kind",
        "displayname" | "display_name" | "name" => "displayName",
        "baseurl" | "base_url" | "endpoint" | "url" => "baseUrl",
        "apikey" | "api_key" | "key" => "apiKey",
        "apikeyenv" | "api_key_env" | "keyenv" => "apiKeyEnv",
        "timeoutms" | "timeout_ms" | "timeout" => "timeoutMs",
        "defaultmodel" | "default_model" | "model" => "defaultModel",
        "responseformat" | "response_format" | "format" | "audioformat" => "responseFormat",
        "pcmsamplerate" | "pcm_sample_rate" | "samplerate" | "sampleratehz" => "pcmSampleRate",
        "pcmchannels" | "pcm_channels" | "channels" => "pcmChannels",
        "sendspeed" | "send_speed" => "sendSpeed",
        "sendlanguage" | "send_language" | "sendlang" => "sendLanguage",
        "models" => "models",
        other => other,
    };
    format!("tts.services.{}.{}", id, field)
}

/// Builds a blank service entry for `tts.services.<id>` set/unset.
/// `kind` stays `None` so the driver is inferred from the id at load time.
fn blank_service_for(id: &str) -> crate::project::TtsServiceDefinition {
    let lower = id.trim().to_ascii_lowercase();
    let api_key_env = if lower.contains("sarvam") {
        Some("SARVAM_API_KEY".to_string())
    } else if lower.starts_with("eleven") {
        Some("ELEVENLABS_API_KEY".to_string())
    } else if lower == "openai" {
        Some("OPENAI_API_KEY".to_string())
    } else {
        None
    };
    crate::project::TtsServiceDefinition {
        kind: None,
        display_name: None,
        enabled: true,
        base_url: None,
        api_key: None,
        api_key_env,
        timeout_ms: None,
        default_model: None,
        models: Vec::new(),
        ..Default::default()
    }
}

impl J2vConfig {
    /// Returns the active align configuration, checking top-level `align`
    /// first, then nested `tts.align`.
    pub fn get_align_config(&self) -> Option<&AlignConfig> {
        self.align
            .as_ref()
            .or_else(|| self.tts.as_ref().and_then(|t| t.align.as_ref()))
    }

    /// Returns the active TTS configuration.
    pub fn get_tts_config(&self) -> Option<&TtsConfig> {
        self.tts.as_ref()
    }

    /// Deep-merges another `J2vConfig` on top of `self`.
    /// Fields in `other` that are populated take precedence over `self`.
    pub fn merge_from(&mut self, other: J2vConfig) {
        if let Some(other_tts) = other.tts {
            self.merge_tts(&other_tts);
        }
        if let Some(other_align) = other.align {
            self.merge_align(&other_align);
        }
    }

    /// Deep-merges a `TtsConfig` on top of `self.tts`.
    pub fn merge_tts(&mut self, other: &TtsConfig) {
        let tts = self.tts.get_or_insert_with(TtsConfig::default);
        tts.merge_from(other);
        if let Some(a) = &other.align {
            self.merge_align(a);
        }
    }

    /// Deep-merges an `AlignConfig` on top of `self.align`.
    pub fn merge_align(&mut self, other: &AlignConfig) {
        let align = self.align.get_or_insert_with(AlignConfig::default);

        if let Some(val) = &other.mode {
            align.mode = Some(val.clone());
        }
        if let Some(val) = &other.provider {
            align.provider = Some(val.clone());
        }
        if let Some(val) = &other.endpoint {
            align.endpoint = Some(val.clone());
        }
        if let Some(val) = &other.api_key {
            align.api_key = Some(val.clone());
        }
        if let Some(val) = &other.model_path {
            align.model_path = Some(val.clone());
        }
        if let Some(val) = &other.model_id {
            align.model_id = Some(val.clone());
        }
        if let Some(val) = other.timeout_secs {
            align.timeout_secs = Some(val);
        }
    }

    /// Determines the standard global configuration directory.
    pub fn global_config_dir() -> Option<PathBuf> {
        if let Ok(dir) = std::env::var("J2V_CONFIG_DIR") {
            let p = PathBuf::from(dir);
            if !p.as_os_str().is_empty() {
                return Some(p);
            }
        }

        #[cfg(target_os = "windows")]
        {
            if let Some(appdata) = std::env::var_os("APPDATA") {
                return Some(PathBuf::from(appdata).join("j2v"));
            }
            if let Some(userprofile) = std::env::var_os("USERPROFILE") {
                return Some(PathBuf::from(userprofile).join(".j2v"));
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
                return Some(PathBuf::from(xdg).join("j2v"));
            }
            if let Some(home) = std::env::var_os("HOME") {
                return Some(PathBuf::from(home).join(".config").join("j2v"));
            }
        }

        None
    }

    /// Returns the global configuration file path (`config.json`).
    pub fn global_config_path() -> Option<PathBuf> {
        if let Ok(path) = std::env::var("J2V_CONFIG") {
            let p = PathBuf::from(path);
            if !p.as_os_str().is_empty() {
                return Some(p);
            }
        }
        Self::global_config_dir().map(|d| d.join("config.json"))
    }

    /// Searches for an existing local config file within `base_dir`,
    /// or returns the default local location (`<base_dir>/.j2v/config.json`).
    pub fn local_config_path(base_dir: &Path) -> PathBuf {
        let dot_j2v = base_dir.join(".j2v").join("config.json");
        if dot_j2v.exists() {
            return dot_j2v;
        }
        let root_j2v = base_dir.join("j2v.config.json");
        if root_j2v.exists() {
            return root_j2v;
        }
        dot_j2v
    }

    /// Loads a config from a JSON file.
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let content = fs::read_to_string(path)?;
        let config: Self = serde_json::from_str(&content)?;
        Ok(config)
    }

    /// Saves the config to a JSON file (creating parent directories if needed).
    pub fn to_file(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent)?;
            }
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Resolves active configuration by cascading:
    /// 1. Global config file (if exists)
    /// 2. Local config file in `base_dir` (if exists and different from global)
    /// 3. Explicit config file path (if provided)
    pub fn load_resolved(base_dir: Option<&Path>, explicit_path: Option<&Path>) -> Self {
        let mut config = Self::default();

        // 1. Global configuration
        if let Some(global_path) = Self::global_config_path() {
            if global_path.is_file() {
                if let Ok(global_cfg) = Self::from_file(&global_path) {
                    config.merge_from(global_cfg);
                }
            }
        }

        // 2. Local configuration (if different from global)
        if let Some(dir) = base_dir {
            let local_path = Self::local_config_path(dir);
            if local_path.is_file() {
                let is_same = Self::global_config_path()
                    .map(|g| g == local_path)
                    .unwrap_or(false);
                if !is_same {
                    if let Ok(local_cfg) = Self::from_file(&local_path) {
                        config.merge_from(local_cfg);
                    }
                }
            }
        }

        // 3. Explicit configuration
        if let Some(exp) = explicit_path {
            if exp.is_file() {
                if let Ok(explicit_cfg) = Self::from_file(exp) {
                    config.merge_from(explicit_cfg);
                }
            }
        }

        config
    }

    /// Normalizes a config property key into its canonical dot-notation path.
    pub fn normalize_key(key: &str) -> Result<String, ConfigError> {
        let k = key.trim().replace('/', ".");
        let lower = k.to_ascii_lowercase();

        match lower.as_str() {
            // TTS top-level aliases
            "tts.defaultmodel" | "tts.model" | "tts.default" => Ok("tts.defaultModel".to_string()),
            "tts.defaultvoice" | "tts.voice" => Ok("tts.defaultVoice".to_string()),
            "tts.cachedir" | "cachedir" => Ok("tts.cacheDir".to_string()),
            "tts.nocache" | "nocache" => Ok("tts.noCache".to_string()),

            // Aligner aliases
            "align.mode" | "align_mode" => Ok("align.mode".to_string()),
            "align.provider" | "align_provider" => Ok("align.provider".to_string()),
            "align.endpoint" | "align.url" | "align_endpoint" => Ok("align.endpoint".to_string()),
            "align.apikey" | "align.key" | "align_key" => Ok("align.apiKey".to_string()),
            "align.modelpath" | "align_modelpath" => Ok("align.modelPath".to_string()),
            "align.modelid" | "align_modelid" => Ok("align.modelId".to_string()),
            "align.timeoutsecs" | "align.timeout" | "align_timeout" => {
                Ok("align.timeoutSecs".to_string())
            }

            // Generic service keys: tts.services.<id>.<field>
            // (handled case-insensitively; service id case preserved from input)
            _ if lower.starts_with("tts.services.") => Ok(canonical_service_key(&k)),
            _ if lower.starts_with("services.") => {
                Ok(canonical_service_key(&format!("tts.{}", k)))
            }

            _ => Err(ConfigError::UnknownKey(key.to_string())),
        }
    }

    /// Sets a value by dot-notation key.
    pub fn set_value(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let norm = Self::normalize_key(key)?;
        let val_trimmed = value.trim();

        if norm.starts_with("tts.services.") {
            let rest = norm.strip_prefix("tts.services.").unwrap();
            let mut parts = rest.splitn(2, '.');
            let id = parts.next().unwrap_or("").to_string();
            let field = parts.next().unwrap_or("");
            if id.is_empty() || field.is_empty() {
                return Err(ConfigError::UnknownKey(key.to_string()));
            }
            let tts = self.tts.get_or_insert_with(TtsConfig::default);
            let svc = tts
                .services
                .entry(id.clone())
                .or_insert_with(|| blank_service_for(&id));
            match field {
                "kind" => {
                    let kind = crate::project::TtsServiceKind::parse(val_trimmed).ok_or_else(|| {
                        ConfigError::InvalidValue {
                            key: norm.clone(),
                            message: "Expected 'openaiCompatible', 'sarvam', or 'elevenlabs'"
                                .to_string(),
                        }
                    })?;
                    svc.kind = Some(kind);
                }
                "displayName" => svc.display_name = Some(val_trimmed.to_string()),
                "baseUrl" => svc.base_url = Some(val_trimmed.to_string()),
                "apiKey" => svc.api_key = Some(val_trimmed.to_string()),
                "apiKeyEnv" => svc.api_key_env = Some(val_trimmed.to_string()),
                "timeoutMs" => {
                    let v = val_trimmed.parse::<u64>().map_err(|_| ConfigError::InvalidValue {
                        key: norm.clone(),
                        message: "Expected an integer milliseconds (e.g. 30000)".to_string(),
                    })?;
                    svc.timeout_ms = Some(v);
                }
                "defaultModel" => svc.default_model = Some(val_trimmed.to_string()),
                "responseFormat" => {
                    let lower = val_trimmed.to_ascii_lowercase();
                    let canonical = match lower.as_str() {
                        "wav" => "wav",
                        "mp3" => "mp3",
                        "pcm" | "pcm16" | "s16le" => "pcm",
                        other => {
                            return Err(ConfigError::InvalidValue {
                                key: norm.clone(),
                                message: format!(
                                    "invalid responseFormat '{}'. Supported formats are: 'wav', 'mp3', 'pcm'",
                                    other
                                ),
                            });
                        }
                    };
                    svc.response_format = Some(canonical.to_string());
                }
                "pcmSampleRate" => {
                    let v = val_trimmed
                        .parse::<u32>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or_else(|| ConfigError::InvalidValue {
                            key: norm.clone(),
                            message: "Expected a positive integer sample rate in Hz (e.g. 44100)"
                                .to_string(),
                        })?;
                    svc.pcm_sample_rate = Some(v);
                }
                "pcmChannels" => {
                    let v = val_trimmed
                        .parse::<u16>()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or_else(|| ConfigError::InvalidValue {
                            key: norm.clone(),
                            message: "Expected a positive integer channel count (e.g. 1)"
                                .to_string(),
                        })?;
                    svc.pcm_channels = Some(v);
                }
                "sendSpeed" => {
                    let v = val_trimmed.parse::<bool>().map_err(|_| ConfigError::InvalidValue {
                        key: norm.clone(),
                        message: "Expected 'true' or 'false'".to_string(),
                    })?;
                    svc.send_speed = Some(v);
                }
                "sendLanguage" => {
                    let v = val_trimmed.parse::<bool>().map_err(|_| ConfigError::InvalidValue {
                        key: norm.clone(),
                        message: "Expected 'true' or 'false'".to_string(),
                    })?;
                    svc.send_language = Some(v);
                }
                "enabled" => {
                    let v = val_trimmed.parse::<bool>().map_err(|_| ConfigError::InvalidValue {
                        key: norm.clone(),
                        message: "Expected 'true' or 'false'".to_string(),
                    })?;
                    svc.enabled = v;
                }
                _ => return Err(ConfigError::UnknownKey(key.to_string())),
            }
            return Ok(());
        }

        match norm.as_str() {
            "tts.defaultModel" => {
                if TtsConfig::split_model_value(val_trimmed).is_none() {
                    return Err(ConfigError::InvalidValue {
                        key: norm,
                        message: "Expected strict 'service:model' (e.g. 'sarvam:bulbul:v4-flash')".to_string(),
                    });
                }
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                tts.default_model = Some(val_trimmed.to_string());
            }
            "tts.defaultVoice" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                tts.default_voice = Some(val_trimmed.to_string());
            }
            "tts.cacheDir" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                tts.cache_dir = Some(val_trimmed.to_string());
            }
            "tts.noCache" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                tts.no_cache = val_trimmed.parse::<bool>().map_err(|_| ConfigError::InvalidValue {
                    key: norm,
                    message: "Expected 'true' or 'false'".to_string(),
                })?;
            }
            "align.mode" => {
                let lower = val_trimmed.to_ascii_lowercase();
                let canonical = match lower.as_str() {
                    "auto" => "auto",
                    "none" | "off" => "none",
                    "forced" | "required" => "forced",
                    _ => {
                        return Err(ConfigError::InvalidValue {
                            key: norm.clone(),
                            message: "Expected 'auto', 'none', or 'forced'".to_string(),
                        });
                    }
                };
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.mode = Some(canonical.to_string());
            }
            "align.provider" => {
                let canonical = match val_trimmed.to_lowercase().as_str() {
                    "http" => "http",
                    "auto" => "auto",
                    "local" => "local",
                    other => {
                        return Err(ConfigError::InvalidValue {
                            key: "align.provider".to_string(),
                            message: format!(
                                "invalid align provider '{}'. Supported providers are: 'http', 'auto'",
                                other
                            ),
                        });
                    }
                };
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.provider = Some(canonical.to_string());
            }
            "align.endpoint" => {
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.endpoint = Some(val_trimmed.to_string());
            }
            "align.apiKey" => {
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.api_key = Some(val_trimmed.to_string());
            }
            "align.modelPath" => {
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.model_path = Some(val_trimmed.to_string());
            }
            "align.modelId" => {
                let align = self.align.get_or_insert_with(AlignConfig::default);
                align.model_id = Some(val_trimmed.to_string());
            }
            "align.timeoutSecs" => {
                let align = self.align.get_or_insert_with(AlignConfig::default);
                let timeout = val_trimmed.parse::<u64>().map_err(|_| ConfigError::InvalidValue {
                    key: norm.clone(),
                    message: "Expected an integer seconds (e.g. 60)".to_string(),
                })?;
                align.timeout_secs = Some(timeout);
            }
            _ => return Err(ConfigError::UnknownKey(key.to_string())),
        }

        Ok(())
    }

    /// Gets a value by dot-notation key.
    pub fn get_value(&self, key: &str) -> Option<String> {
        let norm = Self::normalize_key(key).ok()?;

        if norm.starts_with("tts.services.") {
            let rest = norm.strip_prefix("tts.services.")?;
            let mut parts = rest.splitn(2, '.');
            let id = parts.next()?;
            let field = parts.next()?;
            let svc = self.tts.as_ref()?.services.get(id)?;
            return match field {
                "kind" => Some(svc.kind.map(|k| k.as_str().to_string()).unwrap_or_else(|| {
                    crate::project::TtsServiceKind::infer(id).as_str().to_string()
                })),
                "displayName" => svc.display_name.clone(),
                "baseUrl" => svc.base_url.clone(),
                "apiKey" => svc.api_key.clone(),
                "apiKeyEnv" => svc.api_key_env.clone(),
                "timeoutMs" => svc.timeout_ms.map(|t| t.to_string()),
                "defaultModel" => svc.default_model.clone(),
                "responseFormat" => svc.response_format.clone(),
                "pcmSampleRate" => svc.pcm_sample_rate.map(|r| r.to_string()),
                "pcmChannels" => svc.pcm_channels.map(|c| c.to_string()),
                "sendSpeed" => svc.send_speed.map(|b| b.to_string()),
                "sendLanguage" => svc.send_language.map(|b| b.to_string()),
                "enabled" => Some(svc.enabled.to_string()),
                _ => None,
            };
        }

        match norm.as_str() {
            "tts.defaultModel" => self.tts.as_ref()?.default_model.clone(),
            "tts.defaultVoice" => self.tts.as_ref()?.default_voice.clone(),
            "tts.cacheDir" => self.tts.as_ref()?.cache_dir.clone(),
            "tts.noCache" => self.tts.as_ref().map(|t| t.no_cache.to_string()),
            "align.mode" => self.get_align_config()?.mode.clone(),
            "align.provider" => self.get_align_config()?.provider.clone(),
            "align.endpoint" => self.get_align_config()?.endpoint.clone(),
            "align.apiKey" => self.get_align_config()?.api_key.clone(),
            "align.modelPath" => self.get_align_config()?.model_path.clone(),
            "align.modelId" => self.get_align_config()?.model_id.clone(),
            "align.timeoutSecs" => self.get_align_config()?.timeout_secs.map(|t| t.to_string()),
            _ => None,
        }
    }

    /// Unsets / removes a value by dot-notation key.
    /// Returns true if a value was removed.
    pub fn unset_value(&mut self, key: &str) -> Result<bool, ConfigError> {
        let norm = Self::normalize_key(key)?;

        if norm.starts_with("tts.services.") {
            let rest = norm.strip_prefix("tts.services.").unwrap();
            let mut parts = rest.splitn(2, '.');
            let id = parts.next().unwrap_or("").to_string();
            let field = parts.next().unwrap_or("").to_string();
            if let Some(tts) = self.tts.as_mut() {
                if field.is_empty() {
                    return Ok(tts.services.remove(&id).is_some());
                }
                if let Some(svc) = tts.services.get_mut(&id) {
                    let removed = match field.as_str() {
                        "kind" => svc.kind.take().is_some(),
                        "displayName" => svc.display_name.take().is_some(),
                        "baseUrl" => svc.base_url.take().is_some(),
                        "apiKey" => svc.api_key.take().is_some(),
                        "apiKeyEnv" => svc.api_key_env.take().is_some(),
                        "timeoutMs" => svc.timeout_ms.take().is_some(),
                        "defaultModel" => svc.default_model.take().is_some(),
                        "responseFormat" => svc.response_format.take().is_some(),
                        "pcmSampleRate" => svc.pcm_sample_rate.take().is_some(),
                        "pcmChannels" => svc.pcm_channels.take().is_some(),
                        "sendSpeed" => svc.send_speed.take().is_some(),
                        "sendLanguage" => svc.send_language.take().is_some(),
                        "enabled" => {
                            svc.enabled = true;
                            true
                        }
                        _ => return Err(ConfigError::UnknownKey(key.to_string())),
                    };
                    return Ok(removed);
                }
            }
            return Ok(false);
        }

        match norm.as_str() {
            "tts.defaultModel" => {
                if let Some(tts) = self.tts.as_mut() {
                    return Ok(tts.default_model.take().is_some());
                }
            }
            "tts.defaultVoice" => {
                if let Some(tts) = self.tts.as_mut() {
                    return Ok(tts.default_voice.take().is_some());
                }
            }
            "tts.cacheDir" => {
                if let Some(tts) = self.tts.as_mut() {
                    return Ok(tts.cache_dir.take().is_some());
                }
            }
            "tts.noCache" => {
                if let Some(tts) = self.tts.as_mut() {
                    tts.no_cache = false;
                    return Ok(true);
                }
            }
            "align.mode" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.mode.take().is_some());
                }
            }
            "align.provider" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.provider.take().is_some());
                }
            }
            "align.endpoint" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.endpoint.take().is_some());
                }
            }
            "align.apiKey" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.api_key.take().is_some());
                }
            }
            "align.modelPath" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.model_path.take().is_some());
                }
            }
            "align.modelId" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.model_id.take().is_some());
                }
            }
            "align.timeoutSecs" => {
                if let Some(align) = self.align.as_mut() {
                    return Ok(align.timeout_secs.take().is_some());
                }
            }
            _ => return Err(ConfigError::UnknownKey(key.to_string())),
        }

        Ok(false)
    }

    /// Returns a flat list of (canonical_key, value) pairs for display.
    pub fn to_key_value_pairs(&self) -> Vec<(String, String)> {
        let mut pairs = Vec::new();

        if let Some(tts) = &self.tts {
            if let Some(s) = &tts.default_model {
                pairs.push(("tts.defaultModel".to_string(), s.clone()));
            }
            if let Some(s) = &tts.default_voice {
                pairs.push(("tts.defaultVoice".to_string(), s.clone()));
            }
            if let Some(c) = &tts.cache_dir {
                pairs.push(("tts.cacheDir".to_string(), c.clone()));
            }
            if tts.no_cache {
                pairs.push(("tts.noCache".to_string(), "true".to_string()));
            }
            let mut ids: Vec<&String> = tts.services.keys().collect();
            ids.sort();
            for id in ids {
                let svc = &tts.services[id];
                if let Some(kind) = svc.kind {
                    pairs.push((
                        format!("tts.services.{}.kind", id),
                        kind.as_str().to_string(),
                    ));
                }
                pairs.push((
                    format!("tts.services.{}.enabled", id),
                    svc.enabled.to_string(),
                ));
                if let Some(v) = &svc.display_name {
                    pairs.push((format!("tts.services.{}.displayName", id), v.clone()));
                }
                if let Some(v) = &svc.base_url {
                    pairs.push((format!("tts.services.{}.baseUrl", id), v.clone()));
                }
                if let Some(v) = &svc.api_key_env {
                    pairs.push((format!("tts.services.{}.apiKeyEnv", id), v.clone()));
                }
                if svc.api_key.is_some() {
                    pairs.push((format!("tts.services.{}.apiKey", id), "***".to_string()));
                }
                if let Some(v) = &svc.default_model {
                    pairs.push((format!("tts.services.{}.defaultModel", id), v.clone()));
                }
                if let Some(v) = &svc.response_format {
                    pairs.push((format!("tts.services.{}.responseFormat", id), v.clone()));
                }
                if let Some(v) = svc.pcm_sample_rate {
                    pairs.push((format!("tts.services.{}.pcmSampleRate", id), v.to_string()));
                }
                if let Some(v) = svc.pcm_channels {
                    pairs.push((format!("tts.services.{}.pcmChannels", id), v.to_string()));
                }
                if let Some(v) = svc.send_speed {
                    pairs.push((format!("tts.services.{}.sendSpeed", id), v.to_string()));
                }
                if let Some(v) = svc.send_language {
                    pairs.push((format!("tts.services.{}.sendLanguage", id), v.to_string()));
                }
                if let Some(v) = svc.timeout_ms {
                    pairs.push((format!("tts.services.{}.timeoutMs", id), v.to_string()));
                }
            }
        }

        if let Some(align) = self.get_align_config() {
            if let Some(v) = &align.mode {
                pairs.push(("align.mode".to_string(), v.clone()));
            }
            if let Some(v) = &align.provider {
                pairs.push(("align.provider".to_string(), v.clone()));
            }
            if let Some(v) = &align.endpoint {
                pairs.push(("align.endpoint".to_string(), v.clone()));
            }
            if let Some(v) = &align.api_key {
                pairs.push(("align.apiKey".to_string(), v.clone()));
            }
            if let Some(v) = &align.model_path {
                pairs.push(("align.modelPath".to_string(), v.clone()));
            }
            if let Some(v) = &align.model_id {
                pairs.push(("align.modelId".to_string(), v.clone()));
            }
            if let Some(v) = align.timeout_secs {
                pairs.push(("align.timeoutSecs".to_string(), v.to_string()));
            }
        }

        pairs.sort_by(|a, b| a.0.cmp(&b.0));
        pairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_get_roundtrip() {
        let mut cfg = J2vConfig::default();
        cfg.set_value("tts.defaultModel", "sarvam:bulbul:v4-flash").unwrap();
        cfg.set_value("tts.services.sarvam.apiKey", "sk_test_123").unwrap();
        cfg.set_value("tts.services.sarvam.enabled", "false").unwrap();
        cfg.set_value("tts.services.supertonic-local.baseUrl", "http://127.0.0.1:7788/v1").unwrap();
        cfg.set_value("align.endpoint", "http://127.0.0.1:8000/align").unwrap();
        cfg.set_value("align.timeout", "45").unwrap();

        assert_eq!(cfg.get_value("tts.defaultModel").as_deref(), Some("sarvam:bulbul:v4-flash"));
        assert_eq!(cfg.get_value("tts.services.sarvam.apiKey").as_deref(), Some("sk_test_123"));
        assert_eq!(cfg.get_value("tts.services.sarvam.enabled").as_deref(), Some("false"));
        assert_eq!(
            cfg.get_value("tts.services.supertonic-local.baseUrl").as_deref(),
            Some("http://127.0.0.1:7788/v1")
        );
        assert_eq!(
            cfg.get_value("align.endpoint").as_deref(),
            Some("http://127.0.0.1:8000/align")
        );
        assert_eq!(cfg.get_value("align.timeoutSecs").as_deref(), Some("45"));
    }

    #[test]
    fn test_service_kind_set_get_unset_and_inference() {
        let mut cfg = J2vConfig::default();
        // Explicit kind round-trips.
        cfg.set_value("tts.services.eleven.kind", "elevenlabs").unwrap();
        assert_eq!(
            cfg.get_value("tts.services.eleven.kind").as_deref(),
            Some("elevenlabs")
        );
        // Omitted kind infers from the service id.
        cfg.set_value("tts.services.sarvam.apiKey", "sk_x").unwrap();
        assert_eq!(
            cfg.get_value("tts.services.sarvam.kind").as_deref(),
            Some("sarvam")
        );
        assert_eq!(
            cfg.get_value("tts.services.eleven.kind").as_deref(),
            Some("elevenlabs")
        );
        assert!(cfg.set_value("tts.services.eleven.kind", "bogus").is_err());
        // Unset restores inference.
        assert!(cfg.unset_value("tts.services.eleven.kind").unwrap());
        assert_eq!(
            cfg.get_value("tts.services.eleven.kind").as_deref(),
            Some("elevenlabs")
        );
        // Unknown keys still rejected.
        assert!(cfg.set_value("sarvam.key", "sk_legacy").is_err());
        assert!(cfg.set_value("tts.defaultService", "sarvam").is_err());
        assert!(cfg.set_value("tts.languages.hi", "sarvam").is_err());
    }

    #[test]
    fn test_default_model_requires_service_colon_model() {
        let mut cfg = J2vConfig::default();
        assert!(cfg.set_value("tts.defaultModel", "bulbul-v4").is_err());
        cfg.set_value("tts.defaultModel", "sarvam:bulbul:v3").unwrap();
        assert_eq!(cfg.get_value("tts.defaultModel").as_deref(), Some("sarvam:bulbul:v3"));
    }

    #[test]
    fn test_deep_merge() {
        let mut base = J2vConfig::default();
        base.set_value("tts.services.sarvam.apiKey", "sk_base").unwrap();
        base.set_value("tts.services.sarvam.defaultModel", "bulbul:v3").unwrap();
        base.set_value("align.endpoint", "http://base-align:8000").unwrap();

        let mut overlay = J2vConfig::default();
        overlay.set_value("tts.services.sarvam.apiKey", "sk_overlay").unwrap();
        overlay.set_value("tts.services.supertonic-local.baseUrl", "http://overlay-supertonic:7788").unwrap();

        base.merge_from(overlay);

        // Key should be overridden by overlay
        assert_eq!(base.get_value("tts.services.sarvam.apiKey").as_deref(), Some("sk_overlay"));
        // Model should be preserved from base
        assert_eq!(base.get_value("tts.services.sarvam.defaultModel").as_deref(), Some("bulbul:v3"));
        // Align should be preserved from base
        assert_eq!(base.get_value("align.endpoint").as_deref(), Some("http://base-align:8000"));
        // Supertonic should be added from overlay
        assert_eq!(
            base.get_value("tts.services.supertonic-local.baseUrl").as_deref(),
            Some("http://overlay-supertonic:7788")
        );
    }

    #[test]
    fn test_unset_value() {
        let mut cfg = J2vConfig::default();
        cfg.set_value("tts.services.sarvam.apiKey", "sk_test").unwrap();
        assert!(cfg.unset_value("tts.services.sarvam.apiKey").unwrap());
        assert_eq!(cfg.get_value("tts.services.sarvam.apiKey"), None);
        assert!(!cfg.unset_value("tts.services.sarvam.apiKey").unwrap());
    }

    #[test]
    fn test_default_catalog_loads() {
        let cfg = crate::project::default_tts_config();
        assert!(cfg.services.contains_key("sarvam"));
        assert!(cfg.services.contains_key("supertonic-local"));
        assert_eq!(cfg.default_model.as_deref(), Some("supertonic-local:supertonic-3"));
        let sarvam = &cfg.services["sarvam"];
        assert!(sarvam.models.iter().any(|m| m.name == "bulbul:v4-flash"));
        assert!(sarvam.models.iter().any(|m| m.name == "bulbul:v3"));
        let local = &cfg.services["supertonic-local"];
        assert!(local.models.iter().any(|m| m.name == "supertonic-3"));
    }

    #[test]
    fn test_service_audio_format_and_flags_roundtrip() {
        let mut cfg = J2vConfig::default();
        cfg.set_value("tts.services.heygen.responseFormat", "pcm16").unwrap();
        cfg.set_value("tts.services.heygen.pcmSampleRate", "44100").unwrap();
        cfg.set_value("tts.services.heygen.pcmChannels", "1").unwrap();
        cfg.set_value("tts.services.heygen.sendSpeed", "false").unwrap();
        cfg.set_value("tts.services.heygen.sendLanguage", "false").unwrap();

        assert_eq!(cfg.get_value("tts.services.heygen.format").as_deref(), Some("pcm"));
        assert_eq!(cfg.get_value("tts.services.heygen.sampleRate").as_deref(), Some("44100"));
        assert_eq!(cfg.get_value("tts.services.heygen.channels").as_deref(), Some("1"));
        assert_eq!(cfg.get_value("tts.services.heygen.sendSpeed").as_deref(), Some("false"));
        assert_eq!(cfg.get_value("tts.services.heygen.sendLang").as_deref(), Some("false"));

        let pairs = cfg.to_key_value_pairs();
        assert!(pairs.contains(&("tts.services.heygen.responseFormat".to_string(), "pcm".to_string())));
        assert!(pairs.contains(&("tts.services.heygen.pcmSampleRate".to_string(), "44100".to_string())));
        assert!(pairs.contains(&("tts.services.heygen.pcmChannels".to_string(), "1".to_string())));
        assert!(pairs.contains(&("tts.services.heygen.sendSpeed".to_string(), "false".to_string())));
        assert!(pairs.contains(&("tts.services.heygen.sendLanguage".to_string(), "false".to_string())));

        assert!(cfg.set_value("tts.services.heygen.responseFormat", "ogg").is_err());
        assert!(cfg.set_value("tts.services.heygen.pcmSampleRate", "0").is_err());
        assert!(cfg.set_value("tts.services.heygen.pcmChannels", "0").is_err());

        assert!(cfg.unset_value("tts.services.heygen.responseFormat").unwrap());
        assert!(cfg.unset_value("tts.services.heygen.pcmSampleRate").unwrap());
        assert!(cfg.unset_value("tts.services.heygen.pcmChannels").unwrap());
        assert!(cfg.unset_value("tts.services.heygen.sendSpeed").unwrap());
        assert!(cfg.unset_value("tts.services.heygen.sendLanguage").unwrap());
        assert_eq!(cfg.get_value("tts.services.heygen.responseFormat"), None);
        assert_eq!(cfg.get_value("tts.services.heygen.pcmSampleRate"), None);
        assert_eq!(cfg.get_value("tts.services.heygen.pcmChannels"), None);
        assert_eq!(cfg.get_value("tts.services.heygen.sendSpeed"), None);
        assert_eq!(cfg.get_value("tts.services.heygen.sendLanguage"), None);
    }
}
