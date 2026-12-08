use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, ISize};

/// Hardware decode acceleration mode for `<video>` sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HwAccelMode {
    /// Software decoding (default).
    #[default]
    None,
    /// Let FFmpeg select an available hardware decoder (`-hwaccel auto`).
    Auto,
    /// Windows Direct3D 11 Video Acceleration (`-hwaccel d3d11va`).
    D3d11va,
    /// Linux VAAPI (`-hwaccel vaapi`).
    Vaapi,
    /// Apple VideoToolbox (`-hwaccel videotoolbox`).
    VideoToolbox,
    /// NVIDIA CUDA/NVDEC (`-hwaccel cuda`).
    Cuda,
}

impl HwAccelMode {
    /// Parses a CLI/MCP/env hardware decode string.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "software" | "sw" | "off" | "false" => Ok(Self::None),
            "auto" => Ok(Self::Auto),
            "d3d11va" | "d3d11" => Ok(Self::D3d11va),
            "vaapi" => Ok(Self::Vaapi),
            "videotoolbox" | "vt" => Ok(Self::VideoToolbox),
            "cuda" | "nvdec" => Ok(Self::Cuda),
            other => Err(format!(
                "Unknown hwaccel mode '{}'. Expected one of: none, auto, d3d11va, vaapi, videotoolbox, cuda",
                other
            )),
        }
    }

    /// Resolves hardware decode mode with precedence: explicit argument > `J2V_HWACCEL` > `None`.
    pub fn resolve(explicit: Option<&str>) -> Result<Self, String> {
        if let Some(val) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            return Self::parse(val);
        }
        if let Ok(env_val) = std::env::var("J2V_HWACCEL") {
            let trimmed = env_val.trim();
            if !trimmed.is_empty() {
                return Self::parse(trimmed);
            }
        }
        Ok(Self::None)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Auto => "auto",
            Self::D3d11va => "d3d11va",
            Self::Vaapi => "vaapi",
            Self::VideoToolbox => "videotoolbox",
            Self::Cuda => "cuda",
        }
    }

    pub fn ffmpeg_arg(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Auto => Some("auto"),
            Self::D3d11va => Some("d3d11va"),
            Self::Vaapi => Some("vaapi"),
            Self::VideoToolbox => Some("videotoolbox"),
            Self::Cuda => Some("cuda"),
        }
    }
}

/// Process-level options for `<video>` frame decoding.
#[derive(Debug, Clone, Default)]
pub struct VideoDecodeOptions {
    pub hwaccel: HwAccelMode,
    pub vaapi_device: Option<String>,
}

impl VideoDecodeOptions {
    pub fn from_hwaccel(hwaccel: HwAccelMode) -> Self {
        let vaapi_device = std::env::var("J2V_VAAPI_DEVICE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            hwaccel,
            vaapi_device,
        }
    }

    pub fn software(&self) -> Self {
        Self {
            hwaccel: HwAccelMode::None,
            vaapi_device: None,
        }
    }
}

/// Builds the FFmpeg prefix arguments that must appear before `-ss` / `-i`.
pub fn build_decode_prefix_args(opts: &VideoDecodeOptions) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(hw) = opts.hwaccel.ffmpeg_arg() {
        args.push("-hwaccel".to_string());
        args.push(hw.to_string());
        if opts.hwaccel == HwAccelMode::Vaapi {
            let dev = opts
                .vaapi_device
                .as_deref()
                .unwrap_or("/dev/dri/renderD128");
            args.push("-vaapi_device".to_string());
            args.push(dev.to_string());
        }
    }
    args
}

/// Summary of `<video>` hardware decode usage and any fallback that occurred.
#[derive(Debug, Clone)]
pub struct VideoDecodeStats {
    pub requested: HwAccelMode,
    pub used: &'static str,
    pub fallback_reason: Option<String>,
}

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
    prefetched: Option<Vec<u8>>,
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
    fn read_raw_frame(&mut self) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; self.frame_bytes];
        self.stdout
            .read_exact(&mut buf)
            .map_err(|e| format!("Failed to read frame bytes from ffmpeg: {}", e))?;
        Ok(buf)
    }

    pub fn read_next_frame(&mut self) -> Result<Vec<u8>, String> {
        let buf = if let Some(first) = self.prefetched.take() {
            first
        } else {
            self.read_raw_frame()?
        };
        self.current_time += self.frame_dur;
        Ok(buf)
    }
}

