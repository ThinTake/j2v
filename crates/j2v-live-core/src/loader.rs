use std::path::Path;
use std::sync::Arc;

use j2v_audio::{
    collect_audio_segments, collect_auto_sfx_events, ensure_word_timings,
    mix_segments_with_auto_sfx, AlignOverrides, AudioCache, TtsManager, DEFAULT_SAMPLE_RATE,
};
use j2v_render::{
    background::{background_is_opaque, BackgroundCache},
    FontRegistry, ImageCache, LottieCache, MathCache, ParagraphCache, QrMatrixCache,
    SceneLayoutCache, SharedFontRegistry, SvgCache, VideoCache,
};
use j2v_timeline::types::ResolvedProject;

use crate::error::LiveCoreError;
use crate::types::{ProjectSummary, SceneMarker};

/// Fully resolved project, pre-baked dynamic frames, shared render caches, and
/// pre-mixed 48 kHz stereo audio buffer.
pub struct LoadedEngineProject {
    pub resolved: Arc<ResolvedProject>,
    pub fonts: Arc<SharedFontRegistry>,
    pub images: ImageCache,
    pub videos: VideoCache,
    pub lotties: LottieCache,
    pub svgs: SvgCache,
    pub qrs: QrMatrixCache,
    pub audios: AudioCache,
    pub maths: MathCache,
    pub layouts: SceneLayoutCache,
    pub paragraphs: ParagraphCache,
    pub backgrounds: BackgroundCache,
    /// Interleaved stereo 48 kHz `f32` audio bus (empty if project has no audio).
    pub audio_pcm: Arc<Vec<f32>>,
    pub summary: ProjectSummary,
}

/// Loads, expands templates, applies stylesheets, resolves timelines, pre-bakes
/// dynamic frame scripts, loads fonts, prewarms math/layout caches, and mixes
/// the 48 kHz stereo audio bus.
pub fn load_project_for_live(path: &Path) -> Result<LoadedEngineProject, LiveCoreError> {
    if !path.exists() {
        return Err(LiveCoreError::ProjectNotFound(path.display().to_string()));
    }

    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let (mut project, _template_stats) = j2v_template::load_project_with_templates(path)?;
    let _ = j2v_css::apply_project_stylesheets(&mut project);

    let align = AlignOverrides::from_env();
    let tts = TtsManager::with_config(&project, base_dir, align.config_path.as_deref());
    tts.inject_cached_durations(&mut project);
    if j2v_timeline::project_uses_word_refs(&project) || align.mode.as_deref() == Some("forced") {
        let _ = tts.synthesize_project(&mut project);
    }

    ensure_word_timings(&mut project, base_dir, &align)
        .map_err(|e| LiveCoreError::Align(e.to_string()))?;

    let mut resolved =
        j2v_timeline::resolve_project(&project).map_err(|e| LiveCoreError::Timeline(e.to_string()))?;

    let audio_cache = AudioCache::with_base_dir(base_dir);
    j2v_template::bake_resolved_project(&mut resolved, &audio_cache)?;

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&project, base_dir);
    let shared_fonts = Arc::new(SharedFontRegistry::new(font_reg));

    let images = ImageCache::with_base_dir(base_dir);
    let videos = VideoCache::with_base_dir(base_dir);
    let lotties = LottieCache::with_base_dir(base_dir);
    let svgs = SvgCache::with_base_dir(base_dir);
    let qrs = QrMatrixCache::new();
    let maths = MathCache::new();
    let layouts = SceneLayoutCache::new();
    let paragraphs = ParagraphCache::new();
    let backgrounds = BackgroundCache::new();

    // Prewarm math & scene layouts once so frame scrubbing and playback stay fast.
    maths.prewarm_project(&resolved);
    layouts.prewarm_project(&resolved, shared_fonts.inner());

    // Pre-mix master audio bus at 48 kHz stereo.
    let segments = collect_audio_segments(&project, &resolved);
    let auto_cfg = project.auto_sfx.clone().unwrap_or(j2v_types::AutoSfxConfig {
        enabled: false,
        ..Default::default()
    });
    let auto_events = collect_auto_sfx_events(&resolved, &auto_cfg);
    let audio_pcm = if segments.is_empty() && auto_events.is_empty() {
        Arc::new(Vec::new())
    } else {
        let mixed = mix_segments_with_auto_sfx(
            &segments,
            &auto_events,
            &auto_cfg,
            &audio_cache,
            resolved.total_duration,
            DEFAULT_SAMPLE_RATE,
        )
        .map_err(|e| LiveCoreError::Audio(e.to_string()))?;
        Arc::new(mixed)
    };

    let fps = resolved.fps.max(1);
    let total_frames = ((resolved.total_duration * fps as f64).round() as u64).max(1);
    let title = if project.meta.title.trim().is_empty() {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string()
    } else {
        project.meta.title.clone()
    };

    let scenes = resolved
        .scenes
        .iter()
        .map(|s| SceneMarker {
            id: s.id.clone(),
            start_time: s.start_time,
            duration: s.duration,
        })
        .collect();

    let summary = ProjectSummary {
        title,
        width: resolved.width,
        height: resolved.height,
        fps,
        total_duration: resolved.total_duration,
        total_frames,
        is_transparent: !background_is_opaque(&resolved.background),
        has_audio: !audio_pcm.is_empty(),
        scenes,
    };

    Ok(LoadedEngineProject {
        resolved: Arc::new(resolved),
        fonts: shared_fonts,
        images,
        videos,
        lotties,
        svgs,
        qrs,
        audios: audio_cache,
        maths,
        layouts,
        paragraphs,
        backgrounds,
        audio_pcm,
        summary,
    })
}

