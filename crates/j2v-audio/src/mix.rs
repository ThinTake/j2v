use crate::decode::{AudioCache, AudioError};
use crate::segments::AudioSegment;

/// Output sample rate for the master bus. 48 kHz is the MP4/AAC standard and
/// FFmpeg's preferred rate — mixing here means the final encode never
/// resamples, so there is exactly one resample per source in the pipeline.
pub const DEFAULT_SAMPLE_RATE: u32 = 48000;

/// Human-readable list of supported audio options (used by CLI help).
pub const ATTRS_DOC: &str =
    "audio/video attrs: src*, volume 0..1, pan -1..1, loop, playing, offset (s|TimeValue), muted, playbackRate 0.1..10 (video/audio nodes); project audio tracks add start, duration";

/// Equal-power stereo gains for `pan` in [-1, 1].
/// Constant-power law (`cos² + sin² = 1`) keeps perceived loudness flat
/// across the pan range — the same curve as WebAudio StereoPanner.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let angle = (p + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// Mix all segments into one interleaved stereo `f32` bus at `sample_rate`.
///
/// Quality rules (no generation loss before the final encode):
/// - sources are decoded once (cache) and resampled once (decode crate);
/// - all accumulation is `f32` with headroom — no 16-bit truncation;
/// - `loop=false` clips are zero-padded past their end (JS `ended` silence);
/// - undecodable sources (missing files, video without an audio track) are
///   skipped so one bad asset never aborts a render.
pub fn mix_segments(
    segments: &[AudioSegment],
    cache: &AudioCache,
    total_duration: f64,
    sample_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    let out_frames = (total_duration * sample_rate as f64).ceil().max(1.0) as usize;
    let mut bus = vec![0.0f32; out_frames * 2];

    for seg in segments {
        if seg.volume <= 0.0 || seg.duration() <= 0.0 {
            continue;
        }
        let clip = match cache.get_stereo(&seg.src, sample_rate) {
            Ok(c) => c,
            Err(_) => continue,
        };
        if clip.is_empty() {
            continue;
        }
        let (gl, gr) = pan_gains(seg.pan);
        let vl = seg.volume * gl;
        let vr = seg.volume * gr;

        let start_frame = (seg.global_start * sample_rate as f64).round().max(0.0) as usize;
        let end_frame = ((seg.global_end * sample_rate as f64).round().max(0.0) as usize)
            .min(out_frames);
        if start_frame >= end_frame {
            continue;
        }

        let left = &clip.frames[0];
        let right = &clip.frames[1];
        let clip_len = left.len().min(right.len()) as f64;
        if clip_len < 1.0 {
            continue;
        }
        let rate = seg.playback_rate.max(0.1);
        let mut src_pos = seg.source_start * sample_rate as f64;

        for out_i in start_frame..end_frame {
            let mut pos = src_pos;
            if seg.loop_ {
                pos %= clip_len;
                if pos < 0.0 {
                    pos += clip_len;
                }
            } else if pos >= clip_len {
                break;
            }
            // Linear interpolation for fractional positions (playbackRate).
            let i0 = pos.floor() as usize;
            let frac = (pos - i0 as f64) as f32;
            let i1 = (i0 + 1).min(clip_len as usize - 1);
            let l = left[i0] * (1.0 - frac) + left[i1] * frac;
            let r = right[i0] * (1.0 - frac) + right[i1] * frac;
            bus[out_i * 2] += l * vl;
            bus[out_i * 2 + 1] += r * vr;
            src_pos += rate;
        }
    }

    // Hard-clip to [-1, 1] like a DAC. Normal mixes never touch this;
    // it only guards stacked full-scale layers against wraparound.
    for s in bus.iter_mut() {
        *s = s.clamp(-1.0, 1.0);
    }
    Ok(bus)
}

