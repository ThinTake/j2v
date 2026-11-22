use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use thiserror::Error;

use j2v_types::data_uri::{self, DataUri};

use audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{Fft, FixedSync, Resampler};

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Decode error for '{src}': {reason}")]
    Decode { src: String, reason: String },
    #[error("Resample error for '{src}': {reason}")]
    Resample { src: String, reason: String },
    #[error("No audio stream found in '{0}'")]
    NoAudioStream(String),
    #[error("WAV error: {0}")]
    Wav(#[from] hound::Error),
    #[error("HTTP error fetching '{src}': {reason}")]
    Http { src: String, reason: String },
}

/// Decoded PCM audio in planar `f32` (`channels × frames`), normalized to [-1, 1].
#[derive(Debug, Clone)]
pub struct AudioClip {
    /// Native sample rate of the decoded source.
    pub sample_rate: u32,
    /// Native channel count.
    pub channels: usize,
    /// Duration in seconds (`frames / sample_rate`).
    pub duration: f64,
    /// Planar samples at native rate.
    pub frames: Vec<Vec<f32>>,
}

impl AudioClip {
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty() || self.frames[0].is_empty()
    }

    pub fn num_frames(&self) -> usize {
        self.frames.first().map(|c| c.len()).unwrap_or(0)
    }

    /// Build a synthetic clip (sine) for tests and placeholders.
    pub fn sine(sample_rate: u32, channels: usize, duration_secs: f64, freq_hz: f32) -> Self {
        let n = (duration_secs * sample_rate as f64).round() as usize;
        let frames = (0..channels)
            .map(|_| {
                (0..n)
                    .map(|i| {
                        let t = i as f32 / sample_rate as f32;
                        (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.5
                    })
                    .collect()
            })
            .collect();
        Self {
            sample_rate,
            channels,
            duration: duration_secs,
            frames,
        }
    }

    /// Build a constant-value clip for tests.
    pub fn constant(sample_rate: u32, channels: usize, duration_secs: f64, value: f32) -> Self {
        let n = (duration_secs * sample_rate as f64).round() as usize;
        Self {
            sample_rate,
            channels,
            duration: duration_secs,
            frames: vec![vec![value; n]; channels],
        }
    }
}

/// Content-addressed PCM cache. Mirrors `VideoCache` / `ImageCache`:
/// decode once, resample once, mix many times.
#[derive(Default)]
pub struct AudioCache {
    base_dir: Option<PathBuf>,
    native: Mutex<HashMap<String, AudioClip>>,
    resampled: Mutex<HashMap<String, AudioClip>>,
}

impl AudioCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            base_dir: Some(base_dir.as_ref().to_path_buf()),
            native: Mutex::new(HashMap::new()),
            resampled: Mutex::new(HashMap::new()),
        }
    }

    pub fn resolve_path(&self, src: &str) -> String {
        if src.starts_with("http://") || src.starts_with("https://") {
            src.to_string()
        } else if let Some(ref base) = self.base_dir {
            let candidate = base.join(src);
            if candidate.exists() {
                return candidate.to_string_lossy().to_string();
            }
            src.to_string()
        } else {
            src.to_string()
        }
    }

    /// Insert a pre-built clip (tests, synthesized placeholders).
    pub fn insert(&self, src: &str, clip: AudioClip) {
        if let Ok(mut map) = self.native.lock() {
            map.insert(src.to_string(), clip);
        }
    }

    /// Native-rate decoded clip, loading from disk / HTTP on first use.
    pub fn get_native(&self, src: &str) -> Result<AudioClip, AudioError> {
        {
            let map = self.native.lock().map_err(|e| AudioError::Decode {
                src: src.to_string(),
                reason: e.to_string(),
            })?;
            if let Some(clip) = map.get(src) {
                return Ok(clip.clone());
            }
        }
        let path = self.resolve_path(src);
        let clip = decode_source(&path)?;
        if let Ok(mut map) = self.native.lock() {
            map.insert(src.to_string(), clip.clone());
        }
        Ok(clip)
    }

    /// Stereo clip at `target_rate`. Decodes once, resamples once per source.
    /// Mono is duplicated to both channels; >2 channels keep the first two.
    pub fn get_stereo(&self, src: &str, target_rate: u32) -> Result<AudioClip, AudioError> {
        let key = format!("{}@{}", src, target_rate);
        {
            let map = self.resampled.lock().map_err(|e| AudioError::Resample {
                src: src.to_string(),
                reason: e.to_string(),
            })?;
            if let Some(clip) = map.get(&key) {
                return Ok(clip.clone());
            }
        }
        let native = self.get_native(src)?;
        let stereo = to_stereo_48k(&native, target_rate, src)?;
        if let Ok(mut map) = self.resampled.lock() {
            map.insert(key, stereo.clone());
        }
        Ok(stereo)
    }

    /// Synthesized procedural clip, cached by spec. Generates directly at
    /// `target_rate` (no resample step); one cache entry per unique spec per
    /// render, so 200 typing ticks cost one synthesis.
    pub fn get_or_synth_sfx(
        &self,
        spec: &j2v_types::SfxSpec,
        target_rate: u32,
    ) -> Result<AudioClip, AudioError> {
        let key = format!("{}@{}", spec.cache_key(), target_rate);
        {
            let map = self.resampled.lock().map_err(|e| AudioError::Resample {
                src: format!("sfx:{}", spec.name),
                reason: e.to_string(),
            })?;
            if let Some(clip) = map.get(&key) {
                return Ok(clip.clone());
            }
        }
        let clip = crate::sfx::synthesize(spec, target_rate).map_err(|e| AudioError::Decode {
            src: format!("sfx:{}", spec.name),
            reason: e.to_string(),
        })?;
        if let Ok(mut map) = self.resampled.lock() {
            map.insert(key, clip.clone());
        }
        Ok(clip)
    }

    /// Duration of a source without forcing a resample. Returns `None` when
    /// the file cannot be decoded (caller treats it as silent).
    pub fn probe_duration(&self, src: &str) -> Option<f64> {
        self.get_native(src).ok().map(|c| c.duration)
    }

    /// True when the source decodes to at least one non-empty channel.
    /// Video files without an audio track report `false` so the mixer can
    /// skip their segments silently.
    pub fn has_audio(&self, src: &str) -> bool {
        self.probe_audio(src).unwrap_or(false)
    }

    /// Like [`Self::has_audio`], but keeps a missing audio track distinct
    /// from a real load/decode failure: `Ok(false)` means the container was
    /// read successfully but carries no audio (normal for video-only assets),
    /// while `Err` means the source is missing or undecodable.
    pub fn probe_audio(&self, src: &str) -> Result<bool, AudioError> {
        classify_audio(self.get_native(src))
    }
}

