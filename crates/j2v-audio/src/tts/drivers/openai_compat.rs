use std::time::Duration;

use super::super::registry::ResolvedService;
use super::super::types::{ResolvedTtsRequest, TtsError};

/// OpenAI-compatible `/audio/speech` driver.
/// Covers OpenAI, OpenRouter, local Supertonic/Kokoro endpoints.
pub fn synthesize(
    service: &ResolvedService,
    req: &ResolvedTtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let base = service.base_url.trim_end_matches('/').to_string();
    let url = format!("{}/audio/speech", base);
    let speed = req.pace.clamp(0.25, 4.0);
    let payload = serde_json::json!({
        "model": req.model,
        "input": req.text.trim(),
        "voice": req.voice,
        "response_format": "wav",
        "speed": speed,
        "lang": req.lang,
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(service.timeout_ms))
        .build()?;
    let mut call = client
        .post(&url)
        .header("content-type", "application/json");
    if let Some(key) = service.api_key.as_deref() {
        if !key.trim().is_empty() {
            call = call.header("Authorization", format!("Bearer {}", key.trim()));
        }
    }
    let response = call.body(serde_json::to_string(&payload)?).send()?;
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
