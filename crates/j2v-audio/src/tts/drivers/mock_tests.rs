//! Mock-HTTP tests for the three protocol drivers. No extra dev-dependencies:
//! a one-shot `TcpListener` captures the request and replays a canned response.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use j2v_types::TtsServiceKind;

use super::super::registry::ResolvedService;
use super::super::types::{ResolvedTtsRequest, TtsError};

#[derive(Debug, Default)]
struct CapturedRequest {
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_exact(stream: &mut std::net::TcpStream, n: usize, buf: &mut Vec<u8>) {
    let mut tmp = vec![0u8; n.max(1)];
    let mut read = 0;
    while read < n {
        match stream.read(&mut tmp[read..n]) {
            Ok(0) => break,
            Ok(k) => read += k,
            Err(_) => break,
        }
    }
    buf.extend_from_slice(&tmp[..read]);
}

/// Serves exactly one request, records it into `captured`, then replies.
fn serve_once(
    status: u16,
    reason: &str,
    content_type: &str,
    response_body: Vec<u8>,
    captured: Arc<Mutex<Option<CapturedRequest>>>,
) -> String {
    let reason = reason.to_string();
    let content_type = content_type.to_string();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("mock addr");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept mock conn");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .ok();
        let mut raw = Vec::new();
        let mut one = [0u8; 1];
        // Read until end of headers.
        loop {
            match stream.read(&mut one) {
                Ok(0) => break,
                Ok(_) => {
                    raw.push(one[0]);
                    if raw.len() >= 4 && &raw[raw.len() - 4..] == b"\r\n\r\n" {
                        break;
                    }
                    if raw.len() > 65536 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let head = String::from_utf8_lossy(&raw).to_string();
        let mut lines = head.lines();
        let request_line = lines.next().unwrap_or_default().to_string();
        let path = request_line.split_whitespace().nth(1).unwrap_or("").to_string();
        let mut headers = HashMap::new();
        let mut content_length = 0usize;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_string();
                if key == "content-length" {
                    content_length = val.parse().unwrap_or(0);
                }
                headers.insert(key, val);
            }
        }
        let mut req_body = Vec::new();
        if content_length > 0 {
            read_exact(&mut stream, content_length, &mut req_body);
        }
        *captured.lock().expect("capture lock") = Some(CapturedRequest { path, headers, body: req_body });
        let response = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            status,
            reason,
            content_type,
            response_body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(&response_body);
        let _ = stream.flush();
    });
    format!("http://{}", addr)
}

fn service(kind: TtsServiceKind, base_url: String, api_key: Option<String>) -> ResolvedService {
    ResolvedService {
        id: "svc".to_string(),
        kind,
        display_name: "Mock".to_string(),
        base_url,
        api_key,
        api_key_env: None,
        timeout_ms: 10_000,
        default_model: Some("m".to_string()),
        response_format: "wav".to_string(),
        pcm_sample_rate: 44_100,
        pcm_channels: 1,
        send_speed: true,
        send_language: true,
        models: HashMap::new(),
        enabled: true,
    }
}

fn req(model: &str, lang: &str, voice: &str, pace: f64, pitch: f64) -> ResolvedTtsRequest {
    ResolvedTtsRequest {
        service_id: "svc".to_string(),
        model: model.to_string(),
        text: "hello world".to_string(),
        lang: lang.to_string(),
        voice: voice.to_string(),
        pace,
        pitch,
    }
}

#[test]
fn openai_compat_posts_speech_schema_with_auth_and_clamps() {
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let base = serve_once(200, "OK", "audio/wav", b"FAKEWAV".to_vec(), captured.clone());
    let svc = service(
        TtsServiceKind::OpenaiCompatible,
        base.clone(),
        Some("openai-key".to_string()),
    );
    let out = super::openai_compat::synthesize(&svc, &req("gpt-4o-mini-tts", "en", "alloy", 9.0, 0.25))
        .expect("synthesize ok");
    assert_eq!(out, b"FAKEWAV");

    let cap = captured.lock().expect("lock").take().expect("request captured");
    assert_eq!(cap.path, "/audio/speech");
    assert_eq!(
        cap.headers.get("authorization").map(String::as_str),
        Some("Bearer openai-key")
    );
    let payload: serde_json::Value = serde_json::from_slice(&cap.body).expect("json body");
    assert_eq!(payload["model"], "gpt-4o-mini-tts");
    assert_eq!(payload["input"], "hello world");
    assert_eq!(payload["voice"], "alloy");
    assert_eq!(payload["response_format"], "wav");
    assert_eq!(payload["speed"], 4.0, "pace clamps to 4.0");
    assert_eq!(payload["lang"], "en", "lang forwarded for local daemons");
}

#[test]
fn openai_compat_pcm_response_is_wrapped_into_wav() {
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let pcm = vec![0u8; 1764]; // 10 ms of 44.1 kHz mono s16
    let base = serve_once(200, "OK", "audio/pcm", pcm.clone(), captured.clone());
    let mut svc = service(TtsServiceKind::OpenaiCompatible, base, Some("or-key".to_string()));
    svc.response_format = "pcm".to_string();
    svc.pcm_sample_rate = 44_100;
    svc.pcm_channels = 1;
    svc.send_speed = false;
    svc.send_language = false;

    let out = super::openai_compat::synthesize(&svc, &req("heygen/heygen-voice-1-turbo:free", "en", "nadine", 1.0, 0.0))
        .expect("synthesize ok");

    // Headerless PCM is wrapped so downstream WAV-only stages keep working.
    assert_eq!(&out[0..4], b"RIFF");
    assert_eq!(&out[8..12], b"WAVE");
    assert_eq!(out.len(), 44 + pcm.len());
    let reader = hound::WavReader::new(std::io::Cursor::new(out)).expect("valid wav");
    assert_eq!(reader.spec().sample_rate, 44_100);
    assert_eq!(reader.spec().channels, 1);
    assert_eq!(reader.duration(), 882);

    let cap = captured.lock().expect("lock").take().expect("request captured");
    let payload: serde_json::Value = serde_json::from_slice(&cap.body).expect("json body");
    assert_eq!(payload["response_format"], "pcm");
    assert_eq!(payload["model"], "heygen/heygen-voice-1-turbo:free");
    assert!(
        payload.get("speed").is_none(),
        "sendSpeed=false must omit speed (HeyGen rejects non-1 speed)"
    );
    assert!(
        payload.get("lang").is_none(),
        "sendLanguage=false must omit lang (strict providers reject unknown fields)"
    );
}

