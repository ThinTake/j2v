use std::path::{Path, PathBuf};
use std::time::Instant;

use j2v_audio::{ensure_word_timings, AlignOverrides, AudioCache, TtsManager};
use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::types::ResolvedProject;
use j2v_types::{Project, TtsConfig};
use serde::{Deserialize, Serialize};

use crate::audio::AudioPlayer;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSessionOptions {
    #[serde(default)]
    pub tts: Option<TtsConfig>,
    #[serde(default)]
    pub override_project_config: bool,
    #[serde(default)]
    pub align_mode: Option<String>,
}

fn merge_tts_override(target: &mut TtsConfig, source: &TtsConfig) {
    if let Some(ref svc) = source.default_service {
        target.default_service = Some(svc.clone());
    }
    for (k, v) in &source.languages {
        target.languages.insert(k.clone(), v.clone());
    }
    if let Some(ref src_sarvam) = source.sarvam {
        let s = target.sarvam.get_or_insert_with(Default::default);
        if let Some(ref val) = src_sarvam.api_key {
            s.api_key = Some(val.clone());
        }
        if let Some(ref val) = src_sarvam.base_url {
            s.base_url = Some(val.clone());
        }
        if let Some(ref val) = src_sarvam.model {
            s.model = Some(val.clone());
        }
        if let Some(ref val) = src_sarvam.speaker {
            s.speaker = Some(val.clone());
        }
        if let Some(val) = src_sarvam.pace {
            s.pace = Some(val);
        }
        if let Some(ref val) = src_sarvam.output_audio_codec {
            s.output_audio_codec = Some(val.clone());
        }
        if let Some(val) = src_sarvam.timeout {
            s.timeout = Some(val);
        }
    }
    if let Some(ref src_st) = source.supertonic {
        let st = target.supertonic.get_or_insert_with(Default::default);
        if let Some(ref val) = src_st.endpoint {
            st.endpoint = Some(val.clone());
        }
        if let Some(val) = src_st.timeout {
            st.timeout = Some(val);
        }
    }
    if let Some(ref cd) = source.cache_dir {
        target.cache_dir = Some(cd.clone());
    }
    if source.no_cache {
        target.no_cache = true;
    }
    if let Some(ref src_align) = source.align {
        let al = target.align.get_or_insert_with(Default::default);
        if let Some(ref val) = src_align.mode {
            al.mode = Some(val.clone());
        }
        if let Some(ref val) = src_align.provider {
            al.provider = Some(val.clone());
        }
        if let Some(ref val) = src_align.endpoint {
            al.endpoint = Some(val.clone());
        }
        if let Some(ref val) = src_align.api_key {
            al.api_key = Some(val.clone());
        }
        if let Some(val) = src_align.timeout_secs {
            al.timeout_secs = Some(val);
        }
    }
}