fn classify_audio(result: Result<AudioClip, AudioError>) -> Result<bool, AudioError> {
    match result {
        Ok(clip) => Ok(!clip.is_empty()),
        // Expected for video-only sources: not a warning, just no segment.
        Err(AudioError::NoAudioStream(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

fn read_source_bytes(path: &str) -> Result<Vec<u8>, AudioError> {
    if data_uri::is_data_uri(path) {
        data_uri::decode(path).map_err(|e| AudioError::Decode {
            src: "data:...".to_string(),
            reason: e.to_string(),
        })
    } else if path.starts_with("http://") || path.starts_with("https://") {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| AudioError::Http {
                src: path.to_string(),
                reason: format!("Client build error: {}", e),
            })?;
        let resp = client.get(path).send().map_err(|e| AudioError::Http {
            src: path.to_string(),
            reason: e.to_string(),
        })?;
        if !resp.status().is_success() {
            return Err(AudioError::Http {
                src: path.to_string(),
                reason: format!("HTTP status {}", resp.status()),
            });
        }
        resp.bytes()
            .map(|b| b.to_vec())
            .map_err(|e| AudioError::Http {
                src: path.to_string(),
                reason: e.to_string(),
            })
    } else {
        std::fs::read(path).map_err(AudioError::Io)
    }
}

/// Decode any Symphonia-supported container (WAV, MP3, AAC/M4A, OGG Vorbis,
/// FLAC, ALAC, WebM/MP4 audio tracks) to planar `f32` at native rate.
/// Decoding a lossy source is bit-exact to the codec spec — the single
/// decode in the whole pipeline, so there is no generation loss before this.
fn decode_source(path: &str) -> Result<AudioClip, AudioError> {
    let bytes = read_source_bytes(path)?;
    let hint = hint_extension_for_path(path);
    decode_audio_bytes(&bytes, hint.as_deref(), path)
}

fn hint_extension_for_path(path: &str) -> Option<String> {
    if let Ok(uri) = DataUri::parse(path) {
        if let Some(mime) = uri.media_type {
            let m = mime.to_lowercase();
            if m.contains("wav") {
                return Some("wav".to_string());
            } else if m.contains("mp3") || m.contains("mpeg") {
                return Some("mp3".to_string());
            } else if m.contains("ogg") {
                return Some("ogg".to_string());
            } else if m.contains("flac") {
                return Some("flac".to_string());
            } else if m.contains("aac") || m.contains("m4a") {
                return Some("aac".to_string());
            }
        }
        return None;
    }
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_string())
}

/// Decode raw audio bytes (WAV, MP3, AAC/M4A, OGG, FLAC, …) to planar `f32`
/// at native rate. When `hint_ext` is `None`, Symphonia sniffs the container
/// from content alone, which also handles MP3 bytes stored under a `.wav`
/// cache path. Used to normalize non-WAV TTS responses to WAV before caching.
pub fn decode_audio_bytes(
    bytes: &[u8],
    hint_ext: Option<&str>,
    src: &str,
) -> Result<AudioClip, AudioError> {
    let cursor = Box::new(Cursor::new(bytes.to_vec()));
    let mss = MediaSourceStream::new(cursor, Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = hint_ext {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| AudioError::Decode {
            src: src.to_string(),
            reason: format!("probe failed: {}", e),
        })?;
    let mut format = probed;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| AudioError::NoAudioStream(src.to_string()))?;
    let track_id = track.id;
    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| AudioError::NoAudioStream(src.to_string()))?
        .clone();

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
        .map_err(|e| AudioError::Decode {
            src: src.to_string(),
            reason: format!("decoder creation failed: {}", e),
        })?;

    let mut channels: Vec<Vec<f32>> = Vec::new();
    let mut sample_rate: u32 = 0;

    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => {
                return Err(AudioError::Decode {
                    src: src.to_string(),
                    reason: format!("packet read failed: {}", e),
                });
            }
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::IoError(_)) => continue,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => {
                return Err(AudioError::Decode {
                    src: src.to_string(),
                    reason: format!("decode failed: {}", e),
                });
            }
        };

        let spec = decoded.spec();
        sample_rate = spec.rate();
        let n_ch = spec.channels().count();
        let mut interleaved = vec![0.0f32; decoded.samples_interleaved().max(n_ch)];
        decoded.copy_to_slice_interleaved(&mut interleaved);
        let n_frames = interleaved.len() / n_ch.max(1);
        if channels.len() != n_ch {
            channels = vec![Vec::new(); n_ch];
        }
        for (i, s) in interleaved.iter().enumerate() {
            channels[i % n_ch].push(*s);
        }
        let _ = n_frames;
    }

    if channels.is_empty() || sample_rate == 0 {
        return Err(AudioError::NoAudioStream(src.to_string()));
    }
    let duration = channels[0].len() as f64 / sample_rate as f64;
    Ok(AudioClip {
        sample_rate,
        channels: channels.len(),
        duration,
        frames: channels,
    })
}

