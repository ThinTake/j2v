use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, ISize};

#[derive(Debug, Clone)]
pub struct VideoMetadata {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: f64,
}

pub struct ActiveStream {
    child: Child,
    stdout: BufReader<std::process::ChildStdout>,
    current_time: f64,
    frame_dur: f64,
    frame_bytes: usize,
    _width: u32,
    _height: u32,
}

impl Drop for ActiveStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl ActiveStream {
    pub fn read_next_frame(&mut self) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; self.frame_bytes];
        self.stdout
            .read_exact(&mut buf)
            .map_err(|e| format!("Failed to read frame bytes from ffmpeg: {}", e))?;
        self.current_time += self.frame_dur;
        Ok(buf)
    }
}

#[derive(Clone, Default)]
pub struct VideoCache {
    base_dir: Option<PathBuf>,
    metadata_cache: Arc<Mutex<HashMap<String, VideoMetadata>>>,
    active_streams: Arc<Mutex<HashMap<String, ActiveStream>>>,
    frame_cache: Arc<Mutex<HashMap<String, Image>>>,
}

impl VideoCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            base_dir: Some(base_dir.as_ref().to_path_buf()),
            ..Default::default()
        }
    }

    pub fn set_base_dir(&mut self, base_dir: impl AsRef<Path>) {
        self.base_dir = Some(base_dir.as_ref().to_path_buf());
    }

    pub fn resolve_path(&self, src: &str) -> String {
        if src.starts_with("http://") || src.starts_with("https://") {
            src.to_string()
        } else if let Some(ref base) = self.base_dir {
            let candidate = base.join(src);
            if candidate.exists() {
                candidate.to_string_lossy().to_string()
            } else {
                src.to_string()
            }
        } else {
            src.to_string()
        }
    }

    pub fn get_metadata(&self, src: &str) -> Result<VideoMetadata, String> {
        let path = self.resolve_path(src);
        let mut meta_map = self.metadata_cache.lock().map_err(|e| e.to_string())?;
        if let Some(meta) = meta_map.get(&path) {
            return Ok(meta.clone());
        }

        let meta = probe_metadata(&path)?;
        meta_map.insert(path, meta.clone());
        Ok(meta)
    }

    pub fn get_frame(&self, src: &str, media_time: f64) -> Result<Image, String> {
        let path = self.resolve_path(src);
        let meta = self.get_metadata(src)?;

        let target_time = if meta.duration > 0.0 {
            media_time.min(meta.duration).max(0.0)
        } else {
            media_time.max(0.0)
        };

        // Cache key by quantized frame index
        let frame_num = (target_time * meta.fps).round() as i64;
        let cache_key = format!("{}:{}", path, frame_num);

        {
            let frame_map = self.frame_cache.lock().map_err(|e| e.to_string())?;
            if let Some(img) = frame_map.get(&cache_key) {
                return Ok(img.clone());
            }
        }

        // Try streaming decoder pipe
        let mut streams = self.active_streams.lock().map_err(|e| e.to_string())?;
        let mut rgba_bytes = None;

        if let Some(stream) = streams.get_mut(&path) {
            let dt = target_time - stream.current_time;
            // Next sequential frame or within 2 frames
            if dt >= -0.01 && dt <= stream.frame_dur * 2.5 {
                if let Ok(bytes) = stream.read_next_frame() {
                    rgba_bytes = Some(bytes);
                }
            }
        }

        // If active stream wasn't available or was out of sync, restart stream or extract
        if rgba_bytes.is_none() {
            streams.remove(&path);
            if let Ok(mut new_stream) = spawn_stream(&path, target_time, meta.width, meta.height, meta.fps) {
                if let Ok(bytes) = new_stream.read_next_frame() {
                    rgba_bytes = Some(bytes);
                    streams.insert(path.clone(), new_stream);
                }
            }
        }

        let bytes = match rgba_bytes {
            Some(b) => b,
            None => extract_single_frame(&path, target_time, meta.width, meta.height)?,
        };

        let image = make_image_from_rgba(meta.width, meta.height, &bytes)
            .ok_or_else(|| "Failed to create Skia Image from video RGBA bytes".to_string())?;

        {
            let mut frame_map = self.frame_cache.lock().map_err(|e| e.to_string())?;
            if frame_map.len() > 64 {
                frame_map.clear();
            }
            frame_map.insert(cache_key, image.clone());
        }

        Ok(image)
    }
}