fn fill_tts_defaults(target: &mut TtsConfig, defaults: &TtsConfig) {
    if target.default_service.is_none() {
        target.default_service = defaults.default_service.clone();
    }
    for (k, v) in &defaults.languages {
        target.languages.entry(k.clone()).or_insert_with(|| v.clone());
    }
    if let Some(ref def_sarvam) = defaults.sarvam {
        let s = target.sarvam.get_or_insert_with(Default::default);
        if s.api_key.is_none() { s.api_key = def_sarvam.api_key.clone(); }
        if s.base_url.is_none() { s.base_url = def_sarvam.base_url.clone(); }
        if s.model.is_none() { s.model = def_sarvam.model.clone(); }
        if s.speaker.is_none() { s.speaker = def_sarvam.speaker.clone(); }
        if s.pace.is_none() { s.pace = def_sarvam.pace; }
        if s.output_audio_codec.is_none() { s.output_audio_codec = def_sarvam.output_audio_codec.clone(); }
        if s.timeout.is_none() { s.timeout = def_sarvam.timeout; }
    }
    if let Some(ref def_st) = defaults.supertonic {
        let st = target.supertonic.get_or_insert_with(Default::default);
        if st.endpoint.is_none() { st.endpoint = def_st.endpoint.clone(); }
        if st.timeout.is_none() { st.timeout = def_st.timeout; }
    }
    if target.cache_dir.is_none() {
        target.cache_dir = defaults.cache_dir.clone();
    }
    if let Some(ref def_align) = defaults.align {
        let al = target.align.get_or_insert_with(Default::default);
        if al.mode.is_none() { al.mode = def_align.mode.clone(); }
        if al.provider.is_none() { al.provider = def_align.provider.clone(); }
        if al.endpoint.is_none() { al.endpoint = def_align.endpoint.clone(); }
        if al.api_key.is_none() { al.api_key = def_align.api_key.clone(); }
        if al.timeout_secs.is_none() { al.timeout_secs = def_align.timeout_secs; }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneMetadata {
    pub id: String,
    pub index: usize,
    pub start_time: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMetadata {
    pub project_path: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: f64,
    pub total_frames: u64,
    pub scenes: Vec<SceneMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameInfo {
    pub current_time: f64,
    pub frame_number: u64,
    pub primary_scene_index: Option<usize>,
    pub primary_scene_id: Option<String>,
    pub primary_scene_local_time: Option<f64>,
    pub is_in_transition: bool,
}

pub struct EditorSession {
    pub project_path: PathBuf,
    pub project: Project,
    pub resolved: ResolvedProject,
    pub font_registry: FontRegistry,
    pub image_cache: ImageCache,
    pub video_cache: VideoCache,
    pub lottie_cache: LottieCache,
    pub svg_cache: SvgCache,
    pub qr_cache: QrMatrixCache,
    pub audio_cache: AudioCache,
    pub math_cache: MathCache,
    pub render_context: RenderContext,
    pub audio_player: AudioPlayer,
    pub render_scale: f32,
    pub current_time: f64,
}

impl EditorSession {
    pub fn open(project_path: &Path) -> Result<Self, String> {
        Self::open_with_progress_and_options(project_path, None, &|_, _| {})
    }

    pub fn open_with_progress(
        project_path: &Path,
        on_progress: &dyn Fn(u32, f32),
    ) -> Result<Self, String> {
        Self::open_with_progress_and_options(project_path, None, on_progress)
    }

    pub fn open_with_progress_and_options(
        project_path: &Path,
        options: Option<&EditorSessionOptions>,
        on_progress: &dyn Fn(u32, f32),
    ) -> Result<Self, String> {
        let path = project_path.to_path_buf();
        if !path.exists() {
            return Err(format!("Project file not found: {:?}", path));
        }

        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let mut align = AlignOverrides::from_env();

        on_progress(0, 0.1);
        // 1. Load project and expand templates
        let (mut project, _template_stats) = j2v_template::load_project_with_templates(&path)
            .map_err(|e| format!("Template expansion error: {}", e))?;

        // 1b. Apply service & TTS options/overrides
        if let Some(opts) = options {
            if let Some(ref custom_tts) = opts.tts {
                if opts.override_project_config {
                    if let Some(ref mut p_tts) = project.tts {
                        merge_tts_override(p_tts, custom_tts);
                    } else if project.meta.tts.is_none() {
                        project.tts = Some(custom_tts.clone());
                    }
                    if let Some(ref mut m_tts) = project.meta.tts {
                        merge_tts_override(m_tts, custom_tts);
                    }
                } else {
                    if let Some(ref mut p_tts) = project.tts {
                        fill_tts_defaults(p_tts, custom_tts);
                    } else if let Some(ref mut m_tts) = project.meta.tts {
                        fill_tts_defaults(m_tts, custom_tts);
                    } else {
                        project.tts = Some(custom_tts.clone());
                    }
                }

                if let Some(ref al) = custom_tts.align {
                    if opts.override_project_config || align.endpoint.is_none() {
                        if let Some(ref ep) = al.endpoint {
                            if !ep.trim().is_empty() {
                                align.endpoint = Some(ep.clone());
                            }
                        }
                    }
                    if opts.override_project_config || align.mode.is_none() {
                        if let Some(ref m) = al.mode {
                            if !m.trim().is_empty() {
                                align.mode = Some(m.clone());
                            }
                        }
                    }
                }
            }

            if let Some(ref mode) = opts.align_mode {
                if !mode.trim().is_empty() {
                    align.mode = Some(mode.clone());
                }
            }
        }

        // Auto-detect local Docker aligner on 127.0.0.1:7799 if still not set
        if align.endpoint.is_none() {
            if let Ok(stream) = std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], 7799)),
                std::time::Duration::from_millis(50),
            ) {
                drop(stream);
                align.endpoint = Some("http://127.0.0.1:7799/align".to_string());
            }
        }

        on_progress(1, 0.2);
        // 2. Apply stylesheets to typed tree
        let _ = j2v_css::apply_project_stylesheets(&mut project);

        on_progress(2, 0.35);
        // 3. Inject warm TTS durations and ensure word timings
        let tts = TtsManager::with_config(&project, base_dir, align.config_path.as_deref());
        tts.inject_cached_durations(&mut project);
        let _ = tts.synthesize_project(&mut project);
        if let Err(e) = ensure_word_timings(&mut project, base_dir, &align) {
            eprintln!(
                "[j2v-editor-core] Warning: Word alignment failed ({}); falling back to estimated word timings for studio preview.",
                e
            );
            let mut fallback_align = align.clone();
            fallback_align.mode = Some("estimate".to_string());
            let _ = ensure_word_timings(&mut project, base_dir, &fallback_align);
        }

        on_progress(3, 0.55);
        // 4. Resolve timeline DAG
        let mut resolved = j2v_timeline::resolve_project(&project)
            .map_err(|e| format!("Timeline resolution error: {}", e))?;

        on_progress(4, 0.7);
        // 5. Pre-bake dynamic frame scripts
        let audio_cache = AudioCache::with_base_dir(base_dir);
        let _ = j2v_template::bake_resolved_project(&mut resolved, &audio_cache);

        on_progress(5, 0.82);
        // 6. Initialize font registry
        let mut font_reg = FontRegistry::new();
        font_reg.load_project_fonts(&project, base_dir);

        // 7. Initialize asset caches
        let image_cache = ImageCache::with_base_dir(base_dir);
        let video_cache = VideoCache::with_base_dir(base_dir);
        let lottie_cache = LottieCache::with_base_dir(base_dir);
        let svg_cache = SvgCache::with_base_dir(base_dir);
        let qr_cache = QrMatrixCache::new();
        let math_cache = MathCache::new();

        // 8. Allocate Skia RenderContext
        let render_context = RenderContext::new(resolved.width as i32, resolved.height as i32)
            .map_err(|e| format!("RenderContext allocation failed: {}", e))?;

        on_progress(6, 0.92);
        // 9. Build master audio mix and initialize AudioPlayer
        let audio_segments = j2v_audio::collect_audio_segments(&project, &resolved);
        let audio_player = AudioPlayer::new(&audio_segments, &audio_cache, resolved.total_duration);
        on_progress(7, 1.0);

        Ok(Self {
            project_path: path,
            project,
            resolved,
            font_registry: font_reg,
            image_cache,
            video_cache,
            lottie_cache,
            svg_cache,
            qr_cache,
            audio_cache,
            math_cache,
            render_context,
            audio_player,
            render_scale: 1.0,
            current_time: 0.0,
        })
    }

    pub fn get_metadata(&self) -> ProjectMetadata {
        let fps = self.resolved.fps as f64;
        let duration = self.resolved.total_duration;
        let total_frames = (duration * fps).ceil() as u64;

        let scenes = self
            .resolved
            .scenes
            .iter()
            .enumerate()
            .map(|(i, s)| SceneMetadata {
                id: s.id.clone(),
                index: i,
                start_time: s.start_time,
                duration: s.duration,
            })
            .collect();

        ProjectMetadata {
            project_path: self.project_path.to_string_lossy().to_string(),
            width: self.resolved.width,
            height: self.resolved.height,
            fps,
            duration,
            total_frames,
            scenes,
        }
    }

    pub fn seek(&mut self, time: f64) -> FrameInfo {
        let duration = self.resolved.total_duration;
        self.current_time = time.clamp(0.0, duration);
        self.get_frame_info(self.current_time)
    }

    pub fn get_frame_info(&self, time: f64) -> FrameInfo {
        let clamped = time.clamp(0.0, self.resolved.total_duration);
        let frame_state = self.resolved.get_frame_state(clamped);
        let fps = self.resolved.fps as f64;
        let frame_number = (clamped * fps).floor() as u64;

        let (primary_scene_index, primary_scene_id, primary_scene_local_time) =
            if let Some(first_active) = frame_state.active_scenes.first() {
                let id = first_active.scene.id.clone();
                let idx = self.resolved.scenes.iter().position(|s| s.id == id);
                (idx, Some(id), Some(first_active.local_time))
            } else {
                (None, None, None)
            };

        FrameInfo {
            current_time: clamped,
            frame_number,
            primary_scene_index,
            primary_scene_id,
            primary_scene_local_time,
            is_in_transition: frame_state.overlap.is_some(),
        }
    }

    pub fn set_render_scale(&mut self, scale: f32) {
        self.render_scale = scale.clamp(0.1, 1.0);
    }

    pub fn get_render_scale(&self) -> f32 {
        self.render_scale
    }

    pub fn get_render_dimensions(&self) -> (u32, u32) {
        let w = ((self.resolved.width as f32 * self.render_scale).round() as u32).max(1);
        let h = ((self.resolved.height as f32 * self.render_scale).round() as u32).max(1);
        (w, h)
    }

    pub fn render_frame_rgba(&mut self, time: f64, buffer: &mut [u8]) -> Result<f64, String> {
        let (target_w, target_h) = self.get_render_dimensions();
        let target_len = (target_w * target_h * 4) as usize;
        if buffer.len() < target_len {
            return Err(format!(
                "Buffer too small: expected {} bytes, got {}",
                target_len,
                buffer.len()
            ));
        }

        let start = Instant::now();
        let target_time = time.clamp(0.0, self.resolved.total_duration);
        self.current_time = target_time;

        render_project_frame(
            &self.resolved,
            target_time,
            &mut self.render_context,
            &self.font_registry,
            &self.image_cache,
            &self.video_cache,
            &self.lottie_cache,
            &self.svg_cache,
            &self.qr_cache,
            &self.audio_cache,
            &self.math_cache,
        );

        self.render_context
            .extract_pixels_premul_scaled(&mut buffer[..target_len], target_w as i32, target_h as i32)
            .map_err(|e| format!("Pixel extraction failed: {}", e))?;

        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        Ok(elapsed_ms)
    }

    pub fn audio_play(&mut self, start_sec: f64) {
        self.audio_player.play(start_sec);
    }

    pub fn audio_pause(&mut self) {
        self.audio_player.pause();
    }

    pub fn audio_seek(&mut self, sec: f64) {
        self.audio_player.seek(sec);
    }

    pub fn audio_set_volume(&mut self, volume: f32) {
        self.audio_player.set_volume(volume);
    }

    pub fn audio_get_volume(&self) -> f32 {
        self.audio_player.get_volume()
    }

    pub fn audio_has_audio(&self) -> bool {
        self.audio_player.has_audio()
    }
}
