use crate::decode::{AudioCache, AudioError};
use crate::segments::AudioSegment;
use crate::sfx::SfxEvent;

/// Output sample rate for the master bus. 48 kHz is the MP4/AAC standard and
/// FFmpeg's preferred rate — mixing here means the final encode never
/// resamples, so there is exactly one resample per source in the pipeline.
pub const DEFAULT_SAMPLE_RATE: u32 = 48000;

/// Human-readable list of supported audio options (used by CLI help).
pub const ATTRS_DOC: &str =
    "audio/video attrs: src* (or sfx*), sfx (click|pop|tick|typing|whoosh|chime|success|error|thud|shutter|swoosh|ding|riser|notification|keypress|soft_pop|soft_click|pen_scratch|subtle_whoosh + aliases), volume 0..1, pan -1..1, loop, playing, offset (s|TimeValue), muted, playbackRate 0.1..10 (video/audio nodes), ducking true|{depth 0..1, attack s, release s} (audio nodes dip under narration); sfx params pitch 0.25..4, seed, cps 1..60, syncTo <node-id>, humanize 0..1, duration s; project audio tracks add start, duration";

/// Equal-power stereo gains for `pan` in [-1, 1].
/// Constant-power law (`cos² + sin² = 1`) keeps perceived loudness flat
/// across the pan range — the same curve as WebAudio StereoPanner.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let angle = (p + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// -6 dB ducking depth applied to auto-foley beneath active narration.
pub const AUTO_SFX_DUCK_DEPTH: f32 = 0.501_187_2; // 10^(-6/20)

/// Extra per-preset trim for harsh-by-nature cues. `pen_scratch` is dense
/// high-frequency friction; it sits 0.6× (−4.4 dB) below the other cues so
/// ink strokes stay textural instead of intrusive. (Synthesis is
/// peak-normalized, so timbre alone cannot fix loudness — the trim must live
/// in the mix path.)
fn auto_sfx_preset_trim(preset: &str) -> f32 {
    match preset {
        "pen_scratch" => 0.6,
        _ => 1.0,
    }
}