/// Convert any native clip to stereo at `target_rate`.
/// Same-rate clips go through channel mapping only (bit-transparent);
/// rate changes use rubato's FFT sinc resampler — the single resample in
/// the pipeline, so there is no cumulative resampling distortion.
fn to_stereo_48k(clip: &AudioClip, target_rate: u32, src: &str) -> Result<AudioClip, AudioError> {
    let stereo_native: Vec<Vec<f32>> = match clip.channels {
        0 => {
            return Err(AudioError::Decode {
                src: src.to_string(),
                reason: "clip has no channels".to_string(),
            });
        }
        1 => vec![clip.frames[0].clone(), clip.frames[0].clone()],
        _ => vec![clip.frames[0].clone(), clip.frames[1].clone()],
    };

    if clip.sample_rate == target_rate {
        let duration = stereo_native[0].len() as f64 / target_rate as f64;
        return Ok(AudioClip {
            sample_rate: target_rate,
            channels: 2,
            duration,
            frames: stereo_native,
        });
    }

    let mut resampler = Fft::<f32>::new(
        clip.sample_rate as usize,
        target_rate as usize,
        1024,
        2,
        FixedSync::Both,
    )
    .map_err(|e| AudioError::Resample {
        src: src.to_string(),
        reason: e.to_string(),
    })?;
    let frames_in = stereo_native[0].len();
    let input = SequentialSliceOfVecs::new(&stereo_native, 2, frames_in).map_err(|e| AudioError::Resample {
        src: src.to_string(),
        reason: e.to_string(),
    })?;
    let output = resampler.process_all(&input, frames_in, None).map_err(|e| AudioError::Resample {
        src: src.to_string(),
        reason: e.to_string(),
    })?;

    use audioadapter::Adapter;
    let out_frames = output.frames();
    let mut frames = vec![Vec::with_capacity(out_frames); 2];
    for ch in 0..2 {
        for fr in 0..out_frames {
            frames[ch].push(output.read_sample(ch, fr).unwrap_or(0.0));
        }
    }
    let duration = out_frames as f64 / target_rate as f64;
    Ok(AudioClip {
        sample_rate: target_rate,
        channels: 2,
        duration,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_wav(path: &std::path::Path, sample_rate: u32, samples: &[f32]) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn test_decode_wav_roundtrip_is_bit_transparent() {
        let dir = std::env::temp_dir().join("j2v_audio_decode");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("sine.wav");
        let sr = 44100u32;
        let clip = AudioClip::sine(sr, 1, 0.1, 440.0);
        write_wav(&path, sr, &clip.frames[0]);

        let cache = AudioCache::new();
        let decoded = cache
            .get_native(&path.to_string_lossy())
            .expect("decode wav");
        assert_eq!(decoded.sample_rate, sr);
        assert_eq!(decoded.channels, 1);
        // 32-bit float WAV round-trip must be sample-exact.
        assert_eq!(decoded.frames[0].len(), clip.frames[0].len());
        for (a, b) in decoded.frames[0].iter().zip(clip.frames[0].iter()) {
            assert!((a - b).abs() < 1e-6, "sample mismatch {} vs {}", a, b);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_decode_wav_data_uri_base64_and_percent_encoded() {
        let dir = std::env::temp_dir().join("j2v_audio_data_uri");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("sine.wav");
        let sr = 44100u32;
        let clip = AudioClip::sine(sr, 1, 0.05, 440.0);
        write_wav(&path, sr, &clip.frames[0]);
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let cache = AudioCache::new();
        let decoded = cache
            .get_native(&format!("data:audio/wav;base64,{}", b64))
            .expect("base64 WAV data URI");
        assert_eq!(decoded.sample_rate, sr);
        assert_eq!(decoded.frames[0].len(), clip.frames[0].len());

        let mut percent = String::from("data:audio/wav,");
        for byte in &bytes {
            percent.push_str(&format!("%{:02X}", byte));
        }
        let decoded = cache
            .get_native(&percent)
            .expect("percent-encoded WAV data URI");
        assert_eq!(decoded.sample_rate, sr);
        assert_eq!(decoded.frames[0].len(), clip.frames[0].len());
    }

    #[test]
    fn test_mono_duplicated_to_stereo() {
        let cache = AudioCache::new();
        cache.insert("m", AudioClip::constant(48000, 1, 0.05, 0.25));
        let stereo = cache.get_stereo("m", 48000).unwrap();
        assert_eq!(stereo.channels, 2);
        assert_eq!(stereo.frames[0], stereo.frames[1]);
    }

    #[test]
    fn test_same_rate_is_channel_map_only() {
        let cache = AudioCache::new();
        cache.insert("s", AudioClip::constant(48000, 2, 0.05, 0.3));
        let stereo = cache.get_stereo("s", 48000).unwrap();
        assert!(stereo.frames[0].iter().all(|&s| (s - 0.3).abs() < 1e-7));
    }

    #[test]
    fn test_resample_44100_to_48000_preserves_duration() {
        let cache = AudioCache::new();
        cache.insert("r", AudioClip::sine(44100, 1, 1.0, 440.0));
        let stereo = cache.get_stereo("r", 48000).unwrap();
        assert_eq!(stereo.sample_rate, 48000);
        assert!((stereo.duration - 1.0).abs() < 0.01, "duration {}", stereo.duration);
        // Resampled sine must still carry energy (not silence / not blown out).
        let rms: f32 =
            stereo.frames[0].iter().map(|s| s * s).sum::<f32>() / stereo.frames[0].len() as f32;
        assert!(rms > 0.05 && rms < 0.5, "rms {}", rms);
    }

    #[test]
    fn test_missing_file_errors_not_silence() {
        let cache = AudioCache::new();
        let err = cache.get_native("/nonexistent/nope.wav").unwrap_err();
        assert!(matches!(err, AudioError::Io(_)));
    }

    #[test]
    fn test_video_without_audio_reports_no_audio() {
        // A bogus container decodes to an error -> has_audio false, mixer skips.
        let cache = AudioCache::new();
        assert!(!cache.has_audio("/nonexistent/nope.wav"));
    }

    #[test]
    fn test_probe_audio_wav_is_present() {
        let dir = std::env::temp_dir().join("j2v_audio_probe");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("tone.wav");
        write_wav(&path, 48000, &[0.0f32; 16]);

        let cache = AudioCache::new();
        assert!(matches!(
            cache.probe_audio(&path.to_string_lossy()),
            Ok(true)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_probe_audio_distinguishes_no_track_from_failure() {
        // Video-only sources probe to `NoAudioStream`: callers must treat
        // them as silent, not as a decode failure.
        assert!(matches!(
            classify_audio(Err(AudioError::NoAudioStream("clip.mp4".into()))),
            Ok(false)
        ));
        // Missing files / undecodable data stay errors so the CLI can warn.
        assert!(matches!(
            classify_audio(Err(AudioError::Io(std::io::Error::other("missing")))),
            Err(AudioError::Io(_))
        ));
        assert!(matches!(
            classify_audio(Err(AudioError::Decode {
                src: "bad.mp3".into(),
                reason: "probe failed".into(),
            })),
            Err(AudioError::Decode { .. })
        ));
    }
}
