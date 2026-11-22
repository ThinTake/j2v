use base64::prelude::*;
use std::time::Duration;

use super::super::registry::ResolvedService;
use super::super::types::{ResolvedTtsRequest, TtsError};

/// Sarvam AI `/text-to-speech` driver (no hardcoded catalogs; the registry
/// supplies model/voice validation before this is called).
pub fn synthesize(
    service: &ResolvedService,
    req: &ResolvedTtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let api_key = service.api_key.as_deref().ok_or_else(|| TtsError::ProviderError {
        provider: service.id.clone(),
        status: 401,
        message: format!(
            "Missing API key for TTS service '{}'. Set tts.services.{}.apiKey or {} environment variable",
            service.id,
            service.id,
            service.api_key_env.as_deref().unwrap_or("SARVAM_API_KEY")
        ),
    })?;
    if api_key.trim().is_empty() {
        return Err(TtsError::ProviderError {
            provider: service.id.clone(),
            status: 401,
            message: format!("Empty API key for TTS service '{}'", service.id),
        });
    }

    let lang_clean = req.lang.trim().replace('_', "-");
    let lang_code = if lang_clean.contains('-') {
        lang_clean.clone()
    } else {
        format!("{}-IN", lang_clean)
    };

    let pitch = req.pitch.clamp(-0.5, 0.5);
    let pace = req.pace.clamp(0.5, 2.0);
    let payload = serde_json::json!({
        "text": req.text.trim(),
        "language_code": lang_code,
        "model": req.model,
        "speaker": req.voice,
        "pitch": pitch,
        "pace": pace,
        "loudness": 1.0,
        "speech_sample_rate": 48000,
        "enable_preprocessing": true,
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(service.timeout_ms))
        .build()?;
    let url = format!("{}/text-to-speech", service.base_url.trim_end_matches('/'));
    let response = client
        .post(&url)
        .header("api-subscription-key", api_key.trim())
        .header("content-type", "application/json")
        .body(serde_json::to_string(&payload)?)
        .send()?;
    let status = response.status();
    if !status.is_success() {
        let error_text = response.text().unwrap_or_default();
        return Err(TtsError::ProviderError {
            provider: service.id.clone(),
            status: status.as_u16(),
            message: error_text,
        });
    }
    let text = response.text()?;
    let resp_json: serde_json::Value = serde_json::from_str(&text)?;
    let audio_b64 = resp_json
        .get("audios")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .ok_or_else(|| TtsError::ProviderError {
            provider: service.id.clone(),
            status: 200,
            message: "Response missing 'audios' base64 array".to_string(),
        })?;
    let decoded = BASE64_STANDARD.decode(audio_b64.trim())?;
    Ok(decoded)
}
