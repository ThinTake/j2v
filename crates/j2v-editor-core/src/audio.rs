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
        };

        if segments.is_empty() {
            return player;
        }

        // Mix all audio segments into a preview WAV file at 48kHz
        match mix_segments(segments, cache, total_duration, 48000) {
            Ok(bus) => {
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
                    #[cfg(windows)]
                    {
                        let path_str = tmp.to_string_lossy();
                        let _ = winmm::send_command(&format!("close {}", player.alias));
                        let open_res = winmm::send_command(&format!(
                            "open \"{}\" type waveaudio alias {}",
                            path_str, player.alias
                        ));
                        if open_res.is_ok() {
                            let _ = winmm::send_command(&format!(
                                "set {} time format milliseconds",
                                player.alias
                            ));
                            let _ = winmm::set_wave_volume(player.volume);
                            player.mix_wav = Some(tmp);
                        } else {
                            let _ = std::fs::remove_file(&tmp);
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        player.mix_wav = Some(tmp);
                    }
                }
            }
            Err(e) => {
                eprintln!("[j2v-editor-core] Warning: Audio mixdown failed: {}", e);
            }
        }

        player
    }

    pub fn play(&mut self, start_sec: f64) {
        if self.mix_wav.is_none() {
            return;
        }
        self.is_playing = true;
        let ms = (start_sec * 1000.0).max(0.0).round() as u64;
        #[cfg(windows)]
        {
            let _ = winmm::send_command(&format!("play {} from {}", self.alias, ms));
        }
    }

    pub fn pause(&mut self) {
        if self.mix_wav.is_none() {
            return;
        }
        self.is_playing = false;
        #[cfg(windows)]
        {
            let _ = winmm::send_command(&format!("pause {}", self.alias));
        }
    }

    pub fn seek(&mut self, sec: f64) {
        if self.mix_wav.is_none() {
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

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if self.mix_wav.is_none() {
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
