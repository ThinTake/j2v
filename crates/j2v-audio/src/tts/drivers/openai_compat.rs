use std::time::Duration;

use super::super::registry::ResolvedService;
use super::super::types::{ResolvedTtsRequest, TtsError};

/// Wraps headerless signed 16-bit little-endian PCM into a canonical 44-byte
/// RIFF/WAVE container so downstream WAV-only stages (duration probing, disk
/// cache, mixer) work unchanged.
pub fn pcm16_to_wav(pcm: &[u8], sample_rate: u32, channels: u16) -> Vec<u8> {
    const BITS: u16 = 16;
    let sample_rate = sample_rate.max(1);
    let channels = channels.max(1);
    let block_align = channels * (BITS / 8);
    let byte_rate = sample_rate.saturating_mul(block_align as u32);
    // RIFF sizes are 32-bit; truncate payload to match the chunk header.
    let data_len = u32::try_from(pcm.len()).unwrap_or(u32::MAX);
    let payload = &pcm[..data_len as usize];
    let mut out = Vec::with_capacity(44 + payload.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32.saturating_add(data_len)).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // audio format: PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&BITS.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn is_wav_bytes(bytes: &[u8]) -> bool {
    bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// OpenAI-compatible `/audio/speech` driver.
/// Covers OpenAI, OpenRouter, local Supertonic/Kokoro endpoints.
///
/// `responseFormat: "pcm"` requests headerless PCM (required by providers such
/// as HeyGen Voice, which reject `wav` and `mp3`); the raw samples are wrapped
/// into a WAV container at `pcmSampleRate` / `pcmChannels` before returning.
pub fn synthesize(
    service: &ResolvedService,
    req: &ResolvedTtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let base = service.base_url.trim_end_matches('/').to_string();
    let url = format!("{}/audio/speech", base);
    let format = service.response_format.trim().to_ascii_lowercase();

    let mut payload = serde_json::Map::new();
    payload.insert("model".to_string(), serde_json::json!(req.model));
    payload.insert("input".to_string(), serde_json::json!(req.text.trim()));
    payload.insert("voice".to_string(), serde_json::json!(req.voice));
    payload.insert("response_format".to_string(), serde_json::json!(format));
    if service.send_speed {
        let speed = req.pace.clamp(0.25, 4.0);
        payload.insert("speed".to_string(), serde_json::json!(speed));
    }
    if service.send_language && !req.lang.trim().is_empty() {
        payload.insert("lang".to_string(), serde_json::json!(req.lang));
    }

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
    let response = call
        .body(serde_json::to_string(&serde_json::Value::Object(payload))?)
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
    // Some endpoints ignore `response_format: "pcm"` and answer with a WAV
    // container; keep those bytes untouched instead of double-wrapping.
    if format == "pcm" && !is_wav_bytes(&bytes) {
        return Ok(pcm16_to_wav(
            &bytes,
            service.pcm_sample_rate,
            service.pcm_channels,
        ));
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_wrap_produces_valid_wav_header() {
        let pcm = vec![0u8; 882]; // 1 ms of 44.1 kHz mono s16
        let wav = pcm16_to_wav(&pcm, 44_100, 1);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1); // PCM
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1); // mono
        assert_eq!(
            u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
            44_100
        );
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16); // bits
        assert_eq!(wav.len(), 44 + pcm.len());
        assert_eq!(
            u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]),
            pcm.len() as u32
        );
    }

    #[test]
    fn pcm_wrap_is_readable_by_hound() {
        let pcm = vec![0u8; 44_100 * 2]; // 1 second mono s16 silence
        let wav = pcm16_to_wav(&pcm, 44_100, 1);
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).expect("valid wav");
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, 44_100);
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(reader.duration(), 44_100);
    }
}
