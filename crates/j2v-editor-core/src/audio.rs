use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use j2v_audio::{mix_segments, AudioCache, AudioSegment};

static NEXT_PLAYER_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(windows)]
mod winmm {
    use std::ffi::CString;

    #[link(name = "winmm")]
    extern "system" {
        fn mciSendStringA(
            lpstrCommand: *const i8,
            lpstrReturnString: *mut i8,
            uReturnLength: u32,
            hwndCallback: usize,
        ) -> u32;

        fn waveOutSetVolume(hwo: *mut std::ffi::c_void, dwVolume: u32) -> u32;
    }

    pub fn send_command(cmd: &str) -> Result<String, u32> {
        let c_cmd = CString::new(cmd).map_err(|_| 1u32)?;
        let mut buf = [0i8; 256];
        let code = unsafe {
            mciSendStringA(c_cmd.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, 0)
        };
        if code == 0 {
            let str_val = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            Ok(str_val)
        } else {
            Err(code)
        }
    }

    pub fn set_wave_volume(volume: f32) -> Result<(), u32> {
        let clamped = volume.clamp(0.0, 1.0);
        let vol16 = (clamped * 65535.0).round() as u32;
        let dw_volume = vol16 | (vol16 << 16);
        unsafe {
            let _ = waveOutSetVolume(std::ptr::null_mut(), dw_volume);
            let _ = waveOutSetVolume((u32::MAX as usize) as *mut _, dw_volume);
        }
        Ok(())
    }
}

/// Write interleaved stereo f32 samples to a 16-bit PCM integer WAV file for universal MCI playback.
fn write_stereo_i16_wav(
    path: &Path,
    samples: &[f32],
    sample_rate: u32,
) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let sample_i16 = (clamped * 32767.0).round() as i16;
        writer.write_sample(sample_i16).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(())
}

pub struct AudioPlayer {
    mix_wav: Option<PathBuf>,
    alias: String,
    volume: f32,
    is_playing: bool,
    waveform_peaks: Vec<f32>,
}

impl AudioPlayer {
    pub fn new(segments: &[AudioSegment], cache: &AudioCache, total_duration: f64) -> Self {
        let player_id = NEXT_PLAYER_ID.fetch_add(1, Ordering::Relaxed);
        let alias = format!("j2v_player_{}_{}", std::process::id(), player_id);
        let mut player = Self {
            mix_wav: None,
            alias,
            volume: 1.0,
            is_playing: false,
            waveform_peaks: Vec::new(),
        };

        if segments.is_empty() {
            return player;
        }

        // Mix all audio segments into a preview WAV file at 48kHz
        match mix_segments(segments, cache, total_duration, 48000) {
            Ok(bus) => {
                // Compute downsampled RMS envelope peaks (100 samples per second)
                // At 48000 Hz, 100 peaks/sec is 480 frames = 960 interleaved stereo samples.
                let samples_per_peak = 480 * 2;
                let mut peaks = Vec::with_capacity(bus.len() / samples_per_peak + 1);
                let mut i = 0;
                while i < bus.len() {
                    let end = (i + samples_per_peak).min(bus.len());
                    let window = &bus[i..end];
                    let mut sum_sq = 0.0f32;
                    for &s in window {
                        sum_sq += s * s;
                    }
                    let rms = (sum_sq / window.len() as f32).sqrt();
                    peaks.push((rms * 2.2).min(1.0));
                    i = end;
                }
                player.waveform_peaks = peaks;

                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let tmp = std::env::temp_dir().join(format!(
                    "j2v_studio_mix_{}_{}_{}.wav",
                    std::process::id(),
                    player_id,
                    timestamp
                ));

                if write_stereo_i16_wav(&tmp, &bus, 48000).is_ok() {
                    player.mix_wav = Some(tmp);
                    let _ = player.ensure_device_open();
                }
            }
            Err(e) => {
                eprintln!("[j2v-editor-core] Warning: Audio mixdown failed: {}", e);
            }
        }

        player
    }

    pub fn ensure_device_open(&mut self) -> bool {
        #[cfg(windows)]
        {
            if let Some(path) = &self.mix_wav {
                // If status command fails, the device is either not yet open on this thread
                // or was automatically closed by Windows when a background worker thread terminated.
                let status = winmm::send_command(&format!("status {} mode", self.alias));
                if status.is_err() {
                    let path_str = path.to_string_lossy();
                    let _ = winmm::send_command(&format!("close {}", self.alias));
                    let open_res = winmm::send_command(&format!(
                        "open \"{}\" type waveaudio alias {}",
                        path_str, self.alias
                    ));
                    if open_res.is_ok() {
                        let _ = winmm::send_command(&format!(
                            "set {} time format milliseconds",
                            self.alias
                        ));
                        let _ = winmm::set_wave_volume(self.volume);
                        return true;
                    } else {
                        eprintln!("[j2v-editor-core] Failed to open MCI waveaudio: {:?}", open_res);
                        return false;
                    }
                }
                return true;
            }
        }
        self.mix_wav.is_some()
    }

    pub fn play(&mut self, start_sec: f64) {
        if !self.ensure_device_open() {
            return;
        }
        self.is_playing = true;
        let ms = (start_sec * 1000.0).max(0.0).round() as u64;
        #[cfg(windows)]
        {
            let res = winmm::send_command(&format!("play {} from {}", self.alias, ms));
            if let Err(code) = res {
                eprintln!("[AudioPlayer] play failed with error code: {}", code);
            }
        }
    }

    pub fn pause(&mut self) {
        if !self.ensure_device_open() {
            return;
        }
        self.is_playing = false;
        #[cfg(windows)]
        {
            let _ = winmm::send_command(&format!("pause {}", self.alias));
        }
    }

    pub fn seek(&mut self, sec: f64) {
        if !self.ensure_device_open() {
            return;
        }
        let ms = (sec * 1000.0).max(0.0).round() as u64;
        #[cfg(windows)]
        {
            if self.is_playing {
                let _ = winmm::send_command(&format!("play {} from {}", self.alias, ms));
            } else {
                let _ = winmm::send_command(&format!("seek {} to {}", self.alias, ms));
            }
        }
    }

    pub fn scrub(&mut self, sec: f64) {
        if !self.ensure_device_open() {
            return;
        }
        let start_ms = (sec * 1000.0).max(0.0).round() as u64;
        let end_ms = start_ms + 80;
        #[cfg(windows)]
        {
            let _ = winmm::send_command(&format!("play {} from {} to {}", self.alias, start_ms, end_ms));
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if !self.ensure_device_open() {
            return;
        }
        #[cfg(windows)]
        {
            let _ = winmm::set_wave_volume(self.volume);
        }
    }

    pub fn get_volume(&self) -> f32 {
        self.volume
    }

    pub fn has_audio(&self) -> bool {
        self.mix_wav.is_some()
    }

    pub fn get_waveform_peaks(&self) -> &[f32] {
        &self.waveform_peaks
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let _ = winmm::send_command(&format!("stop {}", self.alias));
            let _ = winmm::send_command(&format!("close {}", self.alias));
        }
        if let Some(path) = &self.mix_wav {
            let _ = std::fs::remove_file(path);
        }
    }
}
