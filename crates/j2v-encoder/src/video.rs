//! Hardware and software video encoder planning, probing, and FFmpeg argument construction.
//!
//! Shared between CLI `render` and MCP `render_video` so both entry points produce
//! identical FFmpeg invocations and fallback semantics.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Supported video encoder selections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VideoEncoderKind {
    /// CPU `libx264` (default).
    Software,
    /// Probe available hardware encoders in platform-preferred order and fall back to `libx264`.
    Auto,
    /// Intel Quick Sync Video (`h264_qsv`).
    Qsv,
    /// NVIDIA NVENC (`h264_nvenc`).
    Nvenc,
    /// AMD Advanced Media Framework (`h264_amf`).
    Amf,
    /// Apple VideoToolbox (`h264_videotoolbox`).
    VideoToolbox,
    /// Linux VAAPI (`h264_vaapi`).
    Vaapi,
    /// CPU `libvpx-vp9` (automatically used when `--alpha` is enabled).
    Vp9Alpha,
}

impl VideoEncoderKind {
    /// Parses a CLI/MCP/env encoder string.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "software" | "libx264" | "x264" | "cpu" => Ok(Self::Software),
            "auto" => Ok(Self::Auto),
            "qsv" | "h264_qsv" => Ok(Self::Qsv),
            "nvenc" | "h264_nvenc" => Ok(Self::Nvenc),
            "amf" | "h264_amf" => Ok(Self::Amf),
            "videotoolbox" | "h264_videotoolbox" | "vt" => Ok(Self::VideoToolbox),
            "vaapi" | "h264_vaapi" => Ok(Self::Vaapi),
            other => Err(format!(
                "Unknown video encoder '{}'. Expected one of: software, auto, qsv, nvenc, amf, videotoolbox, vaapi",
                other
            )),
        }
    }

    /// Resolves the requested encoder from an optional CLI/MCP parameter and `J2V_ENCODER`.
    /// Precedence: explicit CLI/MCP argument > `J2V_ENCODER` env var > `Software`.
    pub fn resolve(explicit: Option<&str>) -> Result<Self, String> {
        if let Some(val) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            return Self::parse(val);
        }
        if let Ok(env_val) = std::env::var("J2V_ENCODER") {
            let trimmed = env_val.trim();
            if !trimmed.is_empty() {
                return Self::parse(trimmed);
            }
        }
        Ok(Self::Software)
    }

    /// Canonical short label for `--encoder` reporting.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Auto => "auto",
            Self::Qsv => "qsv",
            Self::Nvenc => "nvenc",
            Self::Amf => "amf",
            Self::VideoToolbox => "videotoolbox",
            Self::Vaapi => "vaapi",
            Self::Vp9Alpha => "libvpx-vp9",
        }
    }

    /// FFmpeg `-c:v` encoder name.
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            Self::Software | Self::Auto => "libx264",
            Self::Qsv => "h264_qsv",
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::VideoToolbox => "h264_videotoolbox",
            Self::Vaapi => "h264_vaapi",
            Self::Vp9Alpha => "libvpx-vp9",
        }
    }

    /// True if this is a hardware H.264 encoder.
    pub fn is_hardware(self) -> bool {
        matches!(
            self,
            Self::Qsv | Self::Nvenc | Self::Amf | Self::VideoToolbox | Self::Vaapi
        )
    }
}

/// Rate-control mode used by the encoder plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityMode {
    Crf,
    Bitrate,
}

impl QualityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Crf => "crf",
            Self::Bitrate => "bitrate",
        }
    }
}

