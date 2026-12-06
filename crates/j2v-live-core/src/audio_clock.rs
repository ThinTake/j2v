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

const SAMPLE_BITS: u32 = 48;
const SAMPLE_MASK: u64 = (1u64 << SAMPLE_BITS) - 1;

#[inline]
fn pack_playhead(epoch: u16, sample: u64) -> u64 {
    ((epoch as u64) << SAMPLE_BITS) | (sample & SAMPLE_MASK)
}

#[inline]
fn unpack_playhead(word: u64) -> (u16, u64) {
    ((word >> SAMPLE_BITS) as u16, word & SAMPLE_MASK)
}

struct AudioClockShared {
    pcm: Arc<Vec<f32>>,
    total_frames: u64,
    playing: AtomicBool,
    /// Packed `(seek_epoch: u16 << 48) | (sample_pos: u48)` at 48 kHz.
    /// Packing the epoch with the sample position lets `compare_exchange` in the
    /// `cpal` callback detect any concurrent `seek_seconds()` (even to the same
    /// sample) so an in-flight buffer never clobbers a seek.
    playhead: AtomicU64,
    volume_bits: AtomicU32,
    muted: AtomicBool,
}

impl AudioClockShared {
    fn update_playhead(&self, mut f: impl FnMut(u16, u64) -> (u16, u64)) {
        let mut cur = self.playhead.load(Ordering::Acquire);
        loop {
            let (epoch, sample) = unpack_playhead(cur);
            let (next_epoch, next_sample) = f(epoch, sample);
            let next = pack_playhead(next_epoch, next_sample);
            match self.playhead.compare_exchange_weak(
                cur,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(actual) => cur = actual,
            }
        }
    }

    fn seek_to_sample(&self, sample: u64) {
        let clamped = sample.min(self.total_frames);
        self.update_playhead(|epoch, _| (epoch.wrapping_add(1), clamped));
    }

    fn advance_from_callback(&self, start_word: u64, next_sample: u64) -> Option<u64> {
        let (epoch, _) = unpack_playhead(start_word);
        let clamped = next_sample.min(self.total_frames);
        let next_word = pack_playhead(epoch, clamped);
        match self.playhead.compare_exchange(
            start_word,
            next_word,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {
                if clamped >= self.total_frames {
                    self.playing.store(false, Ordering::Release);
                }
                Some(next_word)
            }
            Err(_) => None,
        }
    }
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
            playhead: AtomicU64::new(0),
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
                playhead: AtomicU64::new(0),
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
        self.shared.seek_to_sample(sample);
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
            let (_, pos) = unpack_playhead(self.shared.playhead.load(Ordering::Acquire));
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
                    self.shared.update_playhead(|epoch, _| (epoch, sample));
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
    let mut last_seen_word: u64 = 0;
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

                let start_word = shared.playhead.load(Ordering::Acquire);
                let (_, shared_pos) = unpack_playhead(start_word);
                if start_word != last_seen_word {
                    frac_pos = shared_pos as f64;
                    last_seen_word = start_word;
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
                    if let Some(new_word) = shared.advance_from_callback(start_word, next_sample) {
                        last_seen_word = new_word;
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

    #[test]
    fn test_concurrent_seek_wins_over_in_flight_callback() {
        let mut clock = AudioClock::headless(10.0);
        clock.using_audio_callback = true;
        clock.set_playing(true);

        // Callback snapshots start_word at t = 1.0s.
        clock.seek_seconds(1.0);
        let start_word = clock.shared.playhead.load(Ordering::Acquire);

        // While callback is mid-buffer, user seeks to t = 7.5s.
        clock.seek_seconds(7.5);

        // Callback finishes rendering old buffer (even past total_frames!) and
        // tries to commit; CAS must reject it without clobbering position or playing.
        let next_sample = clock.shared.total_frames + 100;
        assert!(
            clock
                .shared
                .advance_from_callback(start_word, next_sample)
                .is_none()
        );
        assert!((clock.current_time_secs() - 7.5).abs() < 1e-4);
        assert!(clock.is_playing());

        // Same-sample seek (seek back to current sample 7.5s) also bumps epoch.
        let before_same_seek = clock.shared.playhead.load(Ordering::Acquire);
        clock.seek_seconds(7.5);
        assert!(
            clock
                .shared
                .advance_from_callback(before_same_seek, 400_000)
                .is_none()
        );
        assert!((clock.current_time_secs() - 7.5).abs() < 1e-4);

        // Uncontested callback advance succeeds and pauses at EOF.
        let current_word = clock.shared.playhead.load(Ordering::Acquire);
        assert!(
            clock
                .shared
                .advance_from_callback(current_word, clock.shared.total_frames)
                .is_some()
        );
        assert!(!clock.is_playing());
    }
}
