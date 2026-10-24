# Video Encoding Pipeline & Standalone CLI Architecture

## 1. Overview

A core objective of `j2v-rs` is delivering a **compiler-free developer experience**. Neither users nor AI coding agents should ever have to install Rust, Cargo, C compilers, or native graphics libraries.

The application compiles into a single standalone binary (`j2v`) with:
1. **Embedded In-Memory FFmpeg:** Video frames render directly to hardware encoders without temporary files.
2. **Zero-IPC Architecture:** Eliminates Puppeteer, Chrome DevTools Protocol, web sockets, and HTTP streaming servers.
3. **Agent Diagnostic Tools:** Fast single-frame captures (`frame`), contact sheets (`strip`), and timeline metrics (`inspect`/`duration`).

```
                              j2v CLI Entrypoint
                                      │
         ┌───────────────┬────────────┴────────────┬──────────────┐
         ▼               ▼                         ▼              ▼
     `render`         `frame`                   `strip`       `duration`
(Full MP4 video)  (Single PNG frame)       (Filmstrip grid)  (DAG math)
         │               │                         │
         │               └────────────┬────────────┘
         │                            ▼
         │                 Direct PNG Image Export
         ▼
 ┌───────────────────────────────────────────────┐
 │        In-Memory Video Encoding Pipeline      │
 │                                               │
 │  Skia RGBA Surface ──> sws_scale (RGBA->YUV)  │
 │                             │                 │
 │                             ▼                 │
 │                      libavcodec (H.264)       │
 │                             │                 │
 │                             ▼                 │
 │                      libavformat (MP4)        │
 │                             │                 │
 │                             ▼                 │
 │                        output.mp4             │
 └───────────────────────────────────────────────┘
```

---

## 2. In-Memory FFmpeg Video Encoding Pipeline

Instead of shelling out to the `ffmpeg` command-line utility or piping bytes across stdout, `j2v-rs` links directly to FFmpeg C libraries via `ffmpeg-next`:

> **Implementation Note (Current Pipeline):** The shipped renderer pipes raw `yuv420p` / `yuva420p` frames from parallel render workers over an enlarged `1 MB` OS pipe into `ffmpeg`, planned by the shared encoder planner in [`crates/j2v-encoder/src/video.rs`](../crates/j2v-encoder/src/video.rs). It supports software `libx264` (default), hardware H.264 encoders (`h264_qsv`, `h264_nvenc`, `h264_amf`, `h264_videotoolbox`, `h264_vaapi`) with runtime capability probing (`--encoder`), alpha WebM (`libvpx-vp9`), and optional hardware `<video>` decoding (`--hwaccel`). See [`.j2v/gpu-pipline-optimization-plan.md`](../.j2v/gpu-pipline-optimization-plan.md) for benchmark results.

```rust
// crates/j2v-encoder/src/video.rs

use ffmpeg_next as ffmpeg;
use ffmpeg::codec::{self, Id};
use ffmpeg::format::{self, Pixel};
use ffmpeg::software::scaling::{context::Context as SwsContext, flag::Flags};
use ffmpeg::util::frame::Video as VideoFrame;
use std::path::Path;

pub struct VideoEncoder {
    format_context: format::context::Output,
    encoder_context: codec::encoder::video::Encoder,
    stream_index: usize,
    sws_context: SwsContext,
    frame_index: i64,
    yuv_frame: VideoFrame,
}

impl VideoEncoder {
    pub fn new(
        output_path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: usize,
    ) -> Result<Self, ffmpeg::Error> {
        ffmpeg::init()?;

        let mut format_context = format::output(&output_path)?;
        let codec = codec::encoder::find(Id::H264)
            .ok_or(ffmpeg::Error::EncoderNotFound)?;

        let mut stream = format_context.add_stream(codec)?;
        let stream_index = stream.index();

        let mut encoder_context = codec::context::Context::new_with_codec(codec)
            .encoder()
            .video()?;

        encoder_context.set_width(width);
        encoder_context.set_height(height);
        encoder_context.set_format(Pixel::YUV420P);
        encoder_context.set_frame_rate(Some((fps as i32, 1)));
        encoder_context.set_time_base((1, fps as i32));
        encoder_context.set_bit_rate(bitrate);

        // Hardware-accelerated preset & low-latency flags
        let mut opts = ffmpeg::Dictionary::new();
        opts.set("preset", "fast");
        opts.set("crf", "18");
        opts.set("tune", "film");

        let encoder_context = encoder_context.open_as_with(codec, opts)?;
        stream.set_parameters(&encoder_context);

        format_context.write_header()?;

        // Color converter: RGBA8888 -> YUV420P
        let sws_context = SwsContext::get(
            Pixel::RGBA,
            width,
            height,
            Pixel::YUV420P,
            width,
            height,
            Flags::BILINEAR,
        )?;

        let yuv_frame = VideoFrame::new(Pixel::YUV420P, width, height);

        Ok(Self {
            format_context,
            encoder_context,
            stream_index,
            sws_context,
            frame_index: 0,
            yuv_frame,
        })
    }

    pub fn encode_rgba_frame(&mut self, rgba_data: &[u8]) -> Result<(), ffmpeg::Error> {
        let width = self.encoder_context.width();
        let height = self.encoder_context.height();

        // 1. Wrap raw RGBA pixel slice into an FFmpeg frame
        let mut rgba_frame = VideoFrame::new(Pixel::RGBA, width, height);
        rgba_frame.data_mut(0).copy_from_slice(rgba_data);

        // 2. Convert color space into YUV420P
        self.sws_context.run(&rgba_frame, &mut self.yuv_frame)?;
        self.yuv_frame.set_pts(Some(self.frame_index));
        self.frame_index += 1;

        // 3. Send frame to H.264 encoder
        self.encoder_context.send_frame(&self.yuv_frame)?;

        // 4. Receive encoded packets and write to MP4 container
        let mut packet = ffmpeg::Packet::empty();
        while self.encoder_context.receive_packet(&mut packet).is_ok() {
            packet.set_stream(self.stream_index);
            packet.rescale_ts(
                self.encoder_context.time_base(),
                self.format_context.stream(self.stream_index).unwrap().time_base(),
            );
            packet.write_interleaved(&mut self.format_context)?;
        }

        Ok(())
    }

    pub fn finish(mut self) -> Result<(), ffmpeg::Error> {
        self.encoder_context.send_eof()?;
        let mut packet = ffmpeg::Packet::empty();
        while self.encoder_context.receive_packet(&mut packet).is_ok() {
            packet.set_stream(self.stream_index);
            packet.rescale_ts(
                self.encoder_context.time_base(),
                self.format_context.stream(self.stream_index).unwrap().time_base(),
            );
            packet.write_interleaved(&mut self.format_context)?;
        }
        self.format_context.write_trailer()?;
        Ok(())
    }
}
```