fn probe_metadata(path: &str) -> Result<VideoMetadata, String> {
    let output = Command::new("ffprobe")
        .arg("-v")
        .arg("error")
        .arg("-select_streams")
        .arg("v:0")
        .arg("-show_entries")
        .arg("stream=width,height,r_frame_rate,duration")
        .arg("-of")
        .arg("json")
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run ffprobe on '{}': {}", path, e))?;

    if !output.status.success() {
        return Err(format!("ffprobe exited with error for '{}'", path));
    }

    let json_val: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Failed to parse ffprobe json: {}", e))?;

    let stream = json_val
        .get("streams")
        .and_then(|s| s.get(0))
        .ok_or_else(|| format!("No video stream found in '{}'", path))?;

    let width = stream.get("width").and_then(|w| w.as_u64()).unwrap_or(0) as u32;
    let height = stream.get("height").and_then(|h| h.as_u64()).unwrap_or(0) as u32;

    let duration = stream
        .get("duration")
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| stream.get("duration").and_then(|d| d.as_f64()))
        .unwrap_or(0.0);

    let fps = stream
        .get("r_frame_rate")
        .and_then(|r| r.as_str())
        .and_then(|s| {
            if let Some((num, den)) = s.split_once('/') {
                let n = num.parse::<f64>().ok()?;
                let d = den.parse::<f64>().ok()?;
                if d > 0.0 {
                    Some(n / d)
                } else {
                    None
                }
            } else {
                s.parse::<f64>().ok()
            }
        })
        .unwrap_or(30.0);

    if width == 0 || height == 0 {
        return Err(format!("Invalid video dimensions for '{}': {}x{}", path, width, height));
    }

    Ok(VideoMetadata {
        width,
        height,
        fps,
        duration,
    })
}

fn spawn_stream(
    path: &str,
    start_time: f64,
    width: u32,
    height: u32,
    fps: f64,
) -> Result<ActiveStream, String> {
    let mut child = Command::new("ffmpeg")
        .arg("-ss")
        .arg(format!("{:.4}", start_time.max(0.0)))
        .arg("-i")
        .arg(path)
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg: {}", e))?;

    let stdout = child.stdout.take().ok_or_else(|| "Failed to capture ffmpeg stdout".to_string())?;
    let reader = BufReader::new(stdout);
    let frame_dur = if fps > 0.0 { 1.0 / fps } else { 1.0 / 30.0 };
    let frame_bytes = (width * height * 4) as usize;

    Ok(ActiveStream {
        child,
        stdout: reader,
        current_time: start_time,
        frame_dur,
        frame_bytes,
        _width: width,
        _height: height,
    })
}

fn extract_single_frame(
    path: &str,
    time: f64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let output = Command::new("ffmpeg")
        .arg("-ss")
        .arg(format!("{:.4}", time.max(0.0)))
        .arg("-i")
        .arg(path)
        .arg("-vframes")
        .arg("1")
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to run ffmpeg: {}", e))?;

    let expected = (width * height * 4) as usize;
    if output.stdout.len() >= expected {
        Ok(output.stdout[..expected].to_vec())
    } else {
        Err(format!(
            "Incomplete frame data from ffmpeg: expected {}, got {}",
            expected,
            output.stdout.len()
        ))
    }
}

fn make_image_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Image> {
    let info = ImageInfo::new(
        ISize::new(width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let data = Data::new_copy(rgba);
    skia_safe::images::raster_from_data(&info, data, (width * 4) as usize)
}
