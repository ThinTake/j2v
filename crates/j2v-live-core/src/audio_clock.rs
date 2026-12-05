use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use j2v_audio::DEFAULT_SAMPLE_RATE;

/// Master 48 kHz sample-driven playback clock with real-time volume/mute control.
///
/// When a hardware audio device is available and the project has audio (or even
/// for silent timelines when an output stream opens), playback timestamps derive
/// directly from the audio output sample counter so speech and animations stay
/// locked. If no audio output device exists (e.g., headless CI), a wall-clock
/// fallback drives playback without failing.
pub struct AudioClock {
    shared: Arc<AudioClockShared>,
    fallback: Mutex<WallFallback>,
    _stream: Option<cpal::Stream>,
    using_audio_callback: bool,
    pub device_warning: Option<String>,
}

struct AudioClockShared {
    pcm: Arc<Vec<f32>>,
    total_frames: u64,
    playing: AtomicBool,
    /// Current stereo frame position in `[0, total_frames]` at 48 kHz.
    sample_pos: AtomicU64,
    volume_bits: AtomicU32,
    muted: AtomicBool,
}

struct WallFallback {
    anchor_time: f64,
    anchor_instant: Option<Instant>,
}

impl AudioClock {
    /// Creates an audio clock backed by `cpal` when available.
    pub fn new(pcm: Arc<Vec<f32>>, total_duration: f64, initial_muted: bool) -> Self {
        let total_frames = ((total_duration.max(0.0)) * DEFAULT_SAMPLE_RATE as f64).round() as u64;
        let shared = Arc::new(AudioClockShared {
            pcm,
            total_frames: total_frames.max(1),
            playing: AtomicBool::new(false),
            sample_pos: AtomicU64::new(0),
            volume_bits: AtomicU32::new(1.0_f32.to_bits()),
            muted: AtomicBool::new(initial_muted),
        });

        let (stream, warning) = if shared.pcm.is_empty() {
            (None, None)
        } else {
            match open_cpal_stream(Arc::clone(&shared)) {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(e)),
            }
        };

        let using_audio_callback = stream.is_some();
        Self {
            shared,
            fallback: Mutex::new(WallFallback {
                anchor_time: 0.0,
                anchor_instant: None,
            }),
            _stream: stream,
            using_audio_callback,
            device_warning: warning,
        }
    }

    /// Creates a purely virtual clock with no OS audio device (used in unit tests).
    pub fn headless(total_duration: f64) -> Self {
        let total_frames = ((total_duration.max(0.0)) * DEFAULT_SAMPLE_RATE as f64).round() as u64;
        Self {
            shared: Arc::new(AudioClockShared {
                pcm: Arc::new(Vec::new()),
                total_frames: total_frames.max(1),
                playing: AtomicBool::new(false),
                sample_pos: AtomicU64::new(0),
                volume_bits: AtomicU32::new(1.0_f32.to_bits()),
                muted: AtomicBool::new(false),
            }),
            fallback: Mutex::new(WallFallback {
                anchor_time: 0.0,
                anchor_instant: None,
            }),
            _stream: None,
            using_audio_callback: false,
            device_warning: None,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Acquire)
    }

    pub fn set_playing(&self, playing: bool) {
        if self.using_audio_callback {
            self.shared.playing.store(playing, Ordering::Release);
            return;
        }
        let now_t = self.current_time_secs();
        if let Ok(mut fb) = self.fallback.lock() {
            fb.anchor_time = now_t;
            fb.anchor_instant = if playing { Some(Instant::now()) } else { None };
        }
        self.shared.playing.store(playing, Ordering::Release);
    }

    pub fn seek_seconds(&self, seconds: f64) {
        let max_t = self.total_duration_secs();
        let clamped = seconds.clamp(0.0, max_t);
        let sample = ((clamped * DEFAULT_SAMPLE_RATE as f64).round() as u64)
            .min(self.shared.total_frames);
        self.shared.sample_pos.store(sample, Ordering::Release);
        if let Ok(mut fb) = self.fallback.lock() {
            fb.anchor_time = clamped;
            if self.is_playing() {
                fb.anchor_instant = Some(Instant::now());
            } else {
                fb.anchor_instant = None;
            }
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared
            .volume_bits
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Release);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.shared.volume_bits.load(Ordering::Acquire))
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Release);
    }

    pub fn is_muted(&self) -> bool {
        self.shared.muted.load(Ordering::Acquire)
    }

    pub fn total_duration_secs(&self) -> f64 {
        self.shared.total_frames as f64 / DEFAULT_SAMPLE_RATE as f64
    }

    /// Current playback time in seconds. Automatically pauses if end is reached.
    pub fn current_time_secs(&self) -> f64 {
        if self.using_audio_callback {
            let pos = self.shared.sample_pos.load(Ordering::Acquire);
            return (pos as f64 / DEFAULT_SAMPLE_RATE as f64).min(self.total_duration_secs());
        }
        let max_t = self.total_duration_secs();
        if let Ok(mut fb) = self.fallback.lock() {
            if self.is_playing() {
                if let Some(inst) = fb.anchor_instant {
                    let elapsed = inst.elapsed().as_secs_f64();
                    let t = (fb.anchor_time + elapsed).min(max_t);
                    if t >= max_t {
                        fb.anchor_time = max_t;
                        fb.anchor_instant = None;
                        self.shared.playing.store(false, Ordering::Release);
                    }
                    let sample = ((t * DEFAULT_SAMPLE_RATE as f64).round() as u64)
                        .min(self.shared.total_frames);
                    self.shared.sample_pos.store(sample, Ordering::Release);
                    return t;
                }
            }
            return fb.anchor_time.min(max_t);
        }
        0.0
    }
}