/// Write an interleaved stereo `f32` bus to a 32-bit float WAV file.
/// Float WAV is lossless vs. the mix bus — no dithering, no truncation —
/// so the only lossy step left is the final AAC encode.
pub fn write_stereo_f32_wav(
    path: &std::path::Path,
    samples: &[f32],
    sample_rate: u32,
) -> Result<(), AudioError> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for s in samples {
        writer.write_sample(*s)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::AudioClip;

    fn cache_with(src: &str, clip: AudioClip) -> AudioCache {
        let c = AudioCache::new();
        c.insert(src, clip);
        c
    }

    /// Mono ramp 0.0, 0.001, ... — every sample position identifiable.
    fn ramp(sr: u32, secs: f64) -> AudioClip {
        let n = (secs * sr as f64) as usize;
        let ch: Vec<f32> = (0..n).map(|i| i as f32 / sr as f32).collect();
        AudioClip {
            sample_rate: sr,
            channels: 1,
            duration: secs,
            frames: vec![ch],
        }
    }

    fn seg(src: &str, start: f64, end: f64) -> AudioSegment {
        AudioSegment {
            src: src.to_string(),
            global_start: start,
            global_end: end,
            source_start: 0.0,
            volume: 1.0,
            pan: 0.0,
            loop_: false,
            playback_rate: 1.0,
        }
    }

    fn left(mix: &[f32], frame: usize) -> f32 {
        mix[frame * 2]
    }

    #[test]
    fn test_start_places_audio_at_global_time() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 2.0, 1.0));
        let mix = mix_segments(&[seg("a", 1.0, 3.0)], &cache, 3.0, 48000).unwrap();
        assert_eq!(left(&mix, 0), 0.0);
        assert_eq!(left(&mix, 47999), 0.0);
        // Center pan splits energy equally: 1.0 * cos(pi/4).
        let expected = std::f32::consts::FRAC_PI_4.cos();
        assert!((left(&mix, 48000) - expected).abs() < 1e-5);
    }

    #[test]
    fn test_duration_caps_window() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 5.0, 1.0));
        let mix = mix_segments(&[seg("a", 0.0, 1.0)], &cache, 3.0, 48000).unwrap();
        assert!(left(&mix, 100) > 0.5);
        assert_eq!(left(&mix, 48000), 0.0);
        assert_eq!(left(&mix, 100000), 0.0);
    }

    #[test]
    fn test_volume_scales_linearly() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 1.0, 1.0));
        let mut s = seg("a", 0.0, 1.0);
        s.volume = 0.4;
        let mix = mix_segments(&[s], &cache, 1.0, 48000).unwrap();
        let expected = 0.4 * std::f32::consts::FRAC_PI_4.cos();
        assert!((left(&mix, 0) - expected).abs() < 1e-5);
    }

    #[test]
    fn test_volume_zero_is_silence() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 1.0, 1.0));
        let mut s = seg("a", 0.0, 1.0);
        s.volume = 0.0;
        let mix = mix_segments(&[s], &cache, 1.0, 48000).unwrap();
        assert!(mix.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn test_no_loop_pads_silence_past_clip_end() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 0.5, 1.0));
        let mix = mix_segments(&[seg("a", 0.0, 2.0)], &cache, 2.0, 48000).unwrap();
        assert!(left(&mix, 100) > 0.5);
        assert_eq!(left(&mix, 24000 + 100), 0.0);
    }

    #[test]
    fn test_loop_repeats_to_fill_window() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 0.5, 1.0));
        let mut s = seg("a", 0.0, 2.0);
        s.loop_ = true;
        let mix = mix_segments(&[s], &cache, 2.0, 48000).unwrap();
        // Every frame in the 2s window carries signal (4 repeats of 0.5s).
        for f in [0, 23999, 24000, 48000, 95000] {
            assert!(left(&mix, f) > 0.5, "frame {} silent", f);
        }
    }

    #[test]
    fn test_offset_shifts_read_position() {
        // Ramp: sample value == source seconds. Offset 0.5s -> first output == 0.5.
        let cache = cache_with("a", ramp(48000, 2.0));
        let mut s = seg("a", 0.0, 1.0);
        s.source_start = 0.5;
        s.pan = -1.0; // hard left -> gain 1.0, isolates the ramp value
        let mix = mix_segments(&[s], &cache, 1.0, 48000).unwrap();
        assert!((left(&mix, 0) - 0.5).abs() < 1e-4, "got {}", left(&mix, 0));
        assert!((left(&mix, 4800) - 0.6).abs() < 1e-4, "got {}", left(&mix, 4800));
    }

    #[test]
    fn test_pan_hard_left_right_center() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 0.5, 1.0));
        let mut s = seg("a", 0.0, 0.5);
        s.pan = -1.0;
        let mix = mix_segments(&[s], &cache, 0.5, 48000).unwrap();
        assert!(mix[1].abs() < 1e-6); // right silent (float dust from cos(pi/2))
        assert!((mix[0] - 1.0).abs() < 1e-5); // left full

        let mut s = seg("a", 0.0, 0.5);
        s.pan = 1.0;
        let mix = mix_segments(&[s], &cache, 0.5, 48000).unwrap();
        assert!(mix[0].abs() < 1e-6);
        assert!((mix[1] - 1.0).abs() < 1e-5);

        let s = seg("a", 0.0, 0.5);
        let mix = mix_segments(&[s], &cache, 0.5, 48000).unwrap();
        assert!((mix[0] - mix[1]).abs() < 1e-7); // center: L == R
        // Constant power: L² + R² == 1 for full-scale mono.
        assert!((mix[0] * mix[0] + mix[1] * mix[1] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_playback_rate_double_speed() {
        let cache = cache_with("a", ramp(48000, 2.0));
        let mut s = seg("a", 0.0, 1.0);
        s.playback_rate = 2.0;
        s.pan = -1.0;
        let mix = mix_segments(&[s], &cache, 1.0, 48000).unwrap();
        // 2x rate: output frame 24000 reads source 1.0s.
        assert!((left(&mix, 24000) - 1.0).abs() < 1e-3, "got {}", left(&mix, 24000));
    }

    #[test]
    fn test_segments_sum() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 1.0, 0.5));
        let mut s1 = seg("a", 0.0, 1.0);
        s1.pan = -1.0;
        let mut s2 = seg("a", 0.0, 1.0);
        s2.pan = -1.0;
        let mix = mix_segments(&[s1, s2], &cache, 1.0, 48000).unwrap();
        assert!((left(&mix, 0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_hard_clip_guards_overflow() {
        let cache = cache_with("a", AudioClip::constant(48000, 1, 0.2, 1.0));
        let segs: Vec<AudioSegment> = (0..4)
            .map(|_| {
                let mut s = seg("a", 0.0, 0.2);
                s.pan = -1.0;
                s
            })
            .collect();
        let mix = mix_segments(&segs, &cache, 0.2, 48000).unwrap();
        assert!(mix.iter().all(|&x| x <= 1.0 && x >= -1.0));
        assert_eq!(left(&mix, 0), 1.0);
    }

    #[test]
    fn test_empty_mix_is_silence() {
        let cache = AudioCache::new();
        let mix = mix_segments(&[], &cache, 1.0, 48000).unwrap();
        assert_eq!(mix.len(), 48000 * 2);
        assert!(mix.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn test_undecodable_source_skipped_not_fatal() {
        let cache = AudioCache::new();
        let mix = mix_segments(&[seg("/nonexistent/x.wav", 0.0, 1.0)], &cache, 1.0, 48000).unwrap();
        assert!(mix.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn test_wav_roundtrip_preserves_mix() {
        let dir = std::env::temp_dir().join("j2v_audio_mix");
        let _ = std::fs::create_dir_all(&dir);
        let cache = cache_with("a", AudioClip::sine(48000, 2, 0.2, 440.0));
        let mix = mix_segments(&[seg("a", 0.0, 0.2)], &cache, 0.2, 48000).unwrap();
        let path = dir.join("mix.wav");
        write_stereo_f32_wav(&path, &mix, 48000).unwrap();

        let mut reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().channels, 2);
        assert_eq!(reader.spec().sample_rate, 48000);
        let back: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
        assert_eq!(back.len(), mix.len());
        for (a, b) in back.iter().zip(mix.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