/// Parses common preview `--time` selectors (`1.5s`, `500ms`, `45f`, `f45`,
/// `50%`, `mm:ss.ms`, `scene@50%`, `scene@start`, `scene@end`) into global
/// seconds clamped to `[0, total_duration]`.
pub fn parse_preview_time_selector(
    raw: &str,
    resolved: &ResolvedProject,
) -> Result<f64, LiveCoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0.0);
    }

    let seconds = if let Some((scene_ref, offset_raw)) = trimmed.split_once('@') {
        let scene = resolved
            .scenes
            .iter()
            .enumerate()
            .find(|(idx, s)| {
                s.id == scene_ref.trim() || scene_ref.trim().parse::<usize>().ok() == Some(*idx)
            })
            .map(|(_, s)| s)
            .ok_or_else(|| {
                LiveCoreError::InvalidTimeSelector(
                    raw.to_string(),
                    format!("scene '{}' not found", scene_ref.trim()),
                )
            })?;

        let offset = offset_raw.trim().to_ascii_lowercase();
        if offset == "start" {
            scene.start_time
        } else if offset == "end" {
            scene.start_time + scene.duration
        } else {
            let local = parse_simple_offset(&offset, resolved.fps.max(1), Some(scene.duration))
                .map_err(|msg| LiveCoreError::InvalidTimeSelector(raw.to_string(), msg))?;
            scene.start_time + local
        }
    } else {
        parse_simple_offset(trimmed, resolved.fps.max(1), Some(resolved.total_duration))
            .map_err(|msg| LiveCoreError::InvalidTimeSelector(raw.to_string(), msg))?
    };

    Ok(seconds.clamp(0.0, resolved.total_duration.max(0.0)))
}

fn parse_simple_offset(raw: &str, fps: u32, basis: Option<f64>) -> Result<f64, String> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(pct_str) = s.strip_suffix('%') {
        let base = basis.ok_or_else(|| "percentage requires duration".to_string())?;
        let pct: f64 = pct_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid percentage '{}'", raw))?;
        return Ok((pct / 100.0) * base);
    }
    if let Some(ms_str) = s.strip_suffix("ms") {
        let ms: f64 = ms_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid ms '{}'", raw))?;
        return Ok(ms / 1000.0);
    }
    if let Some(f_str) = s.strip_suffix('f').or_else(|| s.strip_prefix('f')) {
        let f: f64 = f_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid frame '{}'", raw))?;
        return Ok(f / fps as f64);
    }
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() == 2 {
            let mins: f64 = parts[0].parse().map_err(|_| "invalid mm:ss".to_string())?;
            let secs: f64 = parts[1].parse().map_err(|_| "invalid mm:ss".to_string())?;
            return Ok(mins * 60.0 + secs);
        }
        if parts.len() == 3 {
            let hours: f64 = parts[0].parse().map_err(|_| "invalid hh:mm:ss".to_string())?;
            let mins: f64 = parts[1].parse().map_err(|_| "invalid hh:mm:ss".to_string())?;
            let secs: f64 = parts[2].parse().map_err(|_| "invalid hh:mm:ss".to_string())?;
            return Ok(hours * 3600.0 + mins * 60.0 + secs);
        }
    }
    let sec_str = s.strip_suffix('s').unwrap_or(&s);
    sec_str
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("invalid time '{}'", raw))
}