/// Input parameters for constructing an [`EncoderPlan`].
#[derive(Debug, Clone)]
pub struct VideoEncodeRequest {
    pub kind: VideoEncoderKind,
    pub preset: String,
    pub encoder_preset: Option<String>,
    pub crf: u8,
    pub bitrate: Option<String>,
    pub alpha: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for VideoEncodeRequest {
    fn default() -> Self {
        Self {
            kind: VideoEncoderKind::Software,
            preset: "fast".to_string(),
            encoder_preset: None,
            crf: 18,
            bitrate: None,
            alpha: false,
            width: 1920,
            height: 1080,
        }
    }
}

/// Resolved FFmpeg encoder invocation and metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderPlan {
    pub requested: VideoEncoderKind,
    pub used: VideoEncoderKind,
    pub ffmpeg_name: &'static str,
    /// Arguments that must appear before `-i` (e.g. `-vaapi_device`).
    pub prefix_args: Vec<String>,
    /// Codec, pixel-format, preset, filter, and rate-control arguments.
    pub codec_args: Vec<String>,
    pub quality_mode: QualityMode,
    pub effective_preset: String,
    pub fallback_reason: Option<String>,
}

impl EncoderPlan {
    /// Applies prefix arguments (if any) before `-i` on `cmd`.
    pub fn apply_prefix_args(&self, cmd: &mut Command) {
        for arg in &self.prefix_args {
            cmd.arg(arg);
        }
    }

    /// Applies codec and rate-control arguments on `cmd`.
    pub fn apply_codec_args(&self, cmd: &mut Command) {
        for arg in &self.codec_args {
            cmd.arg(arg);
        }
    }

    /// Returns true if the selected encoder natively consumes semi-planar `nv12`
    /// input without an FFmpeg `yuv420p -> nv12` swscale/interleave step.
    pub fn prefers_nv12_input(&self) -> bool {
        matches!(self.used, VideoEncoderKind::Qsv | VideoEncoderKind::Vaapi)
    }
}

/// Maps an x264 preset name to the nearest vendor-specific preset.
pub fn map_vendor_preset(kind: VideoEncoderKind, x264_preset: &str) -> String {
    let p = x264_preset.trim().to_ascii_lowercase();
    match kind {
        VideoEncoderKind::Software | VideoEncoderKind::Auto | VideoEncoderKind::Vp9Alpha => {
            if p.is_empty() {
                "fast".to_string()
            } else {
                p
            }
        }
        VideoEncoderKind::Qsv => match p.as_str() {
            "ultrafast" | "superfast" | "veryfast" => "veryfast".to_string(),
            "faster" => "faster".to_string(),
            "fast" | "" => "fast".to_string(),
            "medium" => "medium".to_string(),
            "slow" | "slower" | "veryslow" => "slow".to_string(),
            other => other.to_string(),
        },
        VideoEncoderKind::Nvenc => match p.as_str() {
            "ultrafast" => "p1".to_string(),
            "superfast" => "p2".to_string(),
            "veryfast" => "p3".to_string(),
            "faster" => "p4".to_string(),
            "fast" | "" => "p5".to_string(),
            "medium" => "p6".to_string(),
            "slow" | "slower" | "veryslow" => "p7".to_string(),
            other => other.to_string(),
        },
        VideoEncoderKind::Amf => match p.as_str() {
            "ultrafast" | "superfast" | "veryfast" => "speed".to_string(),
            "faster" | "fast" | "medium" | "" => "balanced".to_string(),
            "slow" | "slower" | "veryslow" => "quality".to_string(),
            other => other.to_string(),
        },
        VideoEncoderKind::VideoToolbox | VideoEncoderKind::Vaapi => String::new(),
    }
}

/// Maps an x264 CRF value (0..=51, lower is better) to VideoToolbox `-q:v` (1..=100, higher is better).
pub fn map_crf_to_videotoolbox_q(crf: u8) -> u8 {
    let clamped = crf.min(51) as f64;
    let q = ((51.0 - clamped) / 51.0 * 100.0).round();
    (q as i32).clamp(1, 100) as u8
}

/// Platform-preferred probe order for `--encoder auto`.
pub fn auto_probe_candidates() -> &'static [VideoEncoderKind] {
    if cfg!(target_os = "macos") {
        &[VideoEncoderKind::VideoToolbox]
    } else if cfg!(target_os = "windows") {
        &[
            VideoEncoderKind::Nvenc,
            VideoEncoderKind::Qsv,
            VideoEncoderKind::Amf,
        ]
    } else {
        &[
            VideoEncoderKind::Nvenc,
            VideoEncoderKind::Vaapi,
            VideoEncoderKind::Qsv,
        ]
    }
}

