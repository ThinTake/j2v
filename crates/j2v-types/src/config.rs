use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::project::{AlignConfig, SarvamConfig, SupertonicConfig, TtsConfig};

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

        if let Some(svc) = &other.default_service {
            tts.default_service = Some(svc.clone());
        }

        for (k, v) in &other.languages {
            tts.languages.insert(k.clone(), v.clone());
        }

        if let Some(other_sarvam) = &other.sarvam {
            let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
            if let Some(val) = &other_sarvam.api_key {
                s.api_key = Some(val.clone());
            }
            if let Some(val) = &other_sarvam.base_url {
                s.base_url = Some(val.clone());
            }
            if let Some(val) = &other_sarvam.model {
                s.model = Some(val.clone());
            }
            if let Some(val) = &other_sarvam.speaker {
                s.speaker = Some(val.clone());
            }
            if let Some(val) = other_sarvam.pace {
                s.pace = Some(val);
            }
            if let Some(val) = &other_sarvam.output_audio_codec {
                s.output_audio_codec = Some(val.clone());
            }
            if let Some(val) = other_sarvam.timeout {
                s.timeout = Some(val);
            }
        }

        if let Some(other_supertonic) = &other.supertonic {
            let st = tts.supertonic.get_or_insert_with(SupertonicConfig::default);
            if let Some(val) = &other_supertonic.endpoint {
                st.endpoint = Some(val.clone());
            }
            if let Some(val) = other_supertonic.timeout {
                st.timeout = Some(val);
            }
        }

        if let Some(cd) = &other.cache_dir {
            tts.cache_dir = Some(cd.clone());
        }

        if other.no_cache {
            tts.no_cache = true;
        }

        if let Some(other_align) = &other.align {
            self.merge_align(other_align);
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
            // TTS aliases
            "tts.defaultservice" | "tts.default" | "defaultservice" => Ok("tts.defaultService".to_string()),
            "tts.cachedir" | "cachedir" => Ok("tts.cacheDir".to_string()),
            "tts.nocache" | "nocache" => Ok("tts.noCache".to_string()),

            // Sarvam aliases
            "tts.sarvam.apikey" | "sarvam.apikey" | "sarvam.key" | "sarvam_key" => {
                Ok("tts.sarvam.apiKey".to_string())
            }
            "tts.sarvam.baseurl" | "sarvam.baseurl" | "sarvam.url" | "sarvam_url" => {
                Ok("tts.sarvam.baseUrl".to_string())
            }
            "tts.sarvam.model" | "sarvam.model" => Ok("tts.sarvam.model".to_string()),
            "tts.sarvam.speaker" | "sarvam.speaker" => Ok("tts.sarvam.speaker".to_string()),
            "tts.sarvam.pace" | "sarvam.pace" => Ok("tts.sarvam.pace".to_string()),
            "tts.sarvam.outputaudiocodec" | "sarvam.codec" => {
                Ok("tts.sarvam.outputAudioCodec".to_string())
            }
            "tts.sarvam.timeout" | "sarvam.timeout" => Ok("tts.sarvam.timeout".to_string()),

            // Supertonic aliases
            "tts.supertonic.endpoint" | "supertonic.endpoint" | "supertonic.url" => {
                Ok("tts.supertonic.endpoint".to_string())
            }
            "tts.supertonic.timeout" | "supertonic.timeout" => {
                Ok("tts.supertonic.timeout".to_string())
            }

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

            // Language routing: tts.languages.<lang>
            _ if lower.starts_with("tts.languages.") => Ok(k),
            _ if lower.starts_with("languages.") => Ok(format!("tts.{}", k)),

            _ => Err(ConfigError::UnknownKey(key.to_string())),
        }
    }

    /// Sets a value by dot-notation key.
    pub fn set_value(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let norm = Self::normalize_key(key)?;
        let val_trimmed = value.trim();

        if norm.starts_with("tts.languages.") {
            let lang = norm.strip_prefix("tts.languages.").unwrap();
            let tts = self.tts.get_or_insert_with(TtsConfig::default);
            tts.languages.insert(lang.to_string(), val_trimmed.to_string());
            return Ok(());
        }

        match norm.as_str() {
            "tts.defaultService" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                tts.default_service = Some(val_trimmed.to_string());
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
            "tts.sarvam.apiKey" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                s.api_key = Some(val_trimmed.to_string());
            }
            "tts.sarvam.baseUrl" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                s.base_url = Some(val_trimmed.to_string());
            }
            "tts.sarvam.model" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                s.model = Some(val_trimmed.to_string());
            }
            "tts.sarvam.speaker" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                s.speaker = Some(val_trimmed.to_string());
            }
            "tts.sarvam.pace" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                let pace = val_trimmed.parse::<f64>().map_err(|_| ConfigError::InvalidValue {
                    key: norm.clone(),
                    message: "Expected a valid floating-point number (e.g. 1.0)".to_string(),
                })?;
                s.pace = Some(pace);
            }
            "tts.sarvam.outputAudioCodec" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                s.output_audio_codec = Some(val_trimmed.to_string());
            }
            "tts.sarvam.timeout" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let s = tts.sarvam.get_or_insert_with(SarvamConfig::default);
                let timeout = val_trimmed.parse::<u64>().map_err(|_| ConfigError::InvalidValue {
                    key: norm.clone(),
                    message: "Expected an integer milliseconds (e.g. 30000)".to_string(),
                })?;
                s.timeout = Some(timeout);
            }
            "tts.supertonic.endpoint" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let st = tts.supertonic.get_or_insert_with(SupertonicConfig::default);
                st.endpoint = Some(val_trimmed.to_string());
            }
            "tts.supertonic.timeout" => {
                let tts = self.tts.get_or_insert_with(TtsConfig::default);
                let st = tts.supertonic.get_or_insert_with(SupertonicConfig::default);
                let timeout = val_trimmed.parse::<u64>().map_err(|_| ConfigError::InvalidValue {
                    key: norm.clone(),
                    message: "Expected an integer milliseconds (e.g. 30000)".to_string(),
                })?;
                st.timeout = Some(timeout);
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

        if norm.starts_with("tts.languages.") {
            let lang = norm.strip_prefix("tts.languages.")?;
            return self.tts.as_ref()?.languages.get(lang).cloned();
        }

        match norm.as_str() {
            "tts.defaultService" => self.tts.as_ref()?.default_service.clone(),
            "tts.cacheDir" => self.tts.as_ref()?.cache_dir.clone(),
            "tts.noCache" => self.tts.as_ref().map(|t| t.no_cache.to_string()),
            "tts.sarvam.apiKey" => self.tts.as_ref()?.sarvam.as_ref()?.api_key.clone(),
            "tts.sarvam.baseUrl" => self.tts.as_ref()?.sarvam.as_ref()?.base_url.clone(),
            "tts.sarvam.model" => self.tts.as_ref()?.sarvam.as_ref()?.model.clone(),
            "tts.sarvam.speaker" => self.tts.as_ref()?.sarvam.as_ref()?.speaker.clone(),
            "tts.sarvam.pace" => self.tts.as_ref()?.sarvam.as_ref()?.pace.map(|p| p.to_string()),
            "tts.sarvam.outputAudioCodec" => {
                self.tts.as_ref()?.sarvam.as_ref()?.output_audio_codec.clone()
            }
            "tts.sarvam.timeout" => {
                self.tts.as_ref()?.sarvam.as_ref()?.timeout.map(|t| t.to_string())
            }
            "tts.supertonic.endpoint" => {
                self.tts.as_ref()?.supertonic.as_ref()?.endpoint.clone()
            }
            "tts.supertonic.timeout" => {
                self.tts.as_ref()?.supertonic.as_ref()?.timeout.map(|t| t.to_string())
            }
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

        if norm.starts_with("tts.languages.") {
            let lang = norm.strip_prefix("tts.languages.").unwrap();
            if let Some(tts) = self.tts.as_mut() {
                return Ok(tts.languages.remove(lang).is_some());
            }
            return Ok(false);
        }

        match norm.as_str() {
            "tts.defaultService" => {
                if let Some(tts) = self.tts.as_mut() {
                    return Ok(tts.default_service.take().is_some());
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
            "tts.sarvam.apiKey" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.api_key.take().is_some());
                    }
                }
            }
            "tts.sarvam.baseUrl" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.base_url.take().is_some());
                    }
                }
            }
            "tts.sarvam.model" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.model.take().is_some());
                    }
                }
            }
            "tts.sarvam.speaker" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.speaker.take().is_some());
                    }
                }
            }
            "tts.sarvam.pace" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.pace.take().is_some());
                    }
                }
            }
            "tts.sarvam.outputAudioCodec" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.output_audio_codec.take().is_some());
                    }
                }
            }
            "tts.sarvam.timeout" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(s) = tts.sarvam.as_mut() {
                        return Ok(s.timeout.take().is_some());
                    }
                }
            }
            "tts.supertonic.endpoint" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(st) = tts.supertonic.as_mut() {
                        return Ok(st.endpoint.take().is_some());
                    }
                }
            }
            "tts.supertonic.timeout" => {
                if let Some(tts) = self.tts.as_mut() {
                    if let Some(st) = tts.supertonic.as_mut() {
                        return Ok(st.timeout.take().is_some());
                    }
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
            if let Some(s) = &tts.default_service {
                pairs.push(("tts.defaultService".to_string(), s.clone()));
            }
            if let Some(c) = &tts.cache_dir {
                pairs.push(("tts.cacheDir".to_string(), c.clone()));
            }
            if tts.no_cache {
                pairs.push(("tts.noCache".to_string(), "true".to_string()));
            }
            for (lang, svc) in &tts.languages {
                pairs.push((format!("tts.languages.{}", lang), svc.clone()));
            }
            if let Some(s) = &tts.sarvam {
                if let Some(v) = &s.api_key {
                    pairs.push(("tts.sarvam.apiKey".to_string(), v.clone()));
                }
                if let Some(v) = &s.base_url {
                    pairs.push(("tts.sarvam.baseUrl".to_string(), v.clone()));
                }
                if let Some(v) = &s.model {
                    pairs.push(("tts.sarvam.model".to_string(), v.clone()));
                }
                if let Some(v) = &s.speaker {
                    pairs.push(("tts.sarvam.speaker".to_string(), v.clone()));
                }
                if let Some(v) = s.pace {
                    pairs.push(("tts.sarvam.pace".to_string(), v.to_string()));
                }
                if let Some(v) = &s.output_audio_codec {
                    pairs.push(("tts.sarvam.outputAudioCodec".to_string(), v.clone()));
                }
                if let Some(v) = s.timeout {
                    pairs.push(("tts.sarvam.timeout".to_string(), v.to_string()));
                }
            }
            if let Some(st) = &tts.supertonic {
                if let Some(v) = &st.endpoint {
                    pairs.push(("tts.supertonic.endpoint".to_string(), v.clone()));
                }
                if let Some(v) = st.timeout {
                    pairs.push(("tts.supertonic.timeout".to_string(), v.to_string()));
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
        cfg.set_value("sarvam.key", "sk_test_123").unwrap();
        cfg.set_value("supertonic.endpoint", "http://127.0.0.1:7788/v1/tts").unwrap();
        cfg.set_value("align.endpoint", "http://127.0.0.1:8000/align").unwrap();
        cfg.set_value("align.timeout", "45").unwrap();
        cfg.set_value("tts.languages.hi", "sarvam").unwrap();

        assert_eq!(cfg.get_value("tts.sarvam.apiKey").as_deref(), Some("sk_test_123"));
        assert_eq!(cfg.get_value("sarvam.key").as_deref(), Some("sk_test_123"));
        assert_eq!(
            cfg.get_value("tts.supertonic.endpoint").as_deref(),
            Some("http://127.0.0.1:7788/v1/tts")
        );
        assert_eq!(
            cfg.get_value("align.endpoint").as_deref(),
            Some("http://127.0.0.1:8000/align")
        );
        assert_eq!(cfg.get_value("align.timeoutSecs").as_deref(), Some("45"));
        assert_eq!(cfg.get_value("tts.languages.hi").as_deref(), Some("sarvam"));
    }

    #[test]
    fn test_deep_merge() {
        let mut base = J2vConfig::default();
        base.set_value("sarvam.key", "sk_base").unwrap();
        base.set_value("sarvam.model", "bulbul:v3").unwrap();
        base.set_value("align.endpoint", "http://base-align:8000").unwrap();

        let mut overlay = J2vConfig::default();
        overlay.set_value("sarvam.key", "sk_overlay").unwrap();
        overlay.set_value("supertonic.endpoint", "http://overlay-supertonic:7788").unwrap();

        base.merge_from(overlay);

        // Key should be overridden by overlay
        assert_eq!(base.get_value("sarvam.key").as_deref(), Some("sk_overlay"));
        // Model should be preserved from base
        assert_eq!(base.get_value("sarvam.model").as_deref(), Some("bulbul:v3"));
        // Align should be preserved from base
        assert_eq!(base.get_value("align.endpoint").as_deref(), Some("http://base-align:8000"));
        // Supertonic should be added from overlay
        assert_eq!(
            base.get_value("supertonic.endpoint").as_deref(),
            Some("http://overlay-supertonic:7788")
        );
    }

    #[test]
    fn test_unset_value() {
        let mut cfg = J2vConfig::default();
        cfg.set_value("sarvam.key", "sk_test").unwrap();
        assert!(cfg.unset_value("sarvam.key").unwrap());
        assert_eq!(cfg.get_value("sarvam.key"), None);
        assert!(!cfg.unset_value("sarvam.key").unwrap());
    }
}