/// Converts auto-foley [`SfxEvent`]s into mixable [`AudioSegment`]s.
///
/// Gain comes from `cfg.gain_db` (default −18 dB) times the style gain
/// mult and the per-preset trim; every cue ducks to [`AUTO_SFX_DUCK_DEPTH`]
/// (−6 dB) while a `narrator` segment is active. Unknown preset names are
/// skipped (the validator reports them); synthesis itself never fails the mix.
pub fn auto_sfx_segments(
    events: &[SfxEvent],
    cfg: &j2v_types::AutoSfxConfig,
) -> Vec<AudioSegment> {
    if !cfg.enabled || events.is_empty() {
        return Vec::new();
    }
    let volume = (cfg.gain_linear() * cfg.style_gain_mult()).clamp(0.0, 1.0);
    if volume <= 0.0 {
        return Vec::new();
    }
    let duck = crate::segments::DuckConfig {
        depth: AUTO_SFX_DUCK_DEPTH,
        attack: 0.05,
        release: 0.2,
    };
    let mut out = Vec::with_capacity(events.len());
    for (i, ev) in events.iter().enumerate() {
        if ev.time.is_nan() || ev.time < 0.0 {
            continue;
        }
        if j2v_types::find_sfx(&ev.preset).is_none() {
            continue;
        }
        let spec = j2v_types::SfxSpec {
            name: ev.preset.clone(),
            pitch: ev.pitch.clamp(0.25, 4.0),
            duration: ev.duration,
            seed: (i as u32).wrapping_mul(0x9E37_79B1) ^ 0x51F0_3A27,
            cps: None,
            sync_to: None,
            humanize: 0.7,
            tick_times: None,
        };
        let len = spec.default_len() as f64;
        if len <= 0.0 {
            continue;
        }
        let volume = (volume * auto_sfx_preset_trim(&ev.preset)).clamp(0.0, 1.0);
        out.push(AudioSegment {
            src: String::new(),
            sfx: Some(spec),
            global_start: ev.time,
            global_end: ev.time + len,
            source_start: 0.0,
            volume,
            pan: 0.0,
            loop_: false,
            playback_rate: 1.0,
            duck: Some(duck),
            is_voice: false,
        });
    }
    out.sort_by(|a, b| {
        a.global_start
            .partial_cmp(&b.global_start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Mixes authored `segments` plus auto-foley `events` into one interleaved
/// stereo `f32` bus. Auto cues carry voice-ducking so they sit beneath
/// narration; when `events` is empty (or the config is disabled) this is
/// identical to [`mix_segments`].
pub fn mix_segments_with_auto_sfx(
    segments: &[AudioSegment],
    auto_events: &[SfxEvent],
    auto_cfg: &j2v_types::AutoSfxConfig,
    cache: &AudioCache,
    total_duration: f64,
    sample_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    let auto = auto_sfx_segments(auto_events, auto_cfg);
    if auto.is_empty() {
        return mix_segments(segments, cache, total_duration, sample_rate);
    }
    let mut all = Vec::with_capacity(segments.len() + auto.len());
    all.extend_from_slice(segments);
    all.extend(auto);
    mix_segments(&all, cache, total_duration, sample_rate)
}

/// Merge narrator windows into a sorted, non-overlapping voice-activity list
/// (global seconds). Ducked segments ease their gain toward `depth` while
/// the frame clock sits inside one of these windows.
fn voice_windows(segments: &[AudioSegment]) -> Vec<(f64, f64)> {
    let mut wins: Vec<(f64, f64)> = segments
        .iter()
        .filter(|s| s.is_voice && s.volume > 0.0 && s.duration() > 0.0)
        .map(|s| (s.global_start, s.global_end))
        .collect();
    wins.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(wins.len());
    for (s, e) in wins {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

/// Mix all segments into one interleaved stereo `f32` bus at `sample_rate`.
///
/// Quality rules (no generation loss before the final encode):
/// - sources are decoded once (cache) and resampled once (decode crate);
/// - all accumulation is `f32` with headroom — no 16-bit truncation;
/// - `loop=false` clips are zero-padded past their end (JS `ended` silence);
/// - undecodable sources (missing files, video without an audio track) are
///   skipped so one bad asset never aborts a render.
///
/// Segments with `duck` set ease their gain toward `depth` while the frame
/// clock is inside a narrator window (one-pole attack/release smoothing —
/// no clicks at the voice boundaries).
pub fn mix_segments(
    segments: &[AudioSegment],
    cache: &AudioCache,
    total_duration: f64,
    sample_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    let out_frames = (total_duration * sample_rate as f64).ceil().max(1.0) as usize;
    let mut bus = vec![0.0f32; out_frames * 2];

    // Voice-activity windows drive every ducked segment. Computed once;
    // segments without `duck` (or with no voice anywhere) take the fast path.
    let windows = voice_windows(segments);

    for seg in segments {
        if seg.volume <= 0.0 || seg.duration() <= 0.0 {
            continue;
        }
        // Procedural SFX synthesize into the cache; file sources decode.
        let clip = match &seg.sfx {
            Some(spec) => match cache.get_or_synth_sfx(spec, sample_rate) {
                Ok(c) => c,
                Err(_) => continue,
            },
            None => match cache.get_stereo(&seg.src, sample_rate) {
                Ok(c) => c,
                Err(_) => continue,
            },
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

        // Ducking state: one-pole gain follower toward `depth` (voice active)
        // or 1.0 (voice idle). `None` = fast path with static gain.
        let duck_cfg = if windows.is_empty() { None } else { seg.duck };
        let mut duck_gain = 1.0f32;
        let mut duck_win = 0usize;
        // Per-sample smoothing coefficients from attack/release seconds.
        let duck_coeff = |tau: f32| {
            if tau <= 0.0 {
                1.0f32
            } else {
                (1.0 - (-1.0 / (tau as f64 * sample_rate as f64)).exp()) as f32
            }
        };
        let (atk_c, rel_c) = match duck_cfg {
            Some(dc) => (duck_coeff(dc.attack), duck_coeff(dc.release)),
            None => (1.0, 1.0),
        };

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
            let mut gain_l = vl;
            let mut gain_r = vr;
            if let Some(dc) = duck_cfg {
                let t = out_i as f64 / sample_rate as f64;
                while duck_win < windows.len() && t >= windows[duck_win].1 {
                    duck_win += 1;
                }
                let active = duck_win < windows.len()
                    && t >= windows[duck_win].0
                    && t < windows[duck_win].1;
                let target = if active { dc.depth } else { 1.0 };
                let coeff = if target < duck_gain { atk_c } else { rel_c };
                duck_gain += (target - duck_gain) * coeff;
                gain_l *= duck_gain;
                gain_r *= duck_gain;
            }
            bus[out_i * 2] += l * gain_l;
            bus[out_i * 2 + 1] += r * gain_r;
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
    use crate::segments::DuckConfig;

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
            sfx: None,
            global_start: start,
            global_end: end,
            source_start: 0.0,
            volume: 1.0,
            pan: 0.0,
            loop_: false,
            playback_rate: 1.0,
            duck: None,
            is_voice: false,
        }
    }

    fn left(mix: &[f32], frame: usize) -> f32 {
        mix[frame * 2]
    }

    fn sfx_seg(name: &str, start: f64, end: f64) -> AudioSegment {
        use std::collections::HashMap;
        let mut attrs = HashMap::new();
        attrs.insert("sfx".to_string(), serde_json::json!(name));
        let spec = j2v_types::SfxSpec::parse_attrs(&attrs).unwrap().unwrap();
        AudioSegment {
            src: String::new(),
            sfx: Some(spec),
            global_start: start,
            global_end: end,
            source_start: 0.0,
            volume: 1.0,
            pan: 0.0,
            loop_: false,
            playback_rate: 1.0,
            duck: None,
            is_voice: false,
        }
    }

    #[test]
    fn test_sfx_segment_mixes_at_offset() {
        let cache = AudioCache::new();
        // click is 0.06s: audible inside [1.0, 1.06), silent elsewhere.
        let mix = mix_segments(&[sfx_seg("click", 1.0, 2.0)], &cache, 3.0, 48000).unwrap();
        assert_eq!(left(&mix, 0), 0.0);
        assert_eq!(left(&mix, 47999), 0.0);
        let peak: f32 = mix[48000 * 2..(48000 + 3000) * 2]
            .iter()
            .fold(0.0, |m, s| m.max(s.abs()));
        assert!(peak > 0.05, "peak {peak}");
        // Past the 0.06s clip, no loop => silence.
        assert_eq!(left(&mix, 48000 + 5000), 0.0);
    }

    #[test]
    fn test_sfx_volume_and_pan_applied() {
        let cache = AudioCache::new();
        let mut s = sfx_seg("thud", 0.0, 1.0);
        s.volume = 0.5;
        s.pan = -1.0;
        let mix = mix_segments(&[s], &cache, 1.0, 48000).unwrap();
        // Hard left: right channel ~0, left carries the signal.
        let l: f32 = mix[100 * 2..110 * 2].iter().step_by(2).fold(0.0, |m, v| m.max(v.abs()));
        let r: f32 = mix[100 * 2 + 1..110 * 2].iter().step_by(2).fold(0.0, |m, v| m.max(v.abs()));
        assert!(l > 0.05, "{l}");
        assert!(r < 1e-4, "{r}");
    }

    #[test]
    fn test_sfx_synth_cache_reused() {
        use std::collections::HashMap;
        let cache = AudioCache::new();
        let mut attrs = HashMap::new();
        attrs.insert("sfx".to_string(), serde_json::json!("chime"));
        let spec = j2v_types::SfxSpec::parse_attrs(&attrs).unwrap().unwrap();
        let a = cache.get_or_synth_sfx(&spec, 48000).unwrap();
        let b = cache.get_or_synth_sfx(&spec, 48000).unwrap();
        assert_eq!(a.frames, b.frames);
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

    /// Music bed (hard left) + narrator window (hard right) so the left
    /// channel isolates the ducked music gain.
    fn duck_pair(depth: f32, attack: f32, release: f32) -> (AudioSegment, AudioSegment) {
        let mut music = seg("m", 0.0, 3.0);
        music.pan = -1.0;
        music.duck = Some(DuckConfig { depth, attack, release });
        let mut voice = seg("v", 1.0, 2.0);
        voice.pan = 1.0;
        voice.is_voice = true;
        (music, voice)
    }

    #[test]
    fn test_ducking_dips_under_voice_window() {
        let mut cache = AudioCache::new();
        cache.insert("m", AudioClip::constant(48000, 1, 3.0, 1.0));
        cache.insert("v", AudioClip::constant(48000, 1, 1.0, 1.0));
        let (music, voice) = duck_pair(0.2, 0.05, 0.1);
        let mix = mix_segments(&[music, voice], &cache, 3.0, 48000).unwrap();
        // Before the voice: full music.
        assert!((left(&mix, 24000) - 1.0).abs() < 1e-4, "got {}", left(&mix, 24000));
        // Deep inside the window (attack 0.05s long settled): ducked to depth.
        assert!((left(&mix, 72000) - 0.2).abs() < 0.02, "got {}", left(&mix, 72000));
        // Just after the window: release in flight (partial recovery).
        let g = left(&mix, 98400); // 2.05s
        assert!(g > 0.3 && g < 0.7, "got {}", g);
        // Well after the window: fully recovered.
        assert!(left(&mix, 139200) > 0.95, "got {}", left(&mix, 139200));
    }

    #[test]
    fn test_ducking_ramps_have_no_clicks() {
        let mut cache = AudioCache::new();
        cache.insert("m", AudioClip::constant(48000, 1, 3.0, 1.0));
        cache.insert("v", AudioClip::constant(48000, 1, 1.0, 1.0));
        let (music, voice) = duck_pair(0.1, 0.02, 0.02);
        let mix = mix_segments(&[music, voice], &cache, 3.0, 48000).unwrap();
        let mut worst = 0.0f32;
        for f in 1..144000 {
            worst = worst.max((left(&mix, f) - left(&mix, f - 1)).abs());
        }
        assert!(worst < 0.005, "worst step {}", worst);
    }

    #[test]
    fn test_ducking_without_voice_is_inert() {
        let mut cache = AudioCache::new();
        cache.insert("m", AudioClip::constant(48000, 1, 2.0, 1.0));
        let mut music = seg("m", 0.0, 2.0);
        music.pan = -1.0;
        music.duck = Some(DuckConfig::default());
        let plain = seg("m", 0.0, 2.0);
        let ducked = mix_segments(&[music], &cache, 2.0, 48000).unwrap();
        // Control without duck flag: pan differs so compare against a
        // like-for-like unducked hard-left segment.
        let mut ctrl = plain.clone();
        ctrl.pan = -1.0;
        let control = mix_segments(&[ctrl], &cache, 2.0, 48000).unwrap();
        assert_eq!(ducked, control);
    }

    #[test]
    fn test_duck_config_parse() {
        use serde_json::json;
        assert_eq!(DuckConfig::parse(None), None);
        assert_eq!(DuckConfig::parse(Some(&json!(false))), None);
        assert_eq!(DuckConfig::parse(Some(&json!("yes"))), None);
        assert_eq!(DuckConfig::parse(Some(&json!(true))), Some(DuckConfig::default()));
        let d = DuckConfig::parse(Some(&json!({}))).unwrap();
        assert_eq!(d, DuckConfig::default());
        let d = DuckConfig::parse(Some(&json!({"depth": 0.5, "attack": 0.1, "release": 1.2}))).unwrap();
        assert_eq!(d, DuckConfig { depth: 0.5, attack: 0.1, release: 1.2 });
        // Clamping, not errors.
        let d = DuckConfig::parse(Some(&json!({"depth": 7.0, "attack": -1.0, "release": 99.0}))).unwrap();
        assert_eq!(d.depth, 1.0);
        assert!(d.attack >= 0.02 && d.release <= 5.0);
    }

    fn auto_cfg() -> j2v_types::AutoSfxConfig {
        j2v_types::AutoSfxConfig {
            enabled: true,
            style: j2v_types::AutoSfxStyle::SubtleEditorial,
            gain_db: -18.0,
            min_gap_ms: 180.0,
        }
    }

    fn auto_event(preset: &str, time: f64) -> crate::sfx::SfxEvent {
        crate::sfx::SfxEvent {
            time,
            preset: preset.to_string(),
            duration: None,
            pitch: 1.0,
        }
    }

    #[test]
    fn test_auto_sfx_segments_duck_beneath_voice() {
        let events = vec![auto_event("soft_pop", 1.0)];
        let segs = auto_sfx_segments(&events, &auto_cfg());
        assert_eq!(segs.len(), 1);
        let s = &segs[0];
        assert_eq!(s.global_start, 1.0);
        assert!((s.volume - 10f32.powf(-18.0 / 20.0)).abs() < 1e-6, "{}", s.volume);
        let duck = s.duck.expect("auto cues duck under narration");
        assert!((duck.depth - AUTO_SFX_DUCK_DEPTH).abs() < 1e-6);
        assert!(!s.is_voice);
    }

    #[test]
    fn test_auto_sfx_disabled_segments_empty() {
        let cfg = j2v_types::AutoSfxConfig { enabled: false, ..auto_cfg() };
        assert!(auto_sfx_segments(&[auto_event("soft_pop", 0.5)], &cfg).is_empty());
        assert!(auto_sfx_segments(&[], &auto_cfg()).is_empty());
    }

    #[test]
    fn test_auto_sfx_pen_scratch_carries_extra_trim() {
        // Friction hiss is harsh by nature: it mixes 0.6× below its siblings.
        let segs = auto_sfx_segments(&[auto_event("pen_scratch", 0.5)], &auto_cfg());
        assert_eq!(segs.len(), 1);
        let expected = 10f32.powf(-18.0 / 20.0) * 0.6;
        assert!((segs[0].volume - expected).abs() < 1e-6, "{}", segs[0].volume);
        let pop = auto_sfx_segments(&[auto_event("soft_pop", 0.5)], &auto_cfg());
        assert!((pop[0].volume - 10f32.powf(-18.0 / 20.0)).abs() < 1e-6);
    }

    #[test]
    fn test_auto_sfx_mixed_buffer_peaks_below_minus_12_dbfs() {
        // -12 dBFS == 10^(-12/20) ≈ 0.2512 linear.
        let peak_limit = 10f32.powf(-12.0 / 20.0);
        let events = vec![
            auto_event("soft_pop", 0.1),
            auto_event("soft_click", 0.5),
            auto_event("subtle_whoosh", 0.9),
            auto_event("pen_scratch", 1.3),
        ];
        let cache = AudioCache::new();
        let bus =
            mix_segments_with_auto_sfx(&[], &events, &auto_cfg(), &cache, 2.0, 48000).unwrap();
        assert_eq!(bus.len(), 48000 * 2 * 2);
        let peak = bus.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.001, "bus should carry audible cues, got {peak}");
        assert!(peak < peak_limit, "peak {peak} exceeds -12 dBFS ({peak_limit})");
    }

    #[test]
    fn test_auto_sfx_mix_matches_plain_mix_when_no_events() {
        let cache = AudioCache::new();
        let with_auto =
            mix_segments_with_auto_sfx(&[], &[], &auto_cfg(), &cache, 0.5, 48000).unwrap();
        let plain = mix_segments(&[], &cache, 0.5, 48000).unwrap();
        assert_eq!(with_auto, plain);
    }
}