static PROBE_CACHE: OnceLock<Mutex<HashMap<VideoEncoderKind, Result<(), String>>>> =
    OnceLock::new();

/// Probes whether `kind` can actually encode a tiny test stream on the current machine.
/// Results are cached per process.
pub fn probe_encoder(kind: VideoEncoderKind) -> Result<(), String> {
    if matches!(kind, VideoEncoderKind::Software | VideoEncoderKind::Vp9Alpha) {
        return Ok(());
    }

    let cache = PROBE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(lock) = cache.lock() {
        if let Some(cached) = lock.get(&kind) {
            return cached.clone();
        }
    }

    let res = run_ffmpeg_encoder_probe(kind);
    if let Ok(mut lock) = cache.lock() {
        lock.insert(kind, res.clone());
    }
    res
}

fn vaapi_device_path() -> String {
    std::env::var("J2V_VAAPI_DEVICE")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/dev/dri/renderD128".to_string())
}

fn build_concrete_plan(
    requested: VideoEncoderKind,
    used: VideoEncoderKind,
    req: &VideoEncodeRequest,
    fallback_reason: Option<String>,
) -> EncoderPlan {
    let quality_mode = if req.bitrate.is_some() {
        QualityMode::Bitrate
    } else {
        QualityMode::Crf
    };
    let crf = req.crf.min(51);

    let effective_preset = req
        .encoder_preset
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| map_vendor_preset(used, &req.preset));

    let mut prefix_args = Vec::new();
    let mut codec_args = Vec::new();

    match used {
        VideoEncoderKind::Vp9Alpha => {
            codec_args.extend([
                "-c:v".to_string(),
                "libvpx-vp9".to_string(),
                "-pix_fmt".to_string(),
                "yuva420p".to_string(),
                "-auto-alt-ref".to_string(),
                "0".to_string(),
                "-row-mt".to_string(),
                "1".to_string(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend(["-b:v".to_string(), b.to_string()]);
                }
                None => {
                    codec_args.extend([
                        "-b:v".to_string(),
                        "0".to_string(),
                        "-crf".to_string(),
                        crf.to_string(),
                    ]);
                }
            }
        }
        VideoEncoderKind::Software | VideoEncoderKind::Auto => {
            codec_args.extend([
                "-c:v".to_string(),
                "libx264".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-preset".to_string(),
                effective_preset.clone(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend(["-b:v".to_string(), b.to_string()]);
                }
                None => {
                    codec_args.extend(["-crf".to_string(), crf.to_string()]);
                }
            }
        }
        VideoEncoderKind::Qsv => {
            codec_args.extend([
                "-c:v".to_string(),
                "h264_qsv".to_string(),
                "-pix_fmt".to_string(),
                "nv12".to_string(),
                "-preset".to_string(),
                effective_preset.clone(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend(["-b:v".to_string(), b.to_string()]);
                }
                None => {
                    codec_args.extend([
                        "-global_quality".to_string(),
                        crf.max(1).to_string(),
                        "-look_ahead".to_string(),
                        "0".to_string(),
                    ]);
                }
            }
        }
        VideoEncoderKind::Nvenc => {
            codec_args.extend([
                "-c:v".to_string(),
                "h264_nvenc".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-preset".to_string(),
                effective_preset.clone(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend([
                        "-rc".to_string(),
                        "vbr".to_string(),
                        "-b:v".to_string(),
                        b.to_string(),
                    ]);
                }
                None => {
                    codec_args.extend([
                        "-tune".to_string(),
                        "hq".to_string(),
                        "-rc".to_string(),
                        "vbr".to_string(),
                        "-cq".to_string(),
                        crf.to_string(),
                        "-b:v".to_string(),
                        "0".to_string(),
                    ]);
                }
            }
        }
        VideoEncoderKind::Amf => {
            codec_args.extend([
                "-c:v".to_string(),
                "h264_amf".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-quality".to_string(),
                effective_preset.clone(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend([
                        "-rc".to_string(),
                        "vbr_peak".to_string(),
                        "-b:v".to_string(),
                        b.to_string(),
                    ]);
                }
                None => {
                    codec_args.extend([
                        "-rc".to_string(),
                        "cqp".to_string(),
                        "-qp_i".to_string(),
                        crf.to_string(),
                        "-qp_p".to_string(),
                        crf.to_string(),
                    ]);
                }
            }
        }
        VideoEncoderKind::VideoToolbox => {
            codec_args.extend([
                "-c:v".to_string(),
                "h264_videotoolbox".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
                "-allow_sw".to_string(),
                "0".to_string(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend(["-b:v".to_string(), b.to_string()]);
                }
                None => {
                    let q = map_crf_to_videotoolbox_q(crf);
                    codec_args.extend(["-q:v".to_string(), q.to_string()]);
                }
            }
        }
        VideoEncoderKind::Vaapi => {
            prefix_args.extend(["-vaapi_device".to_string(), vaapi_device_path()]);
            codec_args.extend([
                "-vf".to_string(),
                "format=nv12,hwupload".to_string(),
                "-c:v".to_string(),
                "h264_vaapi".to_string(),
            ]);
            match req.bitrate.as_deref() {
                Some(b) => {
                    codec_args.extend(["-b:v".to_string(), b.to_string()]);
                }
                None => {
                    codec_args.extend(["-qp".to_string(), crf.max(1).to_string()]);
                }
            }
        }
    }

    EncoderPlan {
        requested,
        used,
        ffmpeg_name: used.ffmpeg_name(),
        prefix_args,
        codec_args,
        quality_mode,
        effective_preset,
        fallback_reason,
    }
}

fn run_ffmpeg_encoder_probe(kind: VideoEncoderKind) -> Result<(), String> {
    let dummy_req = VideoEncodeRequest {
        kind,
        preset: "fast".to_string(),
        encoder_preset: None,
        crf: 22,
        bitrate: None,
        alpha: false,
        width: 256,
        height: 144,
    };
    let plan = build_concrete_plan(kind, kind, &dummy_req, None);

    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.arg("-hide_banner").arg("-loglevel").arg("error");
    plan.apply_prefix_args(&mut cmd);
    cmd.arg("-f")
        .arg("lavfi")
        .arg("-i")
        .arg("color=black:s=256x144:r=30:d=0.1")
        .arg("-frames:v")
        .arg("2")
        .arg("-an");
    plan.apply_codec_args(&mut cmd);
    cmd.arg("-f")
        .arg("null")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg probe for {}: {}", kind.ffmpeg_name(), e))?;

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                let mut err_text = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    use std::io::Read as _;
                    let _ = stderr.read_to_string(&mut err_text);
                }
                let tail = err_text
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("ffmpeg exited with non-zero status");
                return Err(format!(
                    "Encoder '{}' probe failed: {}",
                    kind.ffmpeg_name(),
                    tail.trim()
                ));
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Encoder '{}' probe timed out after 5s",
                        kind.ffmpeg_name()
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Error waiting for '{}' probe: {}",
                    kind.ffmpeg_name(),
                    e
                ));
            }
        }
    }
}