#[inline]
fn should_skip_unread_frame(
    target_time: f64,
    next_unread_time: f64,
    frame_dur: f64,
    skips: usize,
) -> bool {
    target_time - next_unread_time > frame_dur * 0.5 && skips < 6
}

const MAX_STREAMS_PER_VIDEO: usize = 4;
const MAX_CACHED_FRAMES: usize = 96;

#[derive(Default)]
struct FrameLruCache {
    order: VecDeque<String>,
    map: HashMap<String, Image>,
}

impl FrameLruCache {
    fn get(&mut self, key: &str) -> Option<Image> {
        let img = self.map.get(key)?.clone();
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
            self.order.push_back(key.to_string());
        }
        Some(img)
    }

    fn insert(&mut self, key: String, image: Image) {
        if self.map.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        } else if self.map.len() >= MAX_CACHED_FRAMES {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, image);
    }
}

#[derive(Default)]
struct DecodeTracker {
    hw_succeeded: bool,
    fallback_reason: Option<String>,
}

#[derive(Clone, Default)]
pub struct VideoCache {
    base_dir: Option<PathBuf>,
    metadata_cache: Arc<Mutex<HashMap<String, VideoMetadata>>>,
    active_streams: Arc<Mutex<HashMap<String, Vec<ActiveStream>>>>,
    frame_cache: Arc<Mutex<FrameLruCache>>,
    decode_options: VideoDecodeOptions,
    decode_tracker: Arc<Mutex<DecodeTracker>>,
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

    pub fn with_decode_options(
        base_dir: impl AsRef<Path>,
        decode_options: VideoDecodeOptions,
    ) -> Self {
        Self {
            base_dir: Some(base_dir.as_ref().to_path_buf()),
            decode_options,
            ..Default::default()
        }
    }

    pub fn set_base_dir(&mut self, base_dir: impl AsRef<Path>) {
        self.base_dir = Some(base_dir.as_ref().to_path_buf());
    }

    pub fn set_decode_options(&mut self, decode_options: VideoDecodeOptions) {
        self.decode_options = decode_options;
    }

    pub fn decode_stats(&self) -> VideoDecodeStats {
        let requested = self.decode_options.hwaccel;
        if requested == HwAccelMode::None {
            return VideoDecodeStats {
                requested,
                used: "software",
                fallback_reason: None,
            };
        }

        if let Ok(tracker) = self.decode_tracker.lock() {
            if tracker.fallback_reason.is_some() && !tracker.hw_succeeded {
                return VideoDecodeStats {
                    requested,
                    used: "software",
                    fallback_reason: tracker.fallback_reason.clone(),
                };
            }
            return VideoDecodeStats {
                requested,
                used: requested.as_str(),
                fallback_reason: tracker.fallback_reason.clone(),
            };
        }

        VideoDecodeStats {
            requested,
            used: requested.as_str(),
            fallback_reason: None,
        }
    }

    fn record_hw_success(&self) {
        if let Ok(mut tracker) = self.decode_tracker.lock() {
            tracker.hw_succeeded = true;
        }
    }

    fn record_fallback(&self, reason: String) {
        if let Ok(mut tracker) = self.decode_tracker.lock() {
            if tracker.fallback_reason.is_none() {
                eprintln!(
                    "Warning: video hardware decode ({}) failed ({}); falling back to software.",
                    self.decode_options.hwaccel.as_str(),
                    reason
                );
                tracker.fallback_reason = Some(reason);
            }
        }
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
            let mut frame_cache = self.frame_cache.lock().map_err(|e| e.to_string())?;
            if let Some(img) = frame_cache.get(&cache_key) {
                return Ok(img);
            }
        }

        // Check out a matching ActiveStream from the pool (without holding the
        // mutex across any FFmpeg I/O or process spawns).
        let mut checked_out = {
            let mut streams = self.active_streams.lock().map_err(|e| e.to_string())?;
            streams.get_mut(&path).and_then(|vec| {
                let mut best: Option<(usize, f64)> = None;
                for (i, s) in vec.iter().enumerate() {
                    let dt = target_time - s.current_time;
                    if dt >= -0.01 && dt <= s.frame_dur * 6.5 {
                        let score = if dt >= 0.0 { dt } else { -dt };
                        if best.is_none_or(|(_, b_score)| score < b_score) {
                            best = Some((i, score));
                        }
                    }
                }
                best.map(|(idx, _)| vec.swap_remove(idx))
            })
        };