#[test]
fn openai_compat_keeps_wav_bytes_when_pcm_requested() {
    // Some endpoints ignore `response_format: "pcm"`; never double-wrap.
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let wav = b"RIFF\0\0\0\0WAVEfake".to_vec();
    let base = serve_once(200, "OK", "audio/wav", wav.clone(), captured);
    let mut svc = service(TtsServiceKind::OpenaiCompatible, base, None);
    svc.response_format = "pcm".to_string();
    let out = super::openai_compat::synthesize(&svc, &req("m", "en", "v", 1.0, 0.0)).expect("ok");
    assert_eq!(out, wav);
}

#[test]
fn openai_compat_provider_error_surfaces_status_and_body() {
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let base = serve_once(401, "Unauthorized", "application/json", b"{\"error\":\"bad key\"}".to_vec(), captured);
    let svc = service(TtsServiceKind::OpenaiCompatible, base, Some("bad".to_string()));
    let err = super::openai_compat::synthesize(&svc, &req("m", "en", "v", 1.0, 0.0))
        .expect_err("must fail");
    match err {
        TtsError::ProviderError { provider, status, message } => {
            assert_eq!(provider, "svc");
            assert_eq!(status, 401);
            assert!(message.contains("bad key"), "{message}");
        }
        other => panic!("expected ProviderError, got {other:?}"),
    }
}

#[test]
fn sarvam_posts_subscription_key_and_decodes_base64() {
    use base64::prelude::*;
    let wav = b"RIFF....WAVEfake".to_vec();
    let body = serde_json::json!({ "audios": [BASE64_STANDARD.encode(&wav)] })
        .to_string()
        .into_bytes();
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let base = serve_once(200, "OK", "application/json", body, captured.clone());
    let svc = service(TtsServiceKind::Sarvam, base, Some("skey".to_string()));
    let out = super::sarvam::synthesize(&svc, &req("bulbul:v4-flash", "hi", "aparna_hi_customer", 9.0, 9.0))
        .expect("synthesize ok");
    assert_eq!(out, wav);

    let cap = captured.lock().expect("lock").take().expect("request captured");
    assert_eq!(cap.path, "/text-to-speech");
    assert_eq!(
        cap.headers.get("api-subscription-key").map(String::as_str),
        Some("skey")
    );
    let payload: serde_json::Value = serde_json::from_slice(&cap.body).expect("json body");
    assert_eq!(payload["model"], "bulbul:v4-flash");
    assert_eq!(payload["speaker"], "aparna_hi_customer");
    assert_eq!(payload["language_code"], "hi-IN", "bare lang normalized");
    assert_eq!(payload["pace"], 2.0, "pace clamps to 2.0");
    assert_eq!(payload["pitch"], 0.5, "pitch clamps to 0.5");
    assert_eq!(payload["speech_sample_rate"], 48000);
}

#[test]
fn sarvam_missing_key_and_bad_payload_error() {
    // Missing key → 401 without network.
    let svc = service(TtsServiceKind::Sarvam, "http://127.0.0.1:1".to_string(), None);
    let err = super::sarvam::synthesize(&svc, &req("m", "en", "v", 1.0, 0.0)).expect_err("no key");
    assert!(matches!(err, TtsError::ProviderError { status: 401, .. }), "{err:?}");

    // 200 without audios → ProviderError.
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let base = serve_once(200, "OK", "application/json", b"{}".to_vec(), captured);
    let svc = service(TtsServiceKind::Sarvam, base, Some("k".to_string()));
    let err = super::sarvam::synthesize(&svc, &req("m", "en", "v", 1.0, 0.0)).expect_err("no audios");
    assert!(matches!(err, TtsError::ProviderError { .. }), "{err:?}");
}

#[test]
fn elevenlabs_posts_voice_url_with_xi_key_and_clamps_speed() {
    let captured: Arc<Mutex<Option<CapturedRequest>>> = Arc::new(Mutex::new(None));
    let base = serve_once(200, "OK", "audio/wav", b"MP3BYTES".to_vec(), captured.clone());
    let svc = service(TtsServiceKind::Elevenlabs, base, Some("eleven-key".to_string()));
    let out =
        super::elevenlabs::synthesize(&svc, &req("eleven_multilingual_v2", "en", "VoiceABC", 9.0, 0.0))
            .expect("synthesize ok");
    assert_eq!(out, b"MP3BYTES", "raw bytes returned as-is");

    let cap = captured.lock().expect("lock").take().expect("request captured");
    assert_eq!(cap.path, "/text-to-speech/VoiceABC");
    assert_eq!(cap.headers.get("xi-api-key").map(String::as_str), Some("eleven-key"));
    let payload: serde_json::Value = serde_json::from_slice(&cap.body).expect("json body");
    assert_eq!(payload["model_id"], "eleven_multilingual_v2");
    assert_eq!(payload["text"], "hello world");
    assert_eq!(payload["voice_settings"]["speed"], 2.0, "pace clamps to 2.0");
}