/// Plans the video encoder invocation using a custom capability prober (for testing) or
/// [`probe_encoder`].
pub fn plan_with_prober<F>(
    req: &VideoEncodeRequest,
    candidates: &[VideoEncoderKind],
    mut prober: F,
) -> Result<EncoderPlan, String>
where
    F: FnMut(VideoEncoderKind) -> Result<(), String>,
{
    let requested = req.kind;

    // 1. Alpha WebM always uses software libvpx-vp9; hardware VP9 encoders do not carry alpha.
    if req.alpha {
        let fallback_reason = if requested != VideoEncoderKind::Software {
            Some("alpha requires libvpx-vp9".to_string())
        } else {
            None
        };
        return Ok(build_concrete_plan(
            requested,
            VideoEncoderKind::Vp9Alpha,
            req,
            fallback_reason,
        ));
    }

    // 2. Hardware H.264 encoders require even dimensions.
    let even_dims = req.width.is_multiple_of(2) && req.height.is_multiple_of(2);
    if !even_dims {
        if requested.is_hardware() {
            return Err(format!(
                "Hardware encoder '{}' requires even width and height (got {}x{}); use --encoder software or --encoder auto",
                requested.ffmpeg_name(),
                req.width,
                req.height
            ));
        }
        if requested == VideoEncoderKind::Auto {
            return Ok(build_concrete_plan(
                requested,
                VideoEncoderKind::Software,
                req,
                Some(format!(
                    "odd frame dimensions ({}x{}) require software libx264",
                    req.width, req.height
                )),
            ));
        }
    }

    // 3. Resolve encoder kind.
    match requested {
        VideoEncoderKind::Software | VideoEncoderKind::Vp9Alpha => Ok(build_concrete_plan(
            VideoEncoderKind::Software,
            VideoEncoderKind::Software,
            req,
            None,
        )),
        VideoEncoderKind::Auto => {
            let mut last_err = None;
            for &cand in candidates {
                match prober(cand) {
                    Ok(()) => {
                        return Ok(build_concrete_plan(requested, cand, req, None));
                    }
                    Err(e) => {
                        last_err = Some(e);
                    }
                }
            }
            let reason = last_err.unwrap_or_else(|| "no hardware encoder available".to_string());
            Ok(build_concrete_plan(
                requested,
                VideoEncoderKind::Software,
                req,
                Some(reason),
            ))
        }
        hw if hw.is_hardware() => {
            prober(hw).map_err(|e| {
                format!(
                    "{}. Use --encoder software or --encoder auto to fall back automatically.",
                    e
                )
            })?;
            Ok(build_concrete_plan(requested, hw, req, None))
        }
        _ => unreachable!(),
    }
}