---

## 3. CLI Command Suite (`j2v-cli`)

Built with `clap` (derive API):

```rust
// crates/j2v-cli/src/main.rs

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "j2v")]
#[command(about = "High-performance native JSON-to-Video engine in Rust")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Render full project JSON into MP4 video
    Render {
        /// Path to project.json
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Output MP4 path
        #[arg(short, long, default_value = "output.mp4")]
        output: PathBuf,

        /// Quality preset: very_low, low, medium, high, very_high
        #[arg(short, long, default_value = "high")]
        quality: String,

        /// Force CPU rasterization (disables GPU Vulkan/Metal)
        #[arg(long)]
        cpu: bool,

        /// Machine-readable JSON output for AI agents
        #[arg(long)]
        json: bool,
    },

    /// Render a single frame to PNG at a given time selector
    Frame {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Time selector: e.g. "1.5s", "f90", "intro@start + 0.5s"
        #[arg(short, long)]
        time: String,

        /// Output PNG path
        #[arg(short, long, default_value = "frame.png")]
        output: PathBuf,

        /// Width override (maintains aspect ratio)
        #[arg(long)]
        width: Option<u32>,
    },

    /// Render a contact-sheet filmstrip grid of thumbnails
    Strip {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Number of evenly spaced thumbnails
        #[arg(short, long, default_value_t = 8)]
        count: usize,

        /// Number of grid columns
        #[arg(long, default_value_t = 4)]
        columns: usize,

        /// Output PNG path
        #[arg(short, long, default_value = "strip.png")]
        output: PathBuf,
    },

    /// Calculate total and per-scene durations without rendering pixels
    Duration {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Output results as JSON
        #[arg(long)]
        json: bool,
    },

    /// Inspect timeline DAG, active nodes, and asset diagnostics
    Inspect {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(long)]
        json: bool,
    },
}
```

---

## 4. Agent Diagnostics: Fast Visual Feedback

Coding agents cannot watch video playback. The `strip` and `frame` commands allow agents to visually inspect their motion designs in milliseconds:

### 4.1 Contact Sheet (`j2v strip`)
- Renders $N$ frames evenly distributed across the video timeline.
- Stitches thumbnails into an annotated grid with timestamps and frame numbers.
- Takes **< 200 milliseconds** total (compared to 8+ seconds in headless Chrome).
- An agent can call `j2v strip --count 6 -o strip.png` and immediately feed `strip.png` into its multimodal vision tool to check layout, typography, and motion paths.

### 4.2 Machine-Readable JSON Telemetry
When `--json` is supplied, commands output structured JSON for agent parsing:
```json
{
  "success": true,
  "output": "output.mp4",
  "resolution": "1920x1080",
  "fps": 30,
  "totalFrames": 300,
  "renderTimeMs": 1420.5,
  "avgFps": 211.2,
  "scenes": [
    { "id": "scene_intro", "start": 0.0, "duration": 5.0, "nodeCount": 6 },
    { "id": "scene_demo", "start": 5.0, "duration": 5.0, "nodeCount": 12 }
  ]
}
```

---

## 5. Standalone Binary Compilation & Distribution

To guarantee users and agents never install a Rust toolchain:

### 5.1 Pre-built Binaries via GitHub Actions CI
Automated matrix builds generate self-contained binaries linking Skia and static FFmpeg:
- `j2v-linux-x86_64` (glibc 2.31+ for Ubuntu 20.04+, Debian, Fedora, Arch)
- `j2v-linux-x86_64-musl` (statically linked for Alpine Docker containers)
- `j2v-linux-aarch64` (ARM64 servers, AWS Graviton)
- `j2v-macos-arm64` (Apple Silicon M1/M2/M3/M4)
- `j2v-macos-x86_64` (Intel Macs)
- `j2v-windows-x64.exe` (Windows 10/11)

### 5.2 Seamless NPM Distribution (`@j2v/cli`)
In Node/Bun environments, `@j2v/cli` embeds an install script that fetches the matching platform binary on install (the exact pattern used by `esbuild` and `oxc`). Users run `bunx j2v render` or `npx j2v render` instantly.
