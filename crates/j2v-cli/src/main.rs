use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use j2v_audio::{collect_audio_segments, collect_auto_sfx_events, mix_segments_with_auto_sfx, write_stereo_f32_wav, AudioCache};
use j2v_cli::{default_render_threads, spawn_with_large_stdin_pipe};
use j2v_encoder::{plan_video_encoder, VideoEncodeRequest, VideoEncoderKind};
use j2v_render::{
    render_frames_parallel, FontRegistry, FramePixelFormat, HwAccelMode, ImageCache, LottieCache,
    MathCache, ParallelRenderOptions, QrMatrixCache, RenderContext, RenderResources,
    SharedFontRegistry, SvgCache, VideoCache, VideoDecodeOptions,
};
use j2v_timeline::resolve_project;
use j2v_types::{
    load_raw_project_file, RawProject, SceneItem, SceneReference,
};

pub mod commands;
pub mod mcp;
pub mod project_load;
pub mod time_selector;

#[derive(Parser)]
#[command(name = "j2v")]
#[command(about = "High-performance native JSON-to-Video engine in Rust")]
#[command(version)]
pub struct Cli {
    /// Start Model Context Protocol (MCP) server over stdio
    #[arg(long)]
    pub mcp: bool,

    /// Enable workspace file-editing and patching MCP tools (disabled by default)
    #[arg(long, alias = "file-tools", env = "J2V_ENABLE_FILE_TOOLS")]
    pub enable_file_tools: bool,

    /// Workspace root directory jailing `run_rhai` scripts in MCP mode (defaults to current directory)
    #[arg(long, alias = "workspace-root", env = "J2V_WORKSPACE")]
    pub workspace: Option<PathBuf>,

    /// Explicit path to a J2V configuration JSON file
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Validate project JSON file and check for structural, semantic, and timeline errors
    Validate {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,

        /// Word-level alignment mode override (auto/off/required/estimate).
        /// Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,

        /// Filter validation to specific scene IDs, 0-based indices, or ranges (e.g. "0..4", "intro,outro").
        #[arg(long = "scenes", value_delimiter = ',')]
        scenes: Option<Vec<String>>,

        /// Filter image projects to specific image IDs, 0-based indices, or ranges (e.g. "0..2", "hero,og").
        #[arg(long, value_delimiter = ',')]
        only: Option<Vec<String>>,
    },

    /// Apply RFC 6902 JSON patch operations to project.json
    Patch {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Path to RFC 6902 JSON patch file
        patch_file: Option<PathBuf>,

        /// Inline RFC 6902 JSON patch array string
        #[arg(short, long)]
        patch: Option<String>,

        /// Output path (defaults to updating project file in-place)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Validate and test patch application without modifying file
        #[arg(long)]
        dry_run: bool,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Render a single frame to image (PNG/JPEG/WebP) at a given time selector
    Frame {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(short, long, default_value = "0s")]
        time: String,

        /// Scope time relative to a specific scene (ID or 0-based index)
        #[arg(short, long)]
        scene: Option<String>,

        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Target width in pixels (height auto-calculated to preserve aspect ratio)
        #[arg(short, long)]
        width: Option<u32>,

        /// Image format: png, jpeg, or webp
        #[arg(long, default_value = "png")]
        format: String,

        /// Compression quality (1-100) for jpeg and webp
        #[arg(short, long)]
        quality: Option<u8>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,

        /// Word-level alignment mode override (auto/off/required/estimate).
        /// Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,

        /// Render safe zones, bounding boxes, dimensions chips, and 3D gizmos over the frame
        #[arg(long)]
        inspect_overlay: bool,
    },

    /// Render a static / motion-frozen image project (PNG/JPEG/WebP, zero FFmpeg) to files
    Images {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Output file (single image + image extension) or directory (default: .j2v/images)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Select images by ID, 0-based index, or range (comma-separated, e.g. "hero,1..2")
        #[arg(long)]
        only: Option<String>,

        /// Override output format: png, jpeg (jpg), or webp
        #[arg(long)]
        format: Option<String>,

        /// Compression quality (1-100) for JPEG and WebP
        #[arg(long)]
        quality: Option<u8>,

        /// HiDPI render scale (0.1-4.0)
        #[arg(long)]
        scale: Option<f32>,

        /// Target output width in pixels (preserves aspect ratio)
        #[arg(long)]
        width: Option<u32>,

        /// Draw safe zones, bounding boxes, dimension chips, and inspector HUD over each image
        #[arg(long)]
        inspect_overlay: bool,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Open native live preview window for real-time scrubbing and playback
    Preview {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Initial playhead time selector (e.g. "4.2s", "intro@50%")
        #[arg(short, long)]
        time: Option<String>,

        /// Initial preview quality: auto, 25, 50, 75, or 100
        #[arg(short, long)]
        quality: Option<String>,

        /// Start with audio muted
        #[arg(long, default_value_t = false)]
        muted: bool,
    },

    /// Convert a static or SMIL-animated SVG file (or stdin) directly to PNG without a project
    SvgToPng {
        /// SVG file path, or '-' to read SVG markup from stdin
        input: PathBuf,

        /// Destination PNG file (default: .j2v/<input-stem>.png)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Output width in pixels (height preserves the SVG aspect ratio)
        #[arg(short, long)]
        width: Option<u32>,

        /// Output height in pixels (width preserves the SVG aspect ratio)
        #[arg(long)]
        height: Option<u32>,

        /// Canvas background color (default: transparent)
        #[arg(long, default_value = "transparent")]
        background: String,

        /// Sample timestamp in seconds for SMIL-animated SVGs (default: 0.0)
        #[arg(short = 't', long)]
        time: Option<f64>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Render an evenly sampled filmstrip / contact sheet of multiple frames
    Strip {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Number of frames to sample across the range
        #[arg(short = 'n', long)]
        count: Option<usize>,

        /// Sample every interval (e.g. 1.5s, 500ms, 30f)
        #[arg(long)]
        every: Option<String>,

        /// Explicit comma-separated list of time selectors
        #[arg(long)]
        times: Option<String>,

        /// Scope contact sheet sampling strictly to a specific scene
        #[arg(short, long)]
        scene: Option<String>,

        /// Batched multi-scene QA mode: scene IDs, 0-based indices, ranges (e.g. "0..4"), or "all"
        #[arg(long = "scenes", value_delimiter = ',')]
        scenes: Option<Vec<String>>,

        /// Frames sampled per scene in batched `--scenes` mode (default: 3)
        #[arg(long)]
        frames_per_scene: Option<usize>,

        /// Maximum scenes stacked per paginated QA sheet in batched `--scenes` mode
        #[arg(long)]
        scenes_per_sheet: Option<usize>,

        /// Range start time selector
        #[arg(long)]
        from: Option<String>,

        /// Range end time selector
        #[arg(long)]
        to: Option<String>,

        /// Grid column count
        #[arg(short = 'c', long)]
        columns: Option<usize>,

        /// Thumbnail card width in pixels (default: 720 for landscape, 420 for portrait)
        #[arg(long)]
        thumb_width: Option<u32>,

        /// Gap between frame cards in pixels
        #[arg(long)]
        gap: Option<u32>,

        /// Outer canvas padding in pixels
        #[arg(long)]
        pad: Option<u32>,

        /// Label style: bar, badge, or none
        #[arg(long, default_value = "bar")]
        label_style: String,

        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,

        /// Word-level alignment mode override (auto/off/required/estimate).
        /// Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,
    },

    /// Render full project JSON to MP4 video via fast streaming FFmpeg pipeline
    Render {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(short, long, default_value = "output.mp4")]
        output: PathBuf,

        #[arg(long)]
        fps: Option<u32>,

        #[arg(long)]
        json: bool,

        /// Disable audio muxing (video-only output, previous behavior)
        #[arg(long, default_value_t = false)]
        no_audio: bool,

        /// Audio codec for the muxed track (aac is the MP4 default)
        #[arg(long, default_value = "aac")]
        audio_codec: String,

        /// Audio bitrate, e.g. 320k. Higher preserves more of the mixed master.
        #[arg(long, default_value = "320k")]
        audio_bitrate: String,

        /// Master mix sample rate in Hz. 48000 is the MP4 standard; sources
        /// are resampled once to this rate with a high-quality FFT resampler.
        #[arg(long, default_value_t = 48000)]
        audio_rate: u32,

        /// Number of render worker threads (default: half of the available
        /// CPUs, leaving room for the encoder). Set to 1 to render
        /// single-threaded.
        #[arg(long)]
        threads: Option<usize>,

        /// x264 speed preset: ultrafast, superfast, veryfast, faster, fast,
        /// medium, slow, slower, or veryslow. Faster presets encode quicker
        /// at the cost of a larger file.
        #[arg(long, default_value = "fast")]
        preset: String,

        /// x264 constant-quality factor (0-51, lower is better quality).
        #[arg(long, default_value_t = 18)]
        crf: u8,

        /// Target bitrate (e.g. 4M). Overrides --crf when set.
        #[arg(long)]
        bitrate: Option<String>,

        /// Video encoder: software (default), auto, qsv, nvenc, amf, videotoolbox, or vaapi.
        /// `auto` probes hardware encoders and falls back to software libx264.
        /// Overrides J2V_ENCODER when explicitly provided.
        #[arg(long)]
        encoder: Option<String>,

        /// Vendor-specific encoder preset override (e.g. NVENC p1..p7, QSV veryfast..slow,
        /// AMF speed/balanced/quality). When omitted, `--preset` is mapped automatically.
        #[arg(long)]
        encoder_preset: Option<String>,

        /// Hardware decoding for video sources: none (default), auto, d3d11va,
        /// vaapi, videotoolbox, or cuda. Falls back to software on failure.
        /// Overrides J2V_HWACCEL when explicitly provided.
        #[arg(long)]
        hwaccel: Option<String>,

        /// Render a transparent WebM (VP9 with an alpha channel) instead of
        /// an opaque MP4. The output must end in `.webm`, and the project
        /// background must be transparent for the alpha channel to carry
        /// any transparency. `--preset` is x264-only and is ignored here.
        #[arg(long, default_value_t = false)]
        alpha: bool,

        /// Word-level alignment mode: auto (default; align only when `@word:`
        /// refs exist), off, required, or estimate. Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,

        /// Forced-alignment HTTP endpoint (POST align contract).
        /// Also J2V_ALIGN_ENDPOINT.
        #[arg(long)]
        align_endpoint: Option<String>,

        /// HTTP aligner timeout in seconds. Also J2V_ALIGN_TIMEOUT.
        #[arg(long)]
        align_timeout: Option<u64>,

        /// Disable automatic J2V container metadata injection ("Created using J2V by ThinTake.in", etc.).
        /// Also respected via J2V_NO_METADATA=1.
        #[arg(long, default_value_t = false)]
        no_metadata: bool,

        /// Opt-in Skia Vulkan GPU 2D rasterization on a dedicated GPU worker thread.
        /// Requires building with `--features j2v-render/gpu-vulkan`.
        #[arg(long, env = "J2V_GPU", default_value_t = false)]
        gpu: bool,
    },

    /// Calculate total and per-scene durations without rendering pixels
    Duration {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(long)]
        json: bool,

        /// Word-level alignment mode override (auto/off/required/estimate).
        /// Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,
    },