        let mut rgba_bytes = None;
        if let Some(mut stream) = checked_out.take() {
            let mut healthy = true;
            let mut skips = 0usize;
            while should_skip_unread_frame(
                target_time,
                stream.current_time,
                stream.frame_dur,
                skips,
            ) {
                if stream.read_next_frame().is_err() {
                    healthy = false;
                    break;
                }
                skips += 1;
            }
            if healthy {
                if let Ok(bytes) = stream.read_next_frame() {
                    rgba_bytes = Some(bytes);
                    checked_out = Some(stream);
                }
            }
        }

        // If no checked-out stream produced the target frame, spawn a fresh
        // decoder outside any lock.
        if rgba_bytes.is_none() {
            if let Ok(mut new_stream) = spawn_stream_with_fallback(
                self,
                &path,
                target_time,
                meta.width,
                meta.height,
                meta.fps,
            ) {
                if let Ok(bytes) = new_stream.read_next_frame() {
                    rgba_bytes = Some(bytes);
                    checked_out = Some(new_stream);
                }
            }
        }

        let evicted = if let Some(stream) = checked_out {
            let mut streams = self.active_streams.lock().map_err(|e| e.to_string())?;
            let vec = streams.entry(path.clone()).or_default();
            vec.push(stream);
            if vec.len() > MAX_STREAMS_PER_VIDEO {
                Some(vec.remove(0))
            } else {
                None
            }
        } else {
            None
        };
        // Drop evicted `ActiveStream` (which calls `child.kill()` + `child.wait()`)
        // strictly outside the `active_streams` mutex so worker threads don't stall.
        drop(evicted);

        let bytes = match rgba_bytes {
            Some(b) => b,
            None => extract_single_frame_with_fallback(
                self,
                &path,
                target_time,
                meta.width,
                meta.height,
            )?,
        };

        let image = make_image_from_rgba(meta.width, meta.height, &bytes)
            .ok_or_else(|| "Failed to create Skia Image from video RGBA bytes".to_string())?;

        {
            let mut frame_cache = self.frame_cache.lock().map_err(|e| e.to_string())?;
            frame_cache.insert(cache_key, image.clone());
        }

        Ok(image)
    }
}

fn probe_metadata(path: &str) -> Result<VideoMetadata, String> {
    let mut cmd = Command::new("ffprobe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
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
        return Err(format!(
            "Invalid video dimensions for '{}': {}x{}",
            path, width, height
        ));
    }

    Ok(VideoMetadata {
        width,
        height,
        fps,
        duration,
    })
}

fn spawn_stream_once(
    path: &str,
    start_time: f64,
    width: u32,
    height: u32,
    fps: f64,
    opts: &VideoDecodeOptions,
) -> Result<ActiveStream, String> {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    for arg in build_decode_prefix_args(opts) {
        cmd.arg(arg);
    }
    cmd.arg("-ss")
        .arg(format!("{:.4}", start_time.max(0.0)))
        .arg("-i")
        .arg(path);
    if opts.hwaccel != HwAccelMode::None {
        // Normalize NV12 hardware output to planar YUV420P before swscale -> RGBA
        // so chroma interpolation matches software decoding bit-for-bit.
        cmd.arg("-vf").arg("format=yuv420p");
    }
    let mut child = cmd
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

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture ffmpeg stdout".to_string())?;
    let reader = BufReader::new(stdout);
    let frame_dur = if fps > 0.0 { 1.0 / fps } else { 1.0 / 30.0 };
    let frame_bytes = (width * height * 4) as usize;

    Ok(ActiveStream {
        child,
        stdout: reader,
        current_time: start_time,
        frame_dur,
        frame_bytes,
        prefetched: None,
        _width: width,
        _height: height,
    })
}

