use std::time::Duration;

use super::super::registry::ResolvedService;
use super::super::types::{ResolvedTtsRequest, TtsError};

/// ElevenLabs `/text-to-speech/{voice_id}` driver using raw `reqwest`
/// (no vendor SDK, per plan decision).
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
            service.api_key_env.as_deref().unwrap_or("ELEVENLABS_API_KEY")
        ),
    })?;
    if api_key.trim().is_empty() {
        return Err(TtsError::ProviderError {
            provider: service.id.clone(),
            status: 401,
            message: format!("Empty API key for TTS service '{}'", service.id),
        });
    }

    let speed = req.pace.clamp(0.5, 2.0);
    let payload = serde_json::json!({
        "text": req.text.trim(),
        "model_id": req.model,
        "voice_settings": {
            "stability": 0.5,
            "similarity_boost": 0.75,
            "speed": speed,
        },
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(service.timeout_ms))
        .build()?;
    let url = format!(
        "{}/text-to-speech/{}",
        service.base_url.trim_end_matches('/'),
        req.voice.trim()
    );
    let response = client
        .post(&url)
        .header("xi-api-key", api_key.trim())
        .header("content-type", "application/json")
        .header("Accept", "audio/wav")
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
    let bytes = response.bytes()?;
    if bytes.is_empty() {
        return Err(TtsError::ProviderError {
            provider: service.id.clone(),
            status: 200,
            message: "Empty audio response".to_string(),
        });
    }
    Ok(bytes.to_vec())
}