    /// Inspect timeline DAG, active nodes, and scenes
    Inspect {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(long)]
        json: bool,

        /// Word-level alignment mode override (auto/off/required/estimate).
        /// Also J2V_ALIGN_MODE.
        #[arg(long)]
        align_mode: Option<String>,

        /// Dump narrator word-timing tables (`_words`) as JSON instead of
        /// the full resolved timeline.
        #[arg(long, default_value_t = false)]
        timings: bool,

        /// Run deterministic layout audit (overlaps, contrast, pills, occupancy)
        /// instead of dumping the resolved timeline.
        #[arg(long, default_value_t = false)]
        layout: bool,

        /// Time selector for `--layout` (e.g. "scene_id@75%", "1.5s", "0@50%").
        /// Defaults to "0@75%" when omitted.
        #[arg(long)]
        time: Option<String>,

        /// Scope `--layout` time relative to a specific scene (ID or 0-based index).
        #[arg(short, long)]
        scene: Option<String>,
    },

    /// Bundle a modular project with external scene files into a single standalone project.json
    Bundle {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(short, long, default_value = "bundled.json")]
        output: PathBuf,
    },

    /// Split a monolithic project.json into modular scene files (or images/<id>.json) referenced via $ref
    Split {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        /// Directory to write split items into (default: "scenes" for video, "images" for image projects)
        #[arg(short, long)]
        dir: Option<PathBuf>,

        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Start Model Context Protocol (MCP) server over stdio for AI agent pair programming
    Mcp {
        /// Enable workspace file-editing and patching MCP tools (disabled by default)
        #[arg(long, alias = "file-tools", env = "J2V_ENABLE_FILE_TOOLS")]
        enable_file_tools: bool,

        /// Workspace root directory jailing `run_rhai` scripts (defaults to current directory)
        #[arg(long, alias = "workspace-root", env = "J2V_WORKSPACE")]
        workspace: Option<PathBuf>,
    },

    /// List available TTS voices from the configured service catalog
    Voices {
        /// Filter voices by language code or locale (e.g., "en", "hi-IN", "ko", "ja")
        #[arg(short, long)]
        language: Option<String>,

        /// Optional path to project JSON to resolve project-specific TTS config
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Filter by gender (male, female)
        #[arg(short, long)]
        gender: Option<String>,

        /// Filter by model name (e.g. supertonic-3, bulbul:v4-flash)
        #[arg(short, long)]
        model: Option<String>,

        /// Filter by service id (e.g. supertonic-local, sarvam)
        #[arg(short, long)]
        service: Option<String>,

        /// Search query matching ID, name, description, or use cases
        #[arg(short, long)]
        query: Option<String>,

        /// List all supported languages across enabled services
        #[arg(long)]
        list_languages: bool,

        /// List configured models and their supported [tag] speech audio tags
        #[arg(long, alias = "tags")]
        audio_tags: bool,

        /// Filter audio tags by category (e.g. sound, delivery, emotion, pacing). Only applies with --audio-tags.
        #[arg(long)]
        category: Option<String>,

        /// Include disabled services (enabled=false) in listings
        #[arg(long)]
        include_disabled: bool,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },

    /// Fetch licensed photos, preview TTS voices, and vend music beds
    Assets {
        #[command(subcommand)]
        action: commands::assets::AssetsAction,
    },

    /// Search, fetch, and preview vendored icons (lucide, tabler, simple, material)
    Icons {
        #[command(subcommand)]
        action: commands::icons::IconsAction,
    },

    /// Query the embedded single-source docs (same knowledge as the MCP docs tools)
    Docs {
        #[command(subcommand)]
        action: DocsAction,
    },

    /// Node-group docs (media, tables, typography, code-and-terminal, …)
    Nodes {
        #[command(subcommand)]
        action: NodesAction,
    },

    /// CSS property help without reading the 34KB reference
    Styles {
        #[command(subcommand)]
        action: StylesAction,
    },

    /// Discover, list, search, and inspect reusable node templates across all search paths
    Templates {
        #[command(subcommand)]
        action: TemplatesAction,
    },

    /// List and audition procedural UI sound effects (click, whoosh, typing, …)
    Sfx {
        #[command(subcommand)]
        action: SfxAction,
    },

    /// Manage J2V configuration (endpoints, API keys, default services)
    Config {
        #[command(subcommand)]
        action: commands::config::ConfigAction,
    },

    /// Install / inspect the J2V agent skill stubs (j2v-video, j2v-image, j2v-server-video-author, j2v-rhai-templates)
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },

    /// Print complete project specification, node types, animations, easings, and syntax
    Schema {
        /// Optional section filter: all (default), project, image, nodes, animations, timeline, or styles
        #[arg(short, long)]
        section: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum DocsAction {
    /// List the embedded docs catalog with token estimates
    List {
        /// Filter by audience: agent, human, or all (default)
        #[arg(long)]
        audience: Option<String>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Print one docs page by id (e.g. agent/spec, reference/nodes/media)
    Show {
        /// Page id or path from `j2v docs list`
        id: String,

        /// Return only the `## ` section whose heading contains this text
        #[arg(long)]
        section: Option<String>,

        /// Cap body characters (reports truncation)
        #[arg(long)]
        max_chars: Option<usize>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Ranked keyword search over all embedded docs
    Search {
        /// Keyword query — multiple words are joined with spaces
        /// (quoting also works: "word anchor")
        #[arg(num_args = 1..)]
        query: Vec<String>,

        /// Maximum hits (default 5, max 20)
        #[arg(long, default_value_t = 5)]
        top_k: usize,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum NodesAction {
    /// List node-group docs, optionally filtered by substring
    List {
        #[arg(long)]
        query: Option<String>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Print one node-group doc (cheatsheet + link to full reference)
    Show {
        /// Group name, e.g. media, tables, typography
        name: String,

        /// Cap body characters (reports truncation)
        #[arg(long)]
        max_chars: Option<usize>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum StylesAction {
    /// List CSS doc sections with previews
    List {
        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Section-scoped CSS search, e.g. "border radius", "flexbox gap"
    Search {
        /// CSS property or concept query — multiple words are joined with spaces
        #[arg(num_args = 1..)]
        query: Vec<String>,

        /// Maximum hits (default 5, max 20)
        #[arg(long, default_value_t = 5)]
        top_k: usize,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum SkillAction {
    /// Install skill stubs into a skills directory (default: all skills)
    Install {
        /// Skills root (default: .agents/skills — writes <skill>/SKILL.md inside)
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Which skill to install: j2v-video, j2v-image, j2v-server-video-author, j2v-rhai-templates, or all (default)
        #[arg(long)]
        skill: Option<String>,

        /// Overwrite an existing SKILL.md
        #[arg(long, default_value_t = false)]
        force: bool,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Print the embedded skill stub to stdout
    Show {
        /// Which skill stub to print (default: j2v-video)
        #[arg(long)]
        skill: Option<String>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum TemplatesAction {
    /// List all available templates across all supported paths and built-ins
    List {
        /// Optional project directory to include local project templates
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Filter by template category (e.g. devices, layout, general)
        #[arg(long)]
        category: Option<String>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Search templates by keyword matching tag, name, description, props, and slots
    Search {
        /// Search query keywords
        #[arg(num_args = 1..)]
        query: Vec<String>,

        /// Optional project directory to include local project templates
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Maximum results to return
        #[arg(long, default_value_t = 20)]
        top_k: usize,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Show full definition, props, slots, and usage details of a template
    Show {
        /// Template tag name (e.g. iphone, android, desktop, computer, laptop, tablet, browser)
        tag: String,

        /// Optional project directory to search in
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Show all supported search directories for templates on this machine
    Paths {
        /// Optional project directory
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum SfxAction {
    /// List all procedural sound effects with descriptions and defaults
    List {
        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
    /// Synthesize one effect and write a WAV file for auditioning
    Preview {
        /// Effect name (e.g. click, whoosh, typing, chime)
        name: String,

        /// Frequency multiplier 0.25..4 (default 1.0)
        #[arg(long)]
        pitch: Option<f32>,

        /// Clip length in seconds 0.01..5 (default: catalog default)
        #[arg(long)]
        duration: Option<f32>,

        /// Output WAV path (default: .j2v/sfx/<name>.wav)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

fn collect_word_tables(
    nodes: &[j2v_timeline::ResolvedNode],
    scope: &str,
    out: &mut Vec<serde_json::Value>,
) {
    for n in nodes {
        if !n.node.words.is_empty() {
            out.push(serde_json::json!({
                "scope": scope,
                "id": n.id,
                "tag": n.node.tag,
                "resolvedStart": n.resolved_start,
                "resolvedEnd": n.resolved_end,
                "words": n.node.words,
            }));
        }
        if !n.children.is_empty() {
            collect_word_tables(&n.children, scope, out);
        }
    }
}

/// Emit a throttled, machine-readable progress line for `--json` renders.
///
/// Format (stderr, one line):
/// `[j2v-progress] {"frame":120,"total":900,"percent":13.33,"fps":42.1}`
///
/// Throttled to ~5 lines/second so log capture stays cheap; the final frame
/// is always emitted.
fn emit_render_progress(
    last_emit: &mut Option<std::time::Instant>,
    done: u64,
    total: u64,
    started: std::time::Instant,
) {
    const MIN_INTERVAL: Duration = Duration::from_millis(200);
    let now = std::time::Instant::now();
    let is_final = done == total;
    if let Some(prev) = *last_emit {
        if !is_final && now.duration_since(prev) < MIN_INTERVAL {
            return;
        }
    }
    *last_emit = Some(now);

    let percent = if total == 0 {
        0.0
    } else {
        (done as f64 / total as f64) * 100.0
    };
    let elapsed = started.elapsed().as_secs_f64();
    let fps = if elapsed > 0.0 { done as f64 / elapsed } else { 0.0 };
    eprintln!(
        "[j2v-progress] {{\"frame\":{},\"total\":{},\"percent\":{:.2},\"fps\":{:.1}}}",
        done,
        total,
        percent.min(100.0),
        fps
    );
}

fn main() {
    let cli = Cli::parse();

    let mcp_requested = cli.mcp || matches!(cli.command, Some(Commands::Mcp { .. }));
    if mcp_requested {
        let enable_file_tools = cli.enable_file_tools
            || matches!(
                cli.command,
                Some(Commands::Mcp {
                    enable_file_tools: true,
                    ..
                })
            )
            || std::env::var("J2V_ENABLE_FILE_TOOLS")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes"))
                .unwrap_or(false);
        let cmd_workspace = match &cli.command {
            Some(Commands::Mcp { workspace, .. }) => workspace.clone(),
            _ => None,
        };
        let workspace_root = cli
            .workspace
            .clone()
            .or(cmd_workspace)
            .or_else(|| {
                std::env::var("J2V_WORKSPACE")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime for MCP server");
        if let Err(e) = rt.block_on(mcp::run_mcp_stdio_with_workspace(
            enable_file_tools,
            workspace_root,
        )) {
            eprintln!("[j2v-mcp] Server error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    let command = match cli.command {
        Some(cmd) => cmd,
        None => {
            use clap::CommandFactory;
            let _ = Cli::command().print_help();
            println!();
            return;
        }
    };

    match command {
        Commands::Mcp { .. } => unreachable!(),
        Commands::Duration { project, json, align_mode } => {
            let start = Instant::now();
            let mut align = j2v_audio::AlignOverrides::from_env();
            if align_mode.is_some() {
                // Explicit flag wins; otherwise honor the environment.
                align.mode = align_mode;
            }
            if let Some(ref cfg_path) = cli.config {
                align.config_path = Some(cfg_path.clone());
            }
            let loaded = match j2v_cli::project_load::load_and_resolve_with_align(&project, None, json, &align) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Failed to read/resolve project file '{:?}': {}", project, e);
                    std::process::exit(1);
                }
            };
            let resolved = loaded.resolved;

            let elapsed = start.elapsed().as_secs_f64() * 1000.0;

            if json {
                let out = serde_json::json!({
                    "success": true,
                    "totalDuration": resolved.total_duration,
                    "fps": resolved.fps,
                    "totalFrames": (resolved.total_duration * resolved.fps as f64).round() as u64,
                    "scenes": resolved.scenes.iter().map(|s| {
                        serde_json::json!({
                            "id": s.id,
                            "start": s.start_time,
                            "duration": s.duration,
                            "nodesCount": s.nodes.len(),
                            "transition": s.transition.as_ref().map(|t| serde_json::json!({
                                "preset": serde_json::to_value(&t.preset).unwrap(),
                                "duration": t.duration,
                                "overlapStart": s.start_time,
                            })),
                        })
                    }).collect::<Vec<_>>(),
                    "outro": resolved.outro.as_ref().map(|t| serde_json::json!({
                        "preset": serde_json::to_value(&t.preset).unwrap(),
                        "duration": t.duration,
                    })),
                    "resolveTimeMs": elapsed,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                println!("\nJ2V Timeline Inspection:");
                println!("  Project:        {:?}", project);
                println!(
                    "  Total Duration: {:.2}s ({} frames @ {} fps)",
                    resolved.total_duration,
                    (resolved.total_duration * resolved.fps as f64).round() as u64,
                    resolved.fps
                );
                println!("  Resolution:     {}x{}", resolved.width, resolved.height);
                println!("  Scenes ({}):", resolved.scenes.len());
                for s in &resolved.scenes {
                    println!(
                        "    • [{}] start: {:.2}s, duration: {:.2}s ({} nodes)",
                        s.id,
                        s.start_time,
                        s.duration,
                        s.nodes.len()
                    );
                }
                if !resolved.overlays.is_empty() {
                    println!("  Overlays ({}):", resolved.overlays.len());
                    for o in &resolved.overlays {
                        let id = o.id.as_deref().unwrap_or("<unnamed>");
                        println!(
                            "    • [{}] tag: '{}', start: {:.2}s, end: {:.2}s",
                            id, o.tag, o.resolved_start, o.resolved_end
                        );
                    }
                }
                println!("  Resolved in:    {:.2}ms\n", elapsed);
            }
        }
        Commands::Inspect { project, json, align_mode, timings, layout, time, scene } => {
            let mut align = j2v_audio::AlignOverrides::from_env();
            if align_mode.is_some() {
                align.mode = align_mode;
            }
            if let Some(ref cfg_path) = cli.config {
                align.config_path = Some(cfg_path.clone());
            }
            let loaded = match j2v_cli::project_load::load_and_resolve_with_align(&project, None, json, &align) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to load project: {}\x1b[0m", e);
                    std::process::exit(1);
                }
            };
            let resolved = loaded.resolved;

            if layout {
                let time_str = time.as_deref().unwrap_or("0@75%");
                let resolved_time = match j2v_cli::time_selector::parse_time_selector(
                    time_str,
                    &resolved,
                    scene.as_deref(),
                ) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("\x1b[1;31m✕ Invalid time selector: {}\x1b[0m", e);
                        std::process::exit(1);
                    }
                };
                let scene_idx = resolved_time.scene_index.unwrap_or(0);
                if scene_idx >= resolved.scenes.len() {
                    eprintln!(
                        "\x1b[1;31m✕ Scene index {} out of range ({} scenes)\x1b[0m",
                        scene_idx,
                        resolved.scenes.len()
                    );
                    std::process::exit(1);
                }
                let base_dir = j2v_types::project_base_dir(&project);
                let mut font_reg = FontRegistry::new();
                font_reg.load_project_fonts(&loaded.project, base_dir);
                let layout_cache = j2v_render::SceneLayoutCache::new();
                let report = j2v_render::layout_audit::audit_scene_layout(
                    &resolved,
                    scene_idx,
                    resolved_time.seconds,
                    &font_reg,
                    &layout_cache,
                );
                if json {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap());
                } else {
                    println!(
                        "Layout audit: scene '{}' @ {:.2}s ({}x{})",
                        report.scene_id,
                        report.timestamp,
                        report.canvas[0] as u32,
                        report.canvas[1] as u32
                    );
                    println!("  occupancy: {:.1}%", report.occupancy_ratio * 100.0);
                    for z in &report.empty_zones {
                        println!("  empty zone: {}", z);
                    }
                    println!("  overlaps: {}", report.overlaps.len());
                    for o in &report.overlaps {
                        println!("    • {} ↔ {} ({:.0}px²)", o.node_a, o.node_b, o.area);
                    }
                    println!("  text nodes: {}", report.text_metrics.len());
                    println!("  contrast issues: {}", report.contrast_issues.len());
                    for c in &report.contrast_issues {
                        println!(
                            "    • {} fg {} on {} ratio {:.2} (threshold {:.1})",
                            c.node_id, c.fg, c.bg, c.ratio, c.threshold
                        );
                    }
                }
                return;
            }

            if timings {
                // Focused dump: every node carrying a word-timing table.
                let mut tables = Vec::new();
                for scene in &resolved.scenes {
                    collect_word_tables(&scene.nodes, &scene.id, &mut tables);
                }
                collect_word_tables(&resolved.overlays, "__overlays__", &mut tables);
                println!("{}", serde_json::to_string_pretty(&tables).unwrap());
                return;
            }

            if json {
                let out = serde_json::to_string_pretty(&resolved).unwrap();
                println!("{}", out);
            } else {
                println!("{:#?}", resolved);
            }
        }
        Commands::Validate {
            project,
            json,
            align_mode,
            scenes,
            only,
        } => {
            let filters: Option<Vec<String>> = match (scenes, only) {
                (Some(mut a), Some(b)) => {
                    a.extend(b);
                    Some(a)
                }
                (a, b) => a.or(b),
            };
            commands::validate::run_validate_command(
                &project,
                json,
                align_mode.as_deref(),
                filters.as_deref(),
                cli.config.as_deref(),
            );
        }
        Commands::Patch {
            project,
            patch_file,
            patch,
            output,
            dry_run,
            json,
        } => {
            commands::patch::run_patch_command(
                &project,
                patch_file.as_ref(),
                patch.as_ref(),
                output.as_ref(),
                dry_run,
                json,
            );
        }
        Commands::Frame {
            project,
            time,
            scene,
            output,
            width,
            format,
            quality,
            json,
            align_mode,
            inspect_overlay,
        } => {
            commands::frame::run_frame_command(commands::frame::FrameArgs {
                project_path: &project,
                time: &time,
                scene: scene.as_deref(),
                output_path: output.as_ref(),
                width,
                format: &format,
                quality,
                json,
                align_mode,
                config: cli.config.as_ref(),
                inspect_overlay,
            });
            j2v_render::clear_three_d_cache();
        }
        Commands::Images {
            project,
            output,
            only,
            format,
            quality,
            scale,
            width,
            inspect_overlay,
            json,
        } => {
            commands::images::run_images_command(commands::images::ImagesArgs {
                project_path: &project,
                output: output.as_deref(),
                only: only.as_deref(),
                format: format.as_deref(),
                quality,
                scale,
                width,
                inspect_overlay,
                json,
                config: cli.config.as_deref(),
            });
            j2v_render::clear_three_d_cache();
        }
        Commands::Preview {
            project,
            time,
            quality,
            muted,
        } => {
            commands::preview::run_preview_command(commands::preview::PreviewArgs {
                project: &project,
                time: time.as_deref(),
                quality: quality.as_deref(),
                muted,
            });
        }
        Commands::SvgToPng {
            input,
            output,
            width,
            height,
            background,
            time,
            json,
        } => {
            if let Err(e) = commands::svg::run_svg_to_png(commands::svg::SvgToPngArgs {
                input: &input,
                output: output.as_ref().map(|path| path.as_path()),
                width,
                height,
                background: &background,
                time,
                json,
            }) {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "success": false,
                            "error": e.to_string(),
                        })
                    );
                } else {
                    eprintln!("Error: {}", e);
                }
                std::process::exit(1);
            }
        }
        Commands::Strip {
            project,
            count,
            every,
            times,
            scene,
            scenes,
            frames_per_scene,
            scenes_per_sheet,
            from,
            to,
            columns,
            thumb_width,
            gap,
            pad,
            label_style,
            output,
            json,
            align_mode,
        } => {
            commands::strip::run_strip_command(commands::strip::StripArgs {
                project_path: &project,
                count,
                every: every.as_deref(),
                times: times.as_deref(),
                scene: scene.as_deref(),
                scenes: scenes.as_deref(),
                frames_per_scene,
                scenes_per_sheet,
                from: from.as_deref(),
                to: to.as_deref(),
                columns,
                thumb_width,
                gap,
                pad,
                label_style: &label_style,
                output_path: output.as_ref(),
                json,
                align_mode,
                config: cli.config.as_ref(),
            });
            j2v_render::clear_three_d_cache();
        }
        Commands::Render {
            project,
            output,
            fps,
            json,
            no_audio,
            audio_codec,
            audio_bitrate,
            audio_rate,
            threads,
            preset,
            crf,
            bitrate,
            encoder,
            encoder_preset,
            hwaccel,
            alpha,
            align_mode,
            align_endpoint,
            align_timeout,
            no_metadata,
            gpu,
        } => {
            // Image projects auto-dispatch to the zero-FFmpeg static image renderer.
            if let Ok(probe_raw) = fs::read_to_string(&project) {
                if let Ok(probe_val) = serde_json::from_str::<serde_json::Value>(&probe_raw) {
                    if j2v_types::is_image_project_value(&probe_val) {
                        commands::images::run_images_command(commands::images::ImagesArgs {
                            project_path: &project,
                            output: Some(output.as_path()),
                            only: None,
                            format: None,
                            quality: None,
                            scale: None,
                            width: None,
                            inspect_overlay: false,
                            json,
                            config: cli.config.as_deref(),
                        });
                        j2v_render::clear_three_d_cache();
                        return;
                    }
                }
            }

            let start = Instant::now();
            if alpha {
                let is_webm = output
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("webm"));
                if !is_webm {
                    eprintln!(
                        "\x1b[1;31m✕ Alpha output requires a WebM container.\x1b[0m\n  \
                         H.264/MP4 cannot carry an alpha channel.\n  \
                         Use: j2v render {} -o out.webm --alpha",
                        project.display()
                    );
                    std::process::exit(1);
                }
            }

            let (mut proj, template_stats) =
                j2v_template::load_project_with_templates(&project).unwrap_or_else(|e| {
                    eprintln!(
                        "\x1b[1;31m✕ Project template error: {}\x1b[0m\n",
                        j2v_cli::project_load::format_template_error(&e)
                    );
                    std::process::exit(1);
                });
            let _ = j2v_css::apply_project_stylesheets(&mut proj);
            if !json {
                for w in &template_stats.warnings {
                    eprintln!("\x1b[1;33m⚠ template: {}\x1b[0m", w);
                }
                if template_stats.templates_expanded > 0 {
                    eprintln!(
                        "\x1b[90m[templates] {} loaded, {} expanded, {} nodes generated\x1b[0m",
                        template_stats.templates_loaded,
                        template_stats.templates_expanded,
                        template_stats.nodes_generated
                    );
                }
            }

            let base_dir = j2v_types::project_base_dir(&project);
            let shader_diags = j2v_render::validate_project_shaders(&proj, base_dir);
            if !shader_diags.is_empty() {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "success": false,
                            "error": shader_diags[0].message,
                            "shaderErrors": shader_diags.iter().map(|d| serde_json::json!({
                                "path": d.path,
                                "message": d.message,
                                "scene": d.scene_id,
                                "nodeId": d.node_id,
                            })).collect::<Vec<_>>()
                        })
                    );
                } else {
                    for d in &shader_diags {
                        eprintln!("\x1b[1;31m✕ [{}] {}\x1b[0m", d.path, d.message);
                    }
                }
                std::process::exit(1);
            }
            j2v_render::clear_runtime_shader_errors();

            let tts_manager = j2v_audio::TtsManager::with_config(&proj, base_dir, cli.config.as_deref());
            if let Err(e) = tts_manager.synthesize_project(&mut proj) {
                eprintln!("Warning: TTS synthesis encountered an issue: {}; proceeding with estimated narrator durations.", e);
            }

            // Word-level alignment (no-op scan when no `@word:` refs exist):
            // sidecar cache → HTTP aligner → estimator, before the DAG
            // resolves so word anchors have timings to bind to.
            let align_report = {
                let overrides = j2v_audio::AlignOverrides {
                    mode: align_mode,
                    endpoint: align_endpoint,
                    timeout_secs: align_timeout,
                    config_path: cli.config.clone(),
                };
                match j2v_audio::ensure_word_timings(&mut proj, base_dir, &overrides) {
                    Ok(report) => {
                        if !json {
                            if report.used_word_refs {
                                eprintln!(
                                    "\x1b[90m[align] {} narrator(s) aligned, {} cache hit(s)\x1b[0m",
                                    report.narrators_aligned,
                                    report.cache_hits
                                );
                            }
                            for w in &report.warnings {
                                eprintln!("\x1b[1;33m⚠ align: {}\x1b[0m", w);
                            }
                        }
                        report
                    }
                    Err(e) => {
                        eprintln!("\x1b[1;31m✕ Word-timing alignment error: {}\x1b[0m", e);
                        std::process::exit(1);
                    }
                }
            };

            let mut resolved = match resolve_project(&proj) {
                Ok(res) => res,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Timeline resolution error: {}\x1b[0m", e);
                    std::process::exit(1);
                }
            };

            if let Some(custom_fps) = fps {
                resolved.fps = custom_fps;
            }

            // Pre-bake node-scoped frame dynamics (`={{ ... }}` / `onFrame`)
            // for exactly the frames each dynamic node is active in — after
            // the `--fps` override, before any Skia rendering.
            {
                let audio_cache = j2v_audio::AudioCache::with_base_dir(base_dir);
                match j2v_template::bake_resolved_project(&mut resolved, &audio_cache) {
                    Ok(bake_stats) => {
                        if !json && bake_stats.nodes_baked > 0 {
                            eprintln!(
                                "\x1b[90m[templates] pre-baked {} dynamic node(s) across {} frame(s)\x1b[0m",
                                bake_stats.nodes_baked, bake_stats.frames_baked
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "\x1b[1;31m✕ Template frame pre-bake error: {}\x1b[0m\n",
                            j2v_cli::project_load::format_template_error(&e)
                        );
                        std::process::exit(1);
                    }
                }
            }

            // WebM carries Opus/Vorbis, not AAC: switch the default codec
            // so an alpha render does not fail at the mux step. An explicit
            // `--audio-codec` is respected.
            let audio_codec = if alpha && audio_codec.eq_ignore_ascii_case("aac") {
                "libopus".to_string()
            } else {
                audio_codec
            };

            if alpha && j2v_render::background::background_is_opaque(&resolved.background) {
                eprintln!(
                    "Warning: project background '{}' is opaque; the alpha channel will be \
                     fully opaque. Set meta.background to \"transparent\" for transparent output.",
                    resolved.background
                );
            }

            let total_frames = ((resolved.total_duration * resolved.fps as f64).round() as u64).max(1);
            let width = resolved.width;
            let height = resolved.height;
            if alpha && (!width.is_multiple_of(2) || !height.is_multiple_of(2)) {
                eprintln!(
                    "Alpha output requires even frame dimensions; the project is {}x{}.",
                    width, height
                );
                std::process::exit(1);
            }

            let requested_encoder_kind = match VideoEncoderKind::resolve(encoder.as_deref()) {
                Ok(k) => k,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            };
            let requested_hwaccel = match HwAccelMode::resolve(hwaccel.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            };

            let encoder_plan = match plan_video_encoder(&VideoEncodeRequest {
                kind: requested_encoder_kind,
                preset: preset.clone(),
                encoder_preset: encoder_preset.clone(),
                crf,
                bitrate: bitrate.clone(),
                alpha,
                width,
                height,
            }) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(1);
                }
            };
            if let Some(ref reason) = encoder_plan.fallback_reason {
                eprintln!(
                    "Warning: encoder '{}' fell back to '{}' ({}).",
                    encoder_plan.requested.as_str(),
                    encoder_plan.ffmpeg_name,
                    reason
                );
            }

            if !json {
                println!(
                    "Rendering {:?} ({}x{} @ {} fps, {} frames, {:.2}s)...",
                    project, width, height, resolved.fps, total_frames, resolved.total_duration
                );
            }

            // Spawn FFmpeg streaming rawvideo via stdin
            let mut ffmpeg_cmd = Command::new("ffmpeg");
            // Planar YUV 4:2:0 is the encoder's native format: converting
            // in the render workers keeps the colour conversion off
            // FFmpeg's single input thread and cuts the pipe payload to
            // 1.5 bytes per pixel. Odd frame sizes cannot be expressed
            // in 4:2:0, so those fall back to RGBA.
            // Alpha output needs a format that carries the alpha channel
            // (VP9/WebM), so it uses YUVA 4:2:0 instead of YUV 4:2:0.
            let use_yuv420p = !alpha
                && width.is_multiple_of(2)
                && height.is_multiple_of(2)
                && std::env::var("J2V_PIXEL_FORMAT").as_deref() != Ok("rgba");
            let use_nv12 = use_yuv420p && encoder_plan.prefers_nv12_input();
            let input_pix_fmt = if alpha {
                "yuva420p"
            } else if use_nv12 {
                "nv12"
            } else if use_yuv420p {
                "yuv420p"
            } else {
                "rgba"
            };
            ffmpeg_cmd.arg("-y");
            encoder_plan.apply_prefix_args(&mut ffmpeg_cmd);
            ffmpeg_cmd
                .arg("-f")
                .arg("rawvideo")
                .arg("-pix_fmt")
                .arg(input_pix_fmt)
                .arg("-s")
                .arg(format!("{}x{}", width, height))
                .arg("-r")
                .arg(resolved.fps.to_string())
                .arg("-i")
                .arg("-");

            // --- Audio: offline mix to a float WAV, then mux alongside video.
            // The video stream is never re-encoded for audio (separate input),
            // and each audio source is decoded once + resampled once, so the
            // only lossy step is the final single AAC encode.
            let base_dir = j2v_types::project_base_dir(&project);
            let mix_wav: Option<PathBuf> = if no_audio {
                None
            } else {
                let audio_cache = AudioCache::with_base_dir(base_dir);
                let segments = collect_audio_segments(&proj, &resolved);
                // Phase 12 auto-foley: schedule procedural cues from visual
                // events. Absent `autoSfx` means disabled.
                let auto_cfg = proj.auto_sfx.clone().unwrap_or(j2v_types::AutoSfxConfig {
                    enabled: false,
                    ..Default::default()
                });
                let auto_events = collect_auto_sfx_events(&resolved, &auto_cfg);
                if segments.is_empty() && auto_events.is_empty() {
                    None
                } else {
                    for seg in &segments {
                        // A video with no audio track is normal and stays
                        // silent; only real load/decode failures warn.
                        // Procedural SFX segments synthesize (no file to probe).
                        if seg.sfx.is_some() {
                            continue;
                        }
                        if let Err(e) = audio_cache.probe_audio(&seg.src) {
                            eprintln!(
                                "Warning: audio source '{}' could not be decoded ({}); skipping its segment at {:.2}s.",
                                seg.src, e, seg.global_start
                            );
                        }
                    }
                    match mix_segments_with_auto_sfx(&segments, &auto_events, &auto_cfg, &audio_cache, resolved.total_duration, audio_rate) {
                        Ok(bus) => {
                            let tmp = std::env::temp_dir().join(format!(
                                "j2v_mix_{}_{}.wav",
                                std::process::id(),
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_millis())
                                    .unwrap_or(0)
                            ));
                            match write_stereo_f32_wav(&tmp, &bus, audio_rate) {
                                Ok(()) => Some(tmp),
                                Err(e) => {
                                    eprintln!("Warning: failed to write audio mixdown: {}; rendering video-only.", e);
                                    None
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!("Warning: audio mix failed ({}); rendering video-only.", e);
                            None
                        }
                    }
                }
            };

            if let Some(ref wav) = mix_wav {
                ffmpeg_cmd.arg("-i").arg(wav);
            }
            ffmpeg_cmd
                .arg("-map")
                .arg("0:v");
            if mix_wav.is_some() {
                ffmpeg_cmd
                    .arg("-map")
                    .arg("1:a")
                    .arg("-c:a")
                    .arg(audio_codec.as_str())
                    .arg("-b:a")
                    .arg(audio_bitrate.as_str())
                    .arg("-ar")
                    .arg(audio_rate.to_string())
                    .arg("-ac")
                    .arg("2");
            }
            encoder_plan.apply_codec_args(&mut ffmpeg_cmd);
            if !no_metadata {
                let container_meta = j2v_encoder::ContainerMetadata::from_project_meta(&proj.meta);
                container_meta.apply_to_cmd(&mut ffmpeg_cmd);
            }
            if let Some(parent) = output.parent() {
                if !parent.as_os_str().is_empty() {
                    if let Err(e) = fs::create_dir_all(parent) {
                        eprintln!(
                            "Error: Failed to create output directory '{}': {}",
                            parent.display(),
                            e
                        );
                        std::process::exit(1);
                    }
                }
            }

            let (mut ffmpeg, mut ffmpeg_stdin) = spawn_with_large_stdin_pipe(
                ffmpeg_cmd
                    .arg("-shortest")
                    .arg(&output)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null()),
                4 * 1024 * 1024,
            )
            .unwrap_or_else(|e| {
                eprintln!("Error: Failed to spawn FFmpeg: {}", e);
                std::process::exit(1);
            });

            let ctx = match RenderContext::new(width as i32, height as i32) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to initialize render context: {}\x1b[0m", e);
                    std::process::exit(1);
                }
            };
            let base_dir = j2v_types::project_base_dir(&project);
            let mut font_reg = FontRegistry::new();
            font_reg.load_project_fonts(&proj, base_dir);
            // The font registry is immutable from here on, so the render
            // workers can share it.
            let shared_fonts = SharedFontRegistry::new(font_reg);
            let image_cache = ImageCache::with_base_dir(base_dir);
            let video_cache = VideoCache::with_decode_options(
                base_dir,
                VideoDecodeOptions::from_hwaccel(requested_hwaccel),
            );
            let lottie_cache = LottieCache::with_base_dir(base_dir);
            let svg_cache = SvgCache::with_base_dir(base_dir);
            let qr_cache = QrMatrixCache::new();
            let audio_cache = AudioCache::with_base_dir(base_dir);
            let math_cache = MathCache::new();
            let _ = j2v_render::take_three_d_render_nanos();

            let pb = if !json {
                let bar = ProgressBar::new(total_frames);
                bar.set_style(
                    ProgressStyle::default_bar()
                        .template(
                            "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} frames ({fps} fps, eta {eta})",
                        )
                        .unwrap()
                        .progress_chars("#>-"),
                );
                Some(bar)
            } else {
                None
            };

            // Machine-readable progress for wrappers (e.g. j2v-server) that
            // capture a `--json` render. Opt-in via J2V_PROGRESS=1 so stdout
            // stays pure JSON and default CLI behaviour is unchanged.
            // Emitted to stderr as one line per throttled tick.
            let progress_json = json
                && std::env::var("J2V_PROGRESS")
                    .map(|v| v != "0")
                    .unwrap_or(false);
            let mut last_progress: Option<std::time::Instant> = None;

            let profile = std::env::var("J2V_PROFILE").is_ok();
            let prof_write = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
            // Debug aid: dump the raw frames the encoder receives.
            let raw_dump = std::env::var("J2V_RAW_DUMP").ok();
            let mut raw_dump_file: Option<std::fs::File> = raw_dump
                .as_ref()
                .map(|p| std::fs::File::create(p).expect("Failed to create raw dump file"));

            let frame_dur = 1.0 / (resolved.fps as f64);
            let frame_times: Vec<f64> = (0..total_frames)
                .map(|frame_idx| frame_idx as f64 * frame_dur)
                .collect();

            let resources = RenderResources {
                fonts: &shared_fonts,
                images: &image_cache,
                videos: &video_cache,
                lotties: &lottie_cache,
                svgs: &svg_cache,
                qrs: &qr_cache,
                audios: &audio_cache,
                maths: &math_cache,
            };
            let effective_gpu = if gpu {
                if let Err(reason) = RenderContext::probe_gpu_support() {
                    eprintln!(
                        "Warning: {} — falling back to multi-threaded CPU raster.",
                        reason
                    );
                    false
                } else {
                    true
                }
            } else {
                false
            };
            let chosen_threads = if effective_gpu {
                1
            } else {
                threads
                    .unwrap_or_else(|| j2v_cli::default_render_threads(encoder_plan.used.is_hardware()))
                    .min((total_frames as usize).max(1))
                    .max(1)
            };
            let render_options = ParallelRenderOptions {
                threads: chosen_threads,
                queue_depth: if effective_gpu { 4 } else { (chosen_threads * 2).max(4) },
                use_gpu: effective_gpu,
                pixel_format: if alpha {
                    FramePixelFormat::Yuva420p
                } else if use_nv12 {
                    FramePixelFormat::Nv12
                } else if use_yuv420p {
                    FramePixelFormat::Yuv420p
                } else {
                    FramePixelFormat::Rgba8888
                },
                ..Default::default()
            };

            let prof_write_c = Arc::clone(&prof_write);
            let pb_c = pb.clone();
            let mut ffmpeg_stdin_c = ffmpeg_stdin;
            let mut raw_dump_c = raw_dump_file.take();

            let render_result = render_frames_parallel(
                &resolved,
                &frame_times,
                &resources,
                width as i32,
                height as i32,
                &ctx.layout_cache,
                &ctx.paragraph_cache,
                &ctx.background_cache,
                &render_options,
                |_index, pixels| {
                    let p0 = Instant::now();
                    ffmpeg_stdin_c
                        .write_all(pixels)
                        .map_err(|e| format!("Failed to write frame to FFmpeg: {}", e))?;
                    let p1 = Instant::now();
                    prof_write_c.fetch_add(
                        (p1 - p0).as_nanos() as u64,
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    if let Some(file) = raw_dump_c.as_mut() {
                        use std::io::Write as _;
                        file.write_all(pixels)
                            .map_err(|e| format!("Failed to write raw dump: {}", e))?;
                    }
                    if let Some(ref bar) = pb_c {
                        bar.inc(1);
                    }
                    if progress_json {
                        emit_render_progress(
                            &mut last_progress,
                            _index as u64 + 1,
                            total_frames,
                            start,
                        );
                    }
                    Ok(())
                },
            );
            let stats = match render_result {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Render failed: {}", e);
                    std::process::exit(1);
                }
            };
            // Put the writer back so the pipe is closed exactly once.
            let three_d_ns = j2v_render::take_three_d_render_nanos();
            let decode_stats = video_cache.decode_stats();
            j2v_render::clear_three_d_cache();
            ffmpeg_stdin = ffmpeg_stdin_c;
            drop(raw_dump_c);

            if profile {
                let ms = |nanos: u64| nanos as f64 / 1_000_000.0;
                let write_ns = prof_write.load(std::sync::atomic::Ordering::Relaxed);
                eprintln!(
                    "[j2v-profile] threads={} | encoder={} | decode={} | raster {:.2}s ({:.1} ms/frame cpu) | 3d {:.2}s | readback {:.2}s ({:.1} ms/frame cpu) | pipe {:.2}s ({:.1} ms/frame) | render wall {:.2}s",
                    render_options.threads,
                    encoder_plan.ffmpeg_name,
                    decode_stats.used,
                    ms(stats.render_nanos) / 1000.0,
                    ms(stats.render_nanos) / total_frames as f64,
                    ms(three_d_ns) / 1000.0,
                    ms(stats.extract_nanos) / 1000.0,
                    ms(stats.extract_nanos) / total_frames as f64,
                    ms(write_ns) / 1000.0,
                    ms(write_ns) / total_frames as f64,
                    ms(stats.wall_nanos) / 1000.0,
                );
            }

            drop(ffmpeg_stdin); // Close stdin so FFmpeg finalizes the container

            let status = ffmpeg
                .wait()
                .expect("Failed to wait on FFmpeg process");

            if let Some(ref bar) = pb {
                bar.finish_with_message("Done!");
            }

            let total_elapsed = start.elapsed().as_secs_f64();
            let render_fps = (total_frames as f64) / total_elapsed;
            let had_audio = mix_wav.is_some();
            if let Some(wav) = mix_wav {
                let _ = std::fs::remove_file(&wav);
            }

            let runtime_shader_errors = j2v_render::take_runtime_shader_errors();
            if !runtime_shader_errors.is_empty() {
                let _ = std::fs::remove_file(&output);
                if json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "success": false,
                            "error": runtime_shader_errors[0],
                            "shaderErrors": runtime_shader_errors,
                        })
                    );
                } else {
                    for err in &runtime_shader_errors {
                        eprintln!("\x1b[1;31m✕ {}\x1b[0m", err);
                    }
                }
                std::process::exit(1);
            }

            let prune_stats = if status.success() {
                let sidecar_keep: Option<std::collections::HashSet<PathBuf>> =
                    if align_report.sidecars_verified {
                        Some(align_report.active_sidecars.iter().cloned().collect())
                    } else {
                        None
                    };
                match tts_manager.prune_unused_for_project(&proj, sidecar_keep.as_ref()) {
                    Ok(ps) => {
                        if !json && (ps.removed_wavs > 0 || ps.removed_sidecars > 0) {
                            eprintln!(
                                "\x1b[90m[tts] pruned {} unused audio file(s) and {} sidecar(s) from {}\x1b[0m",
                                ps.removed_wavs,
                                ps.removed_sidecars,
                                tts_manager.cache.base_dir().display()
                            );
                        }
                        Some(ps)
                    }
                    Err(e) => {
                        if !json {
                            eprintln!("\x1b[1;33m⚠ [tts] cleanup warning: {}\x1b[0m", e);
                        }
                        None
                    }
                }
            } else {
                None
            };

            if json {
                let out = serde_json::json!({
                    "success": status.success(),
                    "output": output.to_string_lossy(),
                    "totalFrames": total_frames,
                    "durationSeconds": resolved.total_duration,
                    "elapsedSeconds": total_elapsed,
                    "renderFps": render_fps,
                    "hasAudio": had_audio,
                    "ttsPrunedWavs": prune_stats.map(|s| s.removed_wavs).unwrap_or(0),
                    "ttsPrunedSidecars": prune_stats.map(|s| s.removed_sidecars).unwrap_or(0),
                    "threads": render_options.threads,
                    "encoderRequested": encoder_plan.requested.as_str(),
                    "encoderUsed": encoder_plan.ffmpeg_name,
                    "encoderFallbackReason": encoder_plan.fallback_reason,
                    "qualityMode": encoder_plan.quality_mode.as_str(),
                    "preset": encoder_plan.effective_preset,
                    "crf": crf,
                    "bitrate": bitrate,
                    "decodeHwaccelRequested": decode_stats.requested.as_str(),
                    "decodeHwaccelUsed": decode_stats.used,
                    "decodeFallbackReason": decode_stats.fallback_reason,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                println!(
                    "Finished rendering to {:?} in {:.2}s ({:.1} fps avg){}",
                    output, total_elapsed, render_fps,
                    if had_audio { " [audio muxed]" } else { "" }
                );
            }
        }
        Commands::Bundle { project, output } => {
            let start = Instant::now();
            // Bundle $refs first, then expand templates so the output is a
            // fully self-contained primitive project (no custom tags left).
            let in_path = project.clone();
            let base_dir = j2v_types::project_base_dir(&in_path);
            let raw = match fs::read_to_string(&in_path) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to read project '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let raw_val: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Invalid JSON in '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let mut bundled_val = match j2v_types::bundle_project_value(&raw_val, base_dir) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to bundle project '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let (mut expanded_bundled, stats) = match j2v_template::expand_project_value_full(bundled_val, base_dir) {
                Ok(res) => res,
                Err(e) => {
                    eprintln!(
                        "\x1b[1;31m✕ Template expansion failed: {}\x1b[0m",
                        j2v_cli::project_load::format_template_error(&e)
                    );
                    std::process::exit(1);
                }
            };
            let expanded_templates = stats.templates_expanded;
            for w in &stats.warnings {
                eprintln!("\x1b[1;33m⚠ template: {}\x1b[0m", w);
            }
            if let Some(obj) = expanded_bundled.as_object_mut() {
                obj.remove("templates");
            }
            bundled_val = expanded_bundled;
            if let Some(parent) = output.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let json_str = serde_json::to_string_pretty(&bundled_val).unwrap();
            if let Err(e) = fs::write(&output, json_str) {
                eprintln!("\x1b[1;31m✕ Failed to write bundled project to '{:?}': {}\x1b[0m", output, e);
                std::process::exit(1);
            }
            let (item_label, item_count) = if let Some(images) = bundled_val
                .get("images")
                .and_then(|s| s.as_array())
            {
                ("images", images.len())
            } else {
                (
                    "scenes",
                    bundled_val
                        .get("scenes")
                        .and_then(|s| s.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0),
                )
            };
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            println!(
                "Successfully bundled {:?} ({} {}{}) -> {:?} in {:.2}ms",
                project,
                item_count,
                item_label,
                if expanded_templates > 0 {
                    format!(", {} templates expanded", expanded_templates)
                } else {
                    String::new()
                },
                output,
                elapsed
            );
        }
        Commands::Split {
            project,
            dir,
            output,
        } => {
            let start = Instant::now();
            let raw_text = match fs::read_to_string(&project) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to read project '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let raw_val: serde_json::Value = match serde_json::from_str(&raw_text) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Invalid JSON in '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let is_images = j2v_types::is_image_project_value(&raw_val);

            let target_output = output.unwrap_or_else(|| project.clone());
            let output_dir = target_output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."));
            let item_dir_name = dir.unwrap_or_else(|| {
                std::path::PathBuf::from(if is_images { "images" } else { "scenes" })
            });
            let target_items_dir = output_dir.join(&item_dir_name);
            let rel_dir = match target_items_dir.strip_prefix(output_dir) {
                Ok(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                Ok(_) => std::path::PathBuf::from("."),
                Err(_) => {
                    eprintln!(
                        "\x1b[1;31m✕ Split directory '{:?}' must be inside output directory '{:?}' so $refs remain valid\x1b[0m",
                        target_items_dir, output_dir
                    );
                    std::process::exit(1);
                }
            };
            if let Err(e) = fs::create_dir_all(&target_items_dir) {
                eprintln!("\x1b[1;31m✕ Failed to create output directory '{:?}': {}\x1b[0m", target_items_dir, e);
                std::process::exit(1);
            }

            if is_images {
                let raw_image_project: j2v_types::RawImageProject =
                    match serde_json::from_value(raw_val) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("\x1b[1;31m✕ Failed to parse image project '{:?}': {}\x1b[0m", project, e);
                            std::process::exit(1);
                        }
                    };
                let mut new_images = Vec::with_capacity(raw_image_project.images.len());
                let mut split_count = 0usize;
                let mut used_names: std::collections::HashSet<String> = std::collections::HashSet::new();
                for (idx, item) in raw_image_project.images.into_iter().enumerate() {
                    match item {
                        j2v_types::ImageItem::Inline(spec) => {
                            let safe = commands::images::sanitize_image_id(&spec.id, idx);
                            let mut filename = format!("{}.json", safe);
                            if !used_names.insert(filename.clone()) {
                                filename = format!("{}-{}.json", safe, idx + 1);
                                used_names.insert(filename.clone());
                            }
                            let item_path = target_items_dir.join(&filename);
                            let item_json = match serde_json::to_string_pretty(&spec) {
                                Ok(s) => s,
                                Err(e) => {
                                    eprintln!("\x1b[1;31m✕ Failed to serialize image '{:?}': {}\x1b[0m", item_path, e);
                                    std::process::exit(1);
                                }
                            };
                            if let Err(e) = fs::write(&item_path, item_json) {
                                eprintln!("\x1b[1;31m✕ Failed to write image file '{:?}': {}\x1b[0m", item_path, e);
                                std::process::exit(1);
                            }
                            let rel_path = format!(
                                "{}/{}",
                                rel_dir.to_string_lossy().replace('\\', "/").trim_end_matches('/'),
                                filename
                            );
                            new_images.push(j2v_types::ImageItem::Reference(j2v_types::ImageReference {
                                ref_path: rel_path,
                                id: None,
                                width: None,
                                height: None,
                                background: None,
                                format: None,
                                quality: None,
                                scale: None,
                                output: None,
                                include_overlays: None,
                                at: None,
                                duration: None,
                                fps: None,
                            }));
                            split_count += 1;
                        }
                        j2v_types::ImageItem::Reference(r) => {
                            new_images.push(j2v_types::ImageItem::Reference(r));
                        }
                    }
                }
                let updated_project = j2v_types::RawImageProject {
                    version: raw_image_project.version,
                    meta: raw_image_project.meta,
                    variables: raw_image_project.variables,
                    fonts: raw_image_project.fonts,
                    theme: raw_image_project.theme,
                    overlays: raw_image_project.overlays,
                    templates: raw_image_project.templates,
                    styles: raw_image_project.styles,
                    keyframes: raw_image_project.keyframes,
                    images: new_images,
                };
                let updated_json = match serde_json::to_string_pretty(&updated_project) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("\x1b[1;31m✕ Failed to serialize updated project: {}\x1b[0m", e);
                        std::process::exit(1);
                    }
                };
                if let Err(e) = fs::write(&target_output, updated_json) {
                    eprintln!("\x1b[1;31m✕ Failed to write updated project to '{:?}': {}\x1b[0m", target_output, e);
                    std::process::exit(1);
                }
                let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "Successfully split {} inline image(s) into '{:?}', updated project {:?} in {:.2}ms",
                    split_count, target_items_dir, target_output, elapsed
                );
            } else {
            let raw_project = match load_raw_project_file(&project) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("\x1b[1;31m✕ Failed to read/parse project '{:?}': {}\x1b[0m", project, e);
                    std::process::exit(1);
                }
            };
            let target_scenes_dir = target_items_dir;
            let mut new_scenes = Vec::with_capacity(raw_project.scenes.len());
            let mut split_count = 0;

            for (idx, scene_item) in raw_project.scenes.into_iter().enumerate() {
                match scene_item {
                    SceneItem::Inline(scene) => {
                        let filename = format!("{:02}-{}.json", idx + 1, scene.id);
                        let scene_path = target_scenes_dir.join(&filename);
                        let scene_json = serde_json::to_string_pretty(&scene).unwrap();
                        if let Err(e) = fs::write(&scene_path, scene_json) {
                            eprintln!("\x1b[1;31m✕ Failed to write scene file '{:?}': {}\x1b[0m", scene_path, e);
                            std::process::exit(1);
                        }

                        let rel_path = format!(
                            "{}/{}",
                            rel_dir.to_string_lossy().replace('\\', "/").trim_end_matches('/'),
                            filename
                        );
                        new_scenes.push(SceneItem::Reference(SceneReference {
                            ref_path: rel_path,
                            id: None,
                            duration: None,
                            background: None,
                            transition: None,
                        }));
                        split_count += 1;
                    }
                    SceneItem::Reference(r) => {
                        new_scenes.push(SceneItem::Reference(r));
                    }
                }
            }

            let updated_project = RawProject {
                version: raw_project.version,
                meta: raw_project.meta,
                variables: raw_project.variables,
                fonts: raw_project.fonts,
                audio: raw_project.audio,
                outro: raw_project.outro,
                tts: raw_project.tts,
                theme: raw_project.theme,
                auto_sfx: raw_project.auto_sfx,
                scenes: new_scenes,
                overlays: raw_project.overlays,
                templates: raw_project.templates,
                styles: raw_project.styles,
                keyframes: raw_project.keyframes,
            };

            let updated_json = serde_json::to_string_pretty(&updated_project).unwrap();
            if let Err(e) = fs::write(&target_output, updated_json) {
                eprintln!("\x1b[1;31m✕ Failed to write updated project to '{:?}': {}\x1b[0m", target_output, e);
                std::process::exit(1);
            }

            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            println!(
                "Successfully split {} inline scene(s) into '{:?}', updated project {:?} in {:.2}ms",
                split_count, target_scenes_dir, target_output, elapsed
            );
            }
        }
        Commands::Voices {
            language,
            project,
            gender,
            model,
            service,
            query,
            list_languages,
            audio_tags,
            category,
            include_disabled,
            json,
        } => {
            if let Err(e) = commands::voices::run_voices(
                language,
                project,
                gender,
                model,
                service,
                query,
                list_languages,
                audio_tags,
                category,
                include_disabled,
                json,
                cli.config,
            ) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Assets { action } => {
            if let Err(e) = commands::assets::run_assets(action, cli.config) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Icons { action } => {
            commands::icons::run_icons_command(action);
        }
        Commands::Config { action } => {
            if let Err(e) = commands::config::run_config(action, cli.config) {
                eprintln!("\x1b[31mError:\x1b[0m {}", e);
                std::process::exit(1);
            }
        }
        Commands::Docs { action } => match action {
            DocsAction::List { audience, json } => {
                commands::docs::docs_list(audience, json)
            }
            DocsAction::Show {
                id,
                section,
                max_chars,
                json,
            } => commands::docs::docs_show(id, section, max_chars, json),
            DocsAction::Search { query, top_k, json } => {
                commands::docs::docs_search(query.join(" "), top_k, json)
            }
        },
        Commands::Nodes { action } => match action {
            NodesAction::List { query, json } => commands::docs::nodes_list(query, json),
            NodesAction::Show {
                name,
                max_chars,
                json,
            } => commands::docs::nodes_show(name, max_chars, json),
        },
        Commands::Styles { action } => match action {
            StylesAction::List { json } => commands::docs::styles_list(json),
            StylesAction::Search { query, top_k, json } => {
                commands::docs::styles_search(query.join(" "), top_k, json)
            }
        },
        Commands::Skill { action } => match action {
            SkillAction::Install {
                dir,
                skill,
                force,
                json,
            } => commands::docs::skill_install(dir, skill, force, json),
            SkillAction::Show { skill, json } => commands::docs::skill_show(skill, json),
        },
        Commands::Templates { action } => match action {
            TemplatesAction::List { project, category, json } => {
                commands::templates::templates_list(project, category, json)
            }
            TemplatesAction::Search {
                query,
                project,
                top_k,
                json,
            } => commands::templates::templates_search(query.join(" "), project, top_k, json),
            TemplatesAction::Show { tag, project, json } => {
                commands::templates::templates_show(tag, project, json)
            }
            TemplatesAction::Paths { project, json } => {
                commands::templates::templates_paths(project, json)
            }
        },
        Commands::Sfx { action } => match action {
            SfxAction::List { json } => {
                commands::sfx::sfx_list(json)
            }
            SfxAction::Preview { name, pitch, duration, output, json } => {
                commands::sfx::sfx_preview(name, pitch, duration, output, json)
            }
        },
        Commands::Schema { section } => {
            let spec = j2v_types::get_project_spec(section.as_deref());
            println!("{}", serde_json::to_string_pretty(&spec).unwrap());
        }
    }
}

#[cfg(test)]
mod cli_parse_tests {
    use super::*;

    #[test]
    fn parses_images_command_args() {
        let cli = Cli::try_parse_from([
            "j2v",
            "images",
            "pack.json",
            "-o",
            "out",
            "--only",
            "hero,1..2",
            "--format",
            "webp",
            "--quality",
            "90",
            "--scale",
            "2.0",
            "--width",
            "800",
            "--inspect-overlay",
            "--json",
        ])
        .expect("images args should parse");
        match cli.command {
            Some(Commands::Images {
                project,
                output,
                only,
                format,
                quality,
                scale,
                width,
                inspect_overlay,
                json,
            }) => {
                assert_eq!(project, PathBuf::from("pack.json"));
                assert_eq!(output, Some(PathBuf::from("out")));
                assert_eq!(only.as_deref(), Some("hero,1..2"));
                assert_eq!(format.as_deref(), Some("webp"));
                assert_eq!(quality, Some(90));
                assert!((scale.unwrap_or(0.0) - 2.0).abs() < 1e-6);
                assert_eq!(width, Some(800));
                assert!(inspect_overlay);
                assert!(json);
            }
            other => panic!("expected Images command, got {:?}", other.is_some()),
        }
    }

    #[test]
    fn parses_images_command_defaults() {
        let cli = Cli::try_parse_from(["j2v", "images"])
            .expect("images defaults should parse");
        match cli.command {
            Some(Commands::Images {
                project,
                output,
                only,
                format,
                quality,
                scale,
                width,
                inspect_overlay,
                json,
            }) => {
                assert_eq!(project, PathBuf::from("project.json"));
                assert!(output.is_none());
                assert!(only.is_none());
                assert!(format.is_none());
                assert!(quality.is_none());
                assert!(scale.is_none());
                assert!(width.is_none());
                assert!(!inspect_overlay);
                assert!(!json);
            }
            _ => panic!("expected Images command"),
        }
    }
}
