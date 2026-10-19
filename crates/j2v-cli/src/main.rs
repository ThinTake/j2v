use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

use j2v_audio::{collect_audio_segments, mix_segments, write_stereo_f32_wav, AudioCache};
use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::resolve_project;
use j2v_types::{
    load_project_file, load_raw_project_file, RawProject, SceneItem, SceneReference,
};

pub mod commands;
pub mod mcp;
pub mod time_selector;

#[derive(Parser)]
#[command(name = "j2v")]
#[command(about = "High-performance native JSON-to-Video engine in Rust")]
#[command(version)]
pub struct Cli {
    /// Start Model Context Protocol (MCP) server over stdio
    #[arg(long)]
    pub mcp: bool,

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
    },

    /// Calculate total and per-scene durations without rendering pixels
    Duration {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(long)]
        json: bool,
    },

    /// Inspect timeline DAG, active nodes, and scenes
    Inspect {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(long)]
        json: bool,
    },

    /// Bundle a modular project with external scene files into a single standalone project.json
    Bundle {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(short, long, default_value = "bundled.json")]
        output: PathBuf,
    },

    /// Split a monolithic project.json into modular scene files referenced via $ref
    Split {
        #[arg(default_value = "project.json")]
        project: PathBuf,

        #[arg(short, long, default_value = "scenes")]
        dir: PathBuf,

        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Start Model Context Protocol (MCP) server over stdio for AI agent pair programming
    Mcp,

    /// List available TTS voices for a language based on the enabled service provider
    Voices {
        /// Target language code or locale (e.g., "en", "hi-IN", "ko", "ja")
        #[arg(short, long)]
        language: Option<String>,

        /// Optional path to project JSON to resolve project-specific TTS provider routing
        #[arg(short, long)]
        project: Option<PathBuf>,

        /// Filter by gender (male, female)
        #[arg(short, long)]
        gender: Option<String>,

        /// Filter by model (e.g. bulbul:v4-flash, bulbul:v3)
        #[arg(short, long)]
        model: Option<String>,

        /// Search query matching ID, name, description, or use cases
        #[arg(short, long)]
        query: Option<String>,

        /// List all supported languages across enabled providers
        #[arg(long)]
        list_languages: bool,

        /// Output results in JSON format
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    if cli.mcp || matches!(cli.command, Some(Commands::Mcp)) {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to initialize Tokio runtime for MCP server");
        if let Err(e) = rt.block_on(mcp::run_mcp_stdio()) {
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
        Commands::Mcp => unreachable!(),
        Commands::Duration { project, json } => {
            let start = Instant::now();
            let proj = match load_project_file(&project) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("Failed to read/resolve project file '{:?}': {}", project, e);
                    std::process::exit(1);
                }
            };

            let resolved = match resolve_project(&proj) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Timeline resolution error: {}", e);
                    std::process::exit(1);
                }
            };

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
                println!("\nJ2V Native Timeline Inspection:");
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
                println!("  Resolved in:    {:.2}ms\n", elapsed);
            }
        }
        Commands::Inspect { project, json } => {
            let proj = load_project_file(&project).unwrap_or_else(|e| panic!("Failed to load project: {}", e));
            let resolved = resolve_project(&proj).expect("Timeline error");

            if json {
                let out = serde_json::to_string_pretty(&resolved).unwrap();
                println!("{}", out);
            } else {
                println!("{:#?}", resolved);
            }
        }
        Commands::Validate { project, json } => {
            commands::validate::run_validate_command(&project, json);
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
            });
        }
        Commands::Strip {
            project,
            count,
            every,
            times,
            scene,
            from,
            to,
            columns,
            thumb_width,
            gap,
            pad,
            label_style,
            output,
            json,
        } => {
            commands::strip::run_strip_command(commands::strip::StripArgs {
                project_path: &project,
                count,
                every: every.as_deref(),
                times: times.as_deref(),
                scene: scene.as_deref(),
                from: from.as_deref(),
                to: to.as_deref(),
                columns,
                thumb_width,
                gap,
                pad,
                label_style: &label_style,
                output_path: output.as_ref(),
                json,
            });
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
        } => {
            let start = Instant::now();
            let mut proj = load_project_file(&project)
                .unwrap_or_else(|e| panic!("Project parsing/loading error: {}", e));

            let base_dir = project.parent().unwrap_or_else(|| std::path::Path::new("."));
            let tts_manager = j2v_audio::TtsManager::new(&proj, base_dir);
            if let Err(e) = tts_manager.synthesize_project(&mut proj) {
                eprintln!("Warning: TTS synthesis encountered an issue: {}; proceeding with estimated narrator durations.", e);
            }

            let mut resolved = resolve_project(&proj)
                .unwrap_or_else(|e| panic!("Timeline resolution error: {}", e));

            if let Some(custom_fps) = fps {
                resolved.fps = custom_fps;
            }

            let total_frames = ((resolved.total_duration * resolved.fps as f64).round() as u64).max(1);
            let width = resolved.width;
            let height = resolved.height;

            if !json {
                println!(
                    "Rendering {:?} ({}x{} @ {} fps, {} frames, {:.2}s)...",
                    project, width, height, resolved.fps, total_frames, resolved.total_duration
                );
            }

            // Spawn FFmpeg streaming rawvideo via stdin
            let mut ffmpeg_cmd = Command::new("ffmpeg");
            ffmpeg_cmd
                .arg("-y")
                .arg("-f")
                .arg("rawvideo")
                .arg("-pix_fmt")
                .arg("rgba")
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
            let base_dir = project.parent().unwrap_or_else(|| std::path::Path::new("."));
            let mix_wav: Option<PathBuf> = if no_audio {
                None
            } else {
                let audio_cache = AudioCache::with_base_dir(base_dir);
                let segments = collect_audio_segments(&proj, &resolved);
                if segments.is_empty() {
                    None
                } else {
                    for seg in &segments {
                        if !audio_cache.has_audio(&seg.src) {
                            eprintln!(
                                "Warning: audio source '{}' could not be decoded (missing file or no audio stream); skipping its segment at {:.2}s.",
                                seg.src, seg.global_start
                            );
                        }
                    }
                    match mix_segments(&segments, &audio_cache, resolved.total_duration, audio_rate) {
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
            let mut ffmpeg = ffmpeg_cmd
                .arg("-c:v")
                .arg("libx264")
                .arg("-pix_fmt")
                .arg("yuv420p")
                .arg("-preset")
                .arg("fast")
                .arg("-crf")
                .arg("18")
                .arg("-shortest")
                .arg(&output)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap_or_else(|e| panic!("Failed to spawn ffmpeg: {}", e));

            let mut ffmpeg_stdin = ffmpeg
                .stdin
                .take()
                .expect("Failed to open FFmpeg stdin pipe");

            let mut ctx = RenderContext::new(width as i32, height as i32)
                .unwrap_or_else(|e| panic!("Failed to initialize render context: {}", e));
            let base_dir = project.parent().unwrap_or_else(|| std::path::Path::new("."));
            let mut font_reg = FontRegistry::new();
            font_reg.load_project_fonts(&proj, base_dir);
            let image_cache = ImageCache::with_base_dir(base_dir);
            let video_cache = VideoCache::with_base_dir(base_dir);
            let lottie_cache = LottieCache::with_base_dir(base_dir);
            let svg_cache = SvgCache::with_base_dir(base_dir);
            let qr_cache = QrMatrixCache::new();
            let audio_cache = AudioCache::with_base_dir(base_dir);
            let math_cache = MathCache::new();

            let buffer_size = (width * height * 4) as usize;
            let mut rgba_buffer = vec![0u8; buffer_size];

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

            let frame_dur = 1.0 / (resolved.fps as f64);
            for frame_idx in 0..total_frames {
                let t = frame_idx as f64 * frame_dur;
                render_project_frame(&resolved, t, &mut ctx, &font_reg, &image_cache, &video_cache, &lottie_cache, &svg_cache, &qr_cache, &audio_cache, &math_cache);
                ctx.extract_pixels(&mut rgba_buffer)
                    .unwrap_or_else(|e| panic!("Failed to extract pixels: {}", e));

                ffmpeg_stdin
                    .write_all(&rgba_buffer)
                    .unwrap_or_else(|e| panic!("Failed to write frame to FFmpeg: {}", e));

                if let Some(ref bar) = pb {
                    bar.inc(1);
                }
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

            if json {
                let out = serde_json::json!({
                    "success": status.success(),
                    "output": output.to_string_lossy(),
                    "totalFrames": total_frames,
                    "durationSeconds": resolved.total_duration,
                    "elapsedSeconds": total_elapsed,
                    "renderFps": render_fps,
                    "hasAudio": had_audio,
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
            let bundled_val = j2v_types::bundle_project_file(&project, &output)
                .unwrap_or_else(|e| panic!("Failed to bundle project '{:?}': {}", project, e));
            let scene_count = bundled_val
                .get("scenes")
                .and_then(|s| s.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            println!(
                "Successfully bundled {:?} ({} scenes) -> {:?} in {:.2}ms",
                project,
                scene_count,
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
            let raw_project = load_raw_project_file(&project)
                .unwrap_or_else(|e| panic!("Failed to read/parse project '{:?}': {}", project, e));

            let project_dir = project.parent().unwrap_or_else(|| std::path::Path::new("."));
            let target_scenes_dir = project_dir.join(&dir);
            fs::create_dir_all(&target_scenes_dir).unwrap_or_else(|e| {
                panic!("Failed to create scenes directory '{:?}': {}", target_scenes_dir, e)
            });

            let mut new_scenes = Vec::with_capacity(raw_project.scenes.len());
            let mut split_count = 0;

            for (idx, scene_item) in raw_project.scenes.into_iter().enumerate() {
                match scene_item {
                    SceneItem::Inline(scene) => {
                        let filename = format!("{:02}-{}.json", idx + 1, scene.id);
                        let scene_path = target_scenes_dir.join(&filename);
                        let scene_json = serde_json::to_string_pretty(&scene).unwrap();
                        fs::write(&scene_path, scene_json)
                            .unwrap_or_else(|e| panic!("Failed to write scene file '{:?}': {}", scene_path, e));

                        let rel_path = format!("{}/{}", dir.display(), filename);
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
                scenes: new_scenes,
            };

            let target_output = output.unwrap_or_else(|| project.clone());
            let updated_json = serde_json::to_string_pretty(&updated_project).unwrap();
            fs::write(&target_output, updated_json)
                .unwrap_or_else(|e| panic!("Failed to write updated project to '{:?}': {}", target_output, e));

            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            println!(
                "Successfully split {} inline scene(s) into '{:?}', updated project {:?} in {:.2}ms",
                split_count, target_scenes_dir, target_output, elapsed
            );
        }
        Commands::Voices {
            language,
            project,
            gender,
            model,
            query,
            list_languages,
            json,
        } => {
            if let Err(e) = commands::voices::run_voices(
                language,
                project,
                gender,
                model,
                query,
                list_languages,
                json,
            ) {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    }
}