/// Plans the video encoder invocation using real FFmpeg capability probing.
pub fn plan_video_encoder(req: &VideoEncodeRequest) -> Result<EncoderPlan, String> {
    plan_with_prober(req, auto_probe_candidates(), probe_encoder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_software_default_plan_matches_legacy_args() {
        let req = VideoEncodeRequest::default();
        let plan = plan_with_prober(&req, &[], |_| Ok(())).unwrap();
        assert_eq!(plan.requested, VideoEncoderKind::Software);
        assert_eq!(plan.used, VideoEncoderKind::Software);
        assert_eq!(plan.ffmpeg_name, "libx264");
        assert!(plan.prefix_args.is_empty());
        assert_eq!(
            plan.codec_args,
            vec![
                "-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "fast", "-crf", "18"
            ]
        );
        assert_eq!(plan.quality_mode, QualityMode::Crf);
        assert_eq!(plan.fallback_reason, None);
    }

    #[test]
    fn test_alpha_forces_vp9_and_records_fallback_reason() {
        let req = VideoEncodeRequest {
            kind: VideoEncoderKind::Qsv,
            alpha: true,
            crf: 18,
            ..Default::default()
        };
        let plan = plan_with_prober(&req, &[], |_| Err("not called".to_string())).unwrap();
        assert_eq!(plan.used, VideoEncoderKind::Vp9Alpha);
        assert_eq!(plan.ffmpeg_name, "libvpx-vp9");
        assert_eq!(
            plan.fallback_reason.as_deref(),
            Some("alpha requires libvpx-vp9")
        );
        assert_eq!(
            plan.codec_args,
            vec![
                "-c:v",
                "libvpx-vp9",
                "-pix_fmt",
                "yuva420p",
                "-auto-alt-ref",
                "0",
                "-row-mt",
                "1",
                "-b:v",
                "0",
                "-crf",
                "18"
            ]
        );
    }

    #[test]
    fn test_odd_dimensions_handling() {
        let req_explicit = VideoEncodeRequest {
            kind: VideoEncoderKind::Nvenc,
            width: 1921,
            height: 1080,
            ..Default::default()
        };
        assert!(plan_with_prober(&req_explicit, &[], |_| Ok(())).is_err());

        let req_auto = VideoEncodeRequest {
            kind: VideoEncoderKind::Auto,
            width: 1921,
            height: 1080,
            ..Default::default()
        };
        let plan =
            plan_with_prober(&req_auto, &[VideoEncoderKind::Nvenc], |_| Ok(())).unwrap();
        assert_eq!(plan.used, VideoEncoderKind::Software);
        assert!(plan.fallback_reason.is_some());
    }

    #[test]
    fn test_auto_picks_first_passing_or_falls_back_to_software() {
        let req = VideoEncodeRequest {
            kind: VideoEncoderKind::Auto,
            preset: "ultrafast".to_string(),
            crf: 22,
            ..Default::default()
        };
        let candidates = [VideoEncoderKind::Nvenc, VideoEncoderKind::Qsv];

        let plan_qsv = plan_with_prober(&req, &candidates, |k| {
            if k == VideoEncoderKind::Qsv {
                Ok(())
            } else {
                Err("nvenc unavailable".to_string())
            }
        })
        .unwrap();
        assert_eq!(plan_qsv.used, VideoEncoderKind::Qsv);
        assert_eq!(plan_qsv.ffmpeg_name, "h264_qsv");
        assert_eq!(plan_qsv.effective_preset, "veryfast");
        assert_eq!(plan_qsv.fallback_reason, None);
        assert!(plan_qsv.prefers_nv12_input());
        assert!(plan_qsv
            .codec_args
            .windows(2)
            .any(|w| w == ["-pix_fmt", "nv12"]));

        let plan_sw =
            plan_with_prober(&req, &candidates, |_| Err("no hw".to_string())).unwrap();
        assert_eq!(plan_sw.used, VideoEncoderKind::Software);
        assert_eq!(plan_sw.ffmpeg_name, "libx264");
        assert_eq!(plan_sw.fallback_reason.as_deref(), Some("no hw"));
        assert!(!plan_sw.prefers_nv12_input());
    }

    #[test]
    fn test_vendor_preset_and_quality_mappings() {
        assert_eq!(map_crf_to_videotoolbox_q(18), 65);
        assert_eq!(map_crf_to_videotoolbox_q(0), 100);
        assert_eq!(map_crf_to_videotoolbox_q(51), 1);

        assert_eq!(map_vendor_preset(VideoEncoderKind::Nvenc, "ultrafast"), "p1");
        assert_eq!(map_vendor_preset(VideoEncoderKind::Nvenc, "fast"), "p5");
        assert_eq!(map_vendor_preset(VideoEncoderKind::Nvenc, "veryslow"), "p7");

        assert_eq!(map_vendor_preset(VideoEncoderKind::Amf, "veryfast"), "speed");
        assert_eq!(map_vendor_preset(VideoEncoderKind::Amf, "fast"), "balanced");
        assert_eq!(map_vendor_preset(VideoEncoderKind::Amf, "slow"), "quality");

        let vaapi_req = VideoEncodeRequest {
            kind: VideoEncoderKind::Vaapi,
            crf: 20,
            ..Default::default()
        };
        let vaapi_plan = plan_with_prober(&vaapi_req, &[], |_| Ok(())).unwrap();
        assert_eq!(vaapi_plan.prefix_args[0], "-vaapi_device");
        assert!(vaapi_plan
            .codec_args
            .windows(2)
            .any(|w| w == ["-vf", "format=nv12,hwupload"]));
    }

    #[test]
    fn test_explicit_flag_precedence_over_env() {
        std::env::set_var("J2V_ENCODER", "qsv");
        assert_eq!(
            VideoEncoderKind::resolve(None).unwrap(),
            VideoEncoderKind::Qsv
        );
        // Explicit `--encoder software` must win over `J2V_ENCODER=qsv`
        assert_eq!(
            VideoEncoderKind::resolve(Some("software")).unwrap(),
            VideoEncoderKind::Software
        );
        std::env::remove_var("J2V_ENCODER");
        assert_eq!(
            VideoEncoderKind::resolve(None).unwrap(),
            VideoEncoderKind::Software
        );
    }

    #[test]
    fn test_real_hardware_probe_when_enabled() {
        if std::env::var("J2V_TEST_HW_ENCODE").is_err() {
            return;
        }
        let req = VideoEncodeRequest {
            kind: VideoEncoderKind::Auto,
            ..Default::default()
        };
        let plan = plan_video_encoder(&req).expect("auto plan must succeed");
        assert!(!plan.ffmpeg_name.is_empty());
    }
}