fn spawn_stream_with_fallback(
    cache: &VideoCache,
    path: &str,
    start_time: f64,
    width: u32,
    height: u32,
    fps: f64,
) -> Result<ActiveStream, String> {
    if cache.decode_options.hwaccel != HwAccelMode::None {
        match spawn_stream_once(path, start_time, width, height, fps, &cache.decode_options) {
            Ok(mut s) => match s.read_raw_frame() {
                Ok(first_frame) => {
                    s.prefetched = Some(first_frame);
                    cache.record_hw_success();
                    return Ok(s);
                }
                Err(e) => {
                    let _ = s.child.kill();
                    let _ = s.child.wait();
                    cache.record_fallback(e);
                }
            },
            Err(e) => {
                cache.record_fallback(e);
            }
        }
    }

    spawn_stream_once(
        path,
        start_time,
        width,
        height,
        fps,
        &cache.decode_options.software(),
    )
}

fn extract_single_frame_once(
    path: &str,
    time: f64,
    width: u32,
    height: u32,
    opts: &VideoDecodeOptions,
) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    for arg in build_decode_prefix_args(opts) {
        cmd.arg(arg);
    }
    cmd.arg("-ss")
        .arg(format!("{:.4}", time.max(0.0)))
        .arg("-i")
        .arg(path)
        .arg("-vframes")
        .arg("1");
    if opts.hwaccel != HwAccelMode::None {
        cmd.arg("-vf").arg("format=yuv420p");
    }
    let output = cmd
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
    if output.status.success() && output.stdout.len() >= expected {
        let mut bytes = output.stdout;
        if bytes.len() > expected {
            bytes.truncate(expected);
        }
        Ok(bytes)
    } else {
        Err(format!(
            "Incomplete frame data from ffmpeg: expected {}, got {}",
            expected,
            output.stdout.len()
        ))
    }
}