fn open_cpal_stream(shared: Arc<AudioClockShared>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default audio output device found".to_string())?;
    let default_cfg = device
        .default_output_config()
        .map_err(|e| format!("Failed to query audio output config: {e}"))?;

    let channels = default_cfg.channels().max(1) as usize;
    let out_rate = default_cfg.sample_rate().0.max(8000);
    let config: cpal::StreamConfig = default_cfg.config();

    let mut frac_pos: f64 = 0.0;
    let mut last_seen_sample: u64 = 0;
    let mut current_gain: f32 = 0.0;

    let stream = device
        .build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let playing = shared.playing.load(Ordering::Acquire);
                let muted = shared.muted.load(Ordering::Acquire);
                let target_gain = if playing && !muted {
                    f32::from_bits(shared.volume_bits.load(Ordering::Acquire)).clamp(0.0, 1.0)
                } else {
                    0.0
                };

                let shared_pos = shared.sample_pos.load(Ordering::Acquire);
                if shared_pos != last_seen_sample {
                    frac_pos = shared_pos as f64;
                    last_seen_sample = shared_pos;
                }

                let step = DEFAULT_SAMPLE_RATE as f64 / out_rate as f64;
                let pcm = &shared.pcm;
                let pcm_frames = pcm.len() / 2;
                let total_frames = shared.total_frames;

                // ~5ms one-pole gain ramp prevents clicks on mute/seek/pause.
                let ramp = (1.0 - (-1.0 / (0.005 * out_rate as f64)).exp()) as f32;

                for frame_out in data.chunks_mut(channels) {
                    current_gain += (target_gain - current_gain) * ramp;

                    let (l, r) = if playing && (frac_pos as u64) < total_frames {
                        let idx = frac_pos.floor() as usize;
                        let frac = (frac_pos - idx as f64) as f32;
                        let (l0, r0) = if idx < pcm_frames {
                            (pcm[idx * 2], pcm[idx * 2 + 1])
                        } else {
                            (0.0, 0.0)
                        };
                        let (l1, r1) = if idx + 1 < pcm_frames {
                            (pcm[(idx + 1) * 2], pcm[(idx + 1) * 2 + 1])
                        } else {
                            (l0, r0)
                        };
                        frac_pos += step;
                        (
                            (l0 + (l1 - l0) * frac) * current_gain,
                            (r0 + (r1 - r0) * frac) * current_gain,
                        )
                    } else {
                        (0.0, 0.0)
                    };

                    if channels == 1 {
                        frame_out[0] = (l + r) * 0.5;
                    } else {
                        frame_out[0] = l;
                        frame_out[1] = r;
                        for extra in &mut frame_out[2..] {
                            *extra = 0.0;
                        }
                    }
                }

                if playing {
                    let next_sample = (frac_pos.round() as u64).min(total_frames);
                    last_seen_sample = next_sample;
                    shared.sample_pos.store(next_sample, Ordering::Release);
                    if next_sample >= total_frames {
                        shared.playing.store(false, Ordering::Release);
                    }
                }
            },
            |err| {
                eprintln!("[j2v-live-core] Audio output error: {err}");
            },
            None,
        )
        .map_err(|e| format!("Failed to open audio stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Failed to start audio stream: {e}"))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headless_audio_clock_seek_and_volume() {
        let clock = AudioClock::headless(10.0);
        assert!(!clock.is_playing());
        assert_eq!(clock.current_time_secs(), 0.0);

        clock.seek_seconds(4.5);
        assert!((clock.current_time_secs() - 4.5).abs() < 1e-4);

        clock.seek_seconds(99.0);
        assert!((clock.current_time_secs() - 10.0).abs() < 1e-4);

        clock.set_volume(0.35);
        assert!((clock.volume() - 0.35).abs() < 1e-6);

        clock.set_muted(true);
        assert!(clock.is_muted());
    }
}