fn extract_single_frame_with_fallback(
    cache: &VideoCache,
    path: &str,
    time: f64,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    if cache.decode_options.hwaccel != HwAccelMode::None {
        match extract_single_frame_once(path, time, width, height, &cache.decode_options) {
            Ok(bytes) => {
                cache.record_hw_success();
                return Ok(bytes);
            }
            Err(e) => {
                cache.record_fallback(e);
            }
        }
    }

    extract_single_frame_once(
        path,
        time,
        width,
        height,
        &cache.decode_options.software(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hwaccel_mode_parsing() {
        assert_eq!(HwAccelMode::parse("none").unwrap(), HwAccelMode::None);
        assert_eq!(HwAccelMode::parse("software").unwrap(), HwAccelMode::None);
        assert_eq!(HwAccelMode::parse("auto").unwrap(), HwAccelMode::Auto);
        assert_eq!(HwAccelMode::parse("D3D11VA").unwrap(), HwAccelMode::D3d11va);
        assert_eq!(HwAccelMode::parse("vaapi").unwrap(), HwAccelMode::Vaapi);
        assert_eq!(
            HwAccelMode::parse("videotoolbox").unwrap(),
            HwAccelMode::VideoToolbox
        );
        assert_eq!(HwAccelMode::parse("cuda").unwrap(), HwAccelMode::Cuda);
        assert!(HwAccelMode::parse("invalid_xyz").is_err());

        std::env::set_var("J2V_HWACCEL", "auto");
        assert_eq!(HwAccelMode::resolve(None).unwrap(), HwAccelMode::Auto);
        // Explicit `--hwaccel none` must win over `J2V_HWACCEL=auto`
        assert_eq!(
            HwAccelMode::resolve(Some("none")).unwrap(),
            HwAccelMode::None
        );
        std::env::remove_var("J2V_HWACCEL");
        assert_eq!(HwAccelMode::resolve(None).unwrap(), HwAccelMode::None);
    }

    #[test]
    fn test_decode_prefix_args_builder() {
        let none_opts = VideoDecodeOptions::default();
        assert!(build_decode_prefix_args(&none_opts).is_empty());

        let auto_opts = VideoDecodeOptions {
            hwaccel: HwAccelMode::Auto,
            vaapi_device: None,
        };
        assert_eq!(
            build_decode_prefix_args(&auto_opts),
            vec!["-hwaccel", "auto"]
        );

        let vaapi_opts = VideoDecodeOptions {
            hwaccel: HwAccelMode::Vaapi,
            vaapi_device: Some("/dev/dri/renderD129".to_string()),
        };
        assert_eq!(
            build_decode_prefix_args(&vaapi_opts),
            vec![
                "-hwaccel",
                "vaapi",
                "-vaapi_device",
                "/dev/dri/renderD129"
            ]
        );
    }

    #[test]
    fn test_hardware_decode_parity_and_fallback_when_enabled() {
        if std::env::var("J2V_TEST_HW_DECODE").is_err() {
            return;
        }
        let tmp = std::env::temp_dir().join(format!("j2v_hwdec_test_{}.mp4", std::process::id()));
        let gen_status = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=160x120:rate=30:duration=1",
                "-pix_fmt",
                "yuv420p",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "18",
            ])
            .arg(&tmp)
            .status();

        let Ok(status) = gen_status else {
            return;
        };
        if !status.success() {
            return;
        }

        let path_str = tmp.to_string_lossy().to_string();
        let sw_bytes = extract_single_frame_once(
            &path_str,
            0.2,
            160,
            120,
            &VideoDecodeOptions::default(),
        )
        .expect("software decode must succeed");

        let cache = VideoCache::with_decode_options(
            std::env::temp_dir(),
            VideoDecodeOptions::from_hwaccel(HwAccelMode::Auto),
        );
        let auto_bytes =
            extract_single_frame_with_fallback(&cache, &path_str, 0.2, 160, 120)
                .expect("auto decode with fallback must succeed");

        assert_eq!(sw_bytes.len(), auto_bytes.len());
        let mse: f64 = sw_bytes
            .iter()
            .zip(auto_bytes.iter())
            .map(|(&a, &b)| {
                let d = a as f64 - b as f64;
                d * d
            })
            .sum::<f64>()
            / sw_bytes.len() as f64;
        if mse > 0.0 {
            let psnr = 10.0 * ((255.0 * 255.0) / mse).log10();
            assert!(psnr >= 45.0, "Decode PSNR must be >= 45 dB, got {:.2}", psnr);
        }

        // Verify fallback when an unavailable hwaccel/device is requested
        let fallback_cache = VideoCache::with_decode_options(
            std::env::temp_dir(),
            VideoDecodeOptions {
                hwaccel: HwAccelMode::Vaapi,
                vaapi_device: Some("/dev/dri/nonexistent_j2v_device".to_string()),
            },
        );
        let fallback_bytes =
            extract_single_frame_with_fallback(&fallback_cache, &path_str, 0.2, 160, 120)
                .expect("invalid hwaccel must fall back to software");
        assert_eq!(sw_bytes, fallback_bytes);
        let stats = fallback_cache.decode_stats();
        assert_eq!(stats.used, "software");
        assert!(stats.fallback_reason.is_some());

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn test_frame_lru_evicts_oldest_only() {
        let mut lru = FrameLruCache::default();
        let bytes = vec![255u8; 4];
        let img = make_image_from_rgba(1, 1, &bytes).expect("1x1 image");
        for i in 0..MAX_CACHED_FRAMES {
            lru.insert(format!("k{}", i), img.clone());
        }
        // Touch k0 so k1 becomes the oldest
        assert!(lru.get("k0").is_some());
        lru.insert("k_new".to_string(), img);
        assert_eq!(lru.map.len(), MAX_CACHED_FRAMES);
        assert!(lru.map.contains_key("k0"));
        assert!(!lru.map.contains_key("k1"));
        assert!(lru.map.contains_key("k_new"));
    }

    #[test]
    fn test_should_skip_unread_frame_for_one_frame_jump() {
        let fd = 1.0 / 30.0;
        // Stream read frame 0 so `current_time == fd` (next unread frame is frame 1).
        // Seeking sequentially to frame 1 requires 0 skips.
        assert!(!should_skip_unread_frame(fd, fd, fd, 0));
        // Jumping 1 frame forward to frame 2 (`target == 2 * fd`) must skip frame 1.
        assert!(should_skip_unread_frame(2.0 * fd, fd, fd, 0));
        // After skipping frame 1, `current_time` becomes `2 * fd` and loop stops.
        assert!(!should_skip_unread_frame(2.0 * fd, 2.0 * fd, fd, 1));
        // At max skip count (6), skipping stops.
        assert!(!should_skip_unread_frame(8.0 * fd, fd, fd, 6));
    }
}
