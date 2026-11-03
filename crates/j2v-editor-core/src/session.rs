use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use j2v_audio::{ensure_word_timings, AlignOverrides, AudioCache, TtsManager};
use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::{Project, TtsConfig, WordTiming};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeBoundsInfo {
    pub node_id: String,
    pub tag: String,
    pub scene_id: String,
    #[serde(default)]
    pub json_pointer: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub is_container: bool,
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineNodeInfo {
    pub id: String,
    pub tag: String,
    pub scene_id: String,
    #[serde(default)]
    pub json_pointer: String,
    pub start: f64,
    pub end: f64,
    pub global_start: f64,
    pub global_end: f64,
    pub depth: usize,
    pub is_container: bool,
    pub has_audio: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<WordTiming>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_by: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_expr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_expr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_target: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<TimelineNodeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineSceneInfo {
    pub id: String,
    pub index: usize,
    pub start_time: f64,
    pub duration: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_duration: Option<f64>,
    pub nodes: Vec<TimelineNodeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTimelineData {
    pub scenes: Vec<TimelineSceneInfo>,
    pub total_duration: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub waveform: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputedNodeDetails {
    pub node_id: String,
    pub tag: String,
    pub scene_id: String,
    #[serde(default)]
    pub json_pointer: String,
    pub active_interval: (f64, f64),
    pub computed_x: f32,
    pub computed_y: f32,
    pub computed_width: f32,
    pub computed_height: f32,
    pub margin: (f32, f32, f32, f32), // top, right, bottom, left
    pub padding: (f32, f32, f32, f32), // top, right, bottom, left
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex_direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_items: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_out: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attrs: HashMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAssetInfo {
    pub name: String,
    pub relative_path: String,
    pub absolute_path: String,
    pub asset_type: String, // "image", "audio", "video", "font", "lottie", "other"
    pub size_bytes: u64,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTemplateInfo {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
}

fn lp_to_f32(val: &j2v_types::values::LengthPercentage) -> f32 {
    match val {
        j2v_types::values::LengthPercentage::Points(p) => *p,
        j2v_types::values::LengthPercentage::Percent(p) => *p * 100.0,
        _ => 0.0,
    }
}

fn lp_auto_to_f32(val: &j2v_types::values::LengthPercentageAuto) -> f32 {
    match val {
        j2v_types::values::LengthPercentageAuto::Points(p) => *p,
        j2v_types::values::LengthPercentageAuto::Percent(p) => *p * 100.0,
        _ => 0.0,
    }
}

fn color_to_string(c: j2v_types::values::Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    if c.a >= 0.999 {
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    } else {
        format!("rgba({}, {}, {}, {:.2})", r, g, b, c.a)
    }
}

fn convert_resolved_node(
    node: &ResolvedNode,
    scene_id: &str,
    scene_start: f64,
    depth: usize,
    json_pointer: &str,
) -> TimelineNodeInfo {
    let _key = j2v_render::layout_bridge::get_node_key(node);
    let id = node.id.clone().unwrap_or_else(|| {
        json_pointer.trim_start_matches('/').replace('/', "_")
    });
    let is_container = !node.children.is_empty()
        || matches!(
            node.tag.as_str(),
            "container" | "card" | "box" | "flex" | "div" | "grid" | "section"
        );
    let has_audio = matches!(node.tag.as_str(), "audio" | "narrator");

    let children = node
        .children
        .iter()
        .enumerate()
        .map(|(c_idx, c)| {
            let child_pointer = format!("{}/children/{}", json_pointer, c_idx);
            convert_resolved_node(c, scene_id, scene_start, depth + 1, &child_pointer)
        })
        .collect();

    let until_target = if let Some(dur) = &node.node.duration {
        if dur.starts_with("until:") {
            let after_until = dur.trim_start_matches("until:").trim();
            after_until
                .split(['@', '|'])
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        }
    } else {
        None
    };

    TimelineNodeInfo {
        id,
        tag: node.tag.clone(),
        scene_id: scene_id.to_string(),
        json_pointer: json_pointer.to_string(),
        start: node.resolved_start,
        end: node.resolved_end,
        global_start: scene_start + node.resolved_start,
        global_end: scene_start + node.resolved_end,
        depth,
        is_container,
        has_audio,
        words: node.node.words.clone(),
        content: node.node.content.clone(),
        trigger_by: node.node.trigger_by.as_ref().map(|t| t.to_vec()),
        duration_expr: node.node.duration.clone(),
        start_expr: node.node.start.clone(),
        until_target,
        children,
    }
}

pub struct EditorSession {
    pub project_path: PathBuf,
    pub project: Project,
    pub project_value: serde_json::Value,
    pub history: crate::patch::UndoRedoHistory,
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
        let project_value = serde_json::to_value(&project)
            .map_err(|e| format!("Failed to serialize project AST to Value: {}", e))?;
        on_progress(7, 1.0);

        Ok(Self {
            project_path: path,
            project,
            project_value,
            history: crate::patch::UndoRedoHistory::default(),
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

    pub fn audio_scrub(&mut self, sec: f64) {
        self.audio_player.scrub(sec);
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

    pub fn get_timeline_data(&self) -> ProjectTimelineData {
        let scenes = self
            .resolved
            .scenes
            .iter()
            .enumerate()
            .map(|(s_idx, s)| {
                let nodes = s
                    .nodes
                    .iter()
                    .enumerate()
                    .map(|(n_idx, n)| {
                        let base_pointer = format!("/scenes/{}/nodes/{}", s_idx, n_idx);
                        convert_resolved_node(n, &s.id, s.start_time, 0, &base_pointer)
                    })
                    .collect();
                let (transition_kind, transition_duration) = s
                    .transition
                    .as_ref()
                    .map(|t| (Some(format!("{:?}", t.preset)), Some(t.duration)))
                    .unwrap_or((None, None));

                TimelineSceneInfo {
                    id: s.id.clone(),
                    index: s_idx,
                    start_time: s.start_time,
                    duration: s.duration,
                    background: s.background.clone(),
                    transition_kind,
                    transition_duration,
                    nodes,
                }
            })
            .collect();

        ProjectTimelineData {
            scenes,
            total_duration: self.resolved.total_duration,
            fps: self.resolved.fps as f64,
            width: self.resolved.width,
            height: self.resolved.height,
            waveform: self.audio_player.get_waveform_peaks().to_vec(),
        }
    }

    pub fn get_visible_node_bounds(&self, time: f64) -> Vec<NodeBoundsInfo> {
        let frame_state = self.resolved.get_frame_state(time);
        let mut results = Vec::new();

        for active_scene in &frame_state.active_scenes {
            let scene = &active_scene.scene;
            let scene_local_time = active_scene.local_time;
            let scene_nodes: Vec<&ResolvedNode> = scene.nodes.iter().collect();
            let s_idx = self.resolved.scenes.iter().position(|s| s.id == scene.id).unwrap_or(0);

            let layout = self.render_context.layout_cache.get_or_compute_at(
                &scene.id,
                &scene_nodes,
                self.resolved.width as f32,
                self.resolved.height as f32,
                &self.font_registry,
                scene_local_time,
                self.resolved.fps,
            );

            fn collect_bounds(
                node: &ResolvedNode,
                scene_id: &str,
                scene_local_time: f64,
                depth: usize,
                json_pointer: &str,
                layout: &j2v_render::layout_bridge::ComputedSceneLayout,
                out: &mut Vec<NodeBoundsInfo>,
            ) {
                let key = j2v_render::layout_bridge::get_node_key(node);
                let id = node.id.clone().unwrap_or_else(|| {
                    json_pointer.trim_start_matches('/').replace('/', "_")
                });

                let is_active = scene_local_time >= node.resolved_start
                    && scene_local_time <= node.resolved_end;

                if is_active {
                    if let Some(rect) = layout
                        .abs_node_bounds
                        .get(&key)
                        .or_else(|| layout.abs_node_bounds.get(&id))
                    {
                        out.push(NodeBoundsInfo {
                            node_id: id,
                            tag: node.tag.clone(),
                            scene_id: scene_id.to_string(),
                            json_pointer: json_pointer.to_string(),
                            x: rect.x0 as f32,
                            y: rect.y0 as f32,
                            width: rect.width() as f32,
                            height: rect.height() as f32,
                            is_container: !node.children.is_empty()
                                || matches!(
                                    node.tag.as_str(),
                                    "container"
                                        | "card"
                                        | "box"
                                        | "flex"
                                        | "div"
                                        | "grid"
                                        | "section"
                                ),
                            depth,
                        });
                    }
                }

                for (c_idx, child) in node.children.iter().enumerate() {
                    let child_pointer = format!("{}/children/{}", json_pointer, c_idx);
                    collect_bounds(child, scene_id, scene_local_time, depth + 1, &child_pointer, layout, out);
                }
            }

            for (n_idx, node) in scene.nodes.iter().enumerate() {
                let node_pointer = format!("/scenes/{}/nodes/{}", s_idx, n_idx);
                collect_bounds(node, &scene.id, scene_local_time, 0, &node_pointer, &layout, &mut results);
            }
        }

        results
    }

    pub fn hit_test(&self, time: f64, x: f32, y: f32) -> Option<String> {
        let bounds = self.get_visible_node_bounds(time);
        for b in bounds.iter().rev() {
            if x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height {
                return Some(b.node_id.clone());
            }
        }
        None
    }

    pub fn get_node_details(&self, node_id: &str, time: f64) -> Option<ComputedNodeDetails> {
        for (s_idx, scene) in self.resolved.scenes.iter().enumerate() {
            fn find_node<'a>(
                node: &'a ResolvedNode,
                target_id: &str,
                current_pointer: &str,
            ) -> Option<(&'a ResolvedNode, String)> {
                let key = j2v_render::layout_bridge::get_node_key(node);
                let fallback_id = current_pointer.trim_start_matches('/').replace('/', "_");
                let id = node.id.as_deref().unwrap_or(&fallback_id);
                if id == target_id || key == target_id || fallback_id == target_id || current_pointer == target_id {
                    return Some((node, current_pointer.to_string()));
                }
                for (c_idx, child) in node.children.iter().enumerate() {
                    let child_pointer = format!("{}/children/{}", current_pointer, c_idx);
                    if let Some(found) = find_node(child, target_id, &child_pointer) {
                        return Some(found);
                    }
                }
                None
            }

            for (n_idx, root_node) in scene.nodes.iter().enumerate() {
                let root_pointer = format!("/scenes/{}/nodes/{}", s_idx, n_idx);
                if let Some((target, json_pointer)) = find_node(root_node, node_id, &root_pointer) {
                    let scene_local_time = (time - scene.start_time).clamp(0.0, scene.duration);
                    let scene_nodes: Vec<&ResolvedNode> = scene.nodes.iter().collect();
                    let layout = self.render_context.layout_cache.get_or_compute_at(
                        &scene.id,
                        &scene_nodes,
                        self.resolved.width as f32,
                        self.resolved.height as f32,
                        &self.font_registry,
                        scene_local_time,
                        self.resolved.fps,
                    );

                    let key = j2v_render::layout_bridge::get_node_key(target);
                    let rect = layout
                        .abs_node_bounds
                        .get(&key)
                        .or_else(|| layout.abs_node_bounds.get(node_id));

                    let (x, y, w, h) = if let Some(r) = rect {
                        (r.x0 as f32, r.y0 as f32, r.width() as f32, r.height() as f32)
                    } else {
                        (0.0, 0.0, 0.0, 0.0)
                    };

                    let style = target.node.style.as_ref();

                    let mut margin = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    let mut padding = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

                    if let Some(s) = style {
                        if let Some(ref m) = s.margin {
                            let v = lp_auto_to_f32(m);
                            margin = (v, v, v, v);
                        }
                        if let Some(ref val) = s.margin_top { margin.0 = lp_auto_to_f32(val); }
                        if let Some(ref val) = s.margin_right { margin.1 = lp_auto_to_f32(val); }
                        if let Some(ref val) = s.margin_bottom { margin.2 = lp_auto_to_f32(val); }
                        if let Some(ref val) = s.margin_left { margin.3 = lp_auto_to_f32(val); }

                        if let Some(ref p) = s.padding {
                            padding = (
                                lp_to_f32(&p.top),
                                lp_to_f32(&p.right),
                                lp_to_f32(&p.bottom),
                                lp_to_f32(&p.left),
                            );
                        }
                        if let Some(ref val) = s.padding_top { padding.0 = lp_to_f32(val); }
                        if let Some(ref val) = s.padding_right { padding.1 = lp_to_f32(val); }
                        if let Some(ref val) = s.padding_bottom { padding.2 = lp_to_f32(val); }
                        if let Some(ref val) = s.padding_left { padding.3 = lp_to_f32(val); }
                    }

                    let font_family = style.and_then(|s| s.font_family.clone());
                    let font_size = style.and_then(|s| s.font_size.map(|v| match v {
                        j2v_types::values::LengthPercentage::Points(pt) => pt,
                        j2v_types::values::LengthPercentage::Percent(pct) => pct * 16.0,
                        _ => 16.0,
                    }));
                    let font_weight = style.and_then(|s| s.font_weight.map(|w| w.to_u16()));
                    let text_color = style.and_then(|s| s.color.map(color_to_string));
                    let background = style.and_then(|s| {
                        s.background.clone().or_else(|| s.background_color.map(color_to_string))
                    });
                    let border_radius = style.and_then(|s| s.border_radius.map(|v| match v {
                        j2v_types::values::LengthPercentage::Points(pt) => pt,
                        _ => 0.0,
                    }));
                    let opacity = style.and_then(|s| s.opacity);
                    let display = style.and_then(|s| s.display.map(|d| format!("{:?}", d)));
                    let flex_direction = style.and_then(|s| s.flex_direction.map(|d| format!("{:?}", d)));
                    let justify_content = style.and_then(|s| s.justify_content.map(|d| format!("{:?}", d)));
                    let align_items = style.and_then(|s| s.align_items.map(|d| format!("{:?}", d)));
                    let animation_in = target.node.animation_in.as_ref().map(|a| format!("{:?}", a.preset));
                    let animation_out = target.node.animation_out.as_ref().map(|a| format!("{:?}", a.preset));

                    return Some(ComputedNodeDetails {
                        node_id: node_id.to_string(),
                        tag: target.tag.clone(),
                        scene_id: scene.id.clone(),
                        json_pointer,
                        active_interval: (scene.start_time + target.resolved_start, scene.start_time + target.resolved_end),
                        computed_x: x,
                        computed_y: y,
                        computed_width: w,
                        computed_height: h,
                        margin,
                        padding,
                        font_family,
                        font_size,
                        font_weight,
                        text_color,
                        background,
                        border_radius,
                        opacity,
                        display,
                        flex_direction,
                        justify_content,
                        align_items,
                        animation_in,
                        animation_out,
                        attrs: target.node.attrs.clone(),
                        content: target.node.content.clone(),
                    });
                }
            }
        }
        None
    }

    pub fn apply_patch(&mut self, patch_json: &str, description: &str) -> Result<(), String> {
        let raw_patch: json_patch::Patch = serde_json::from_str(patch_json)
            .map_err(|e| format!("Invalid RFC 6902 patch JSON: {}", e))?;

        let old_value = self.project_value.clone();
        let effective_patch = crate::patch::ensure_parent_paths_exist(&mut self.project_value, &raw_patch);

        json_patch::patch(&mut self.project_value, &effective_patch)
            .map_err(|e| {
                self.project_value = old_value.clone();
                format!("Patch application failed: {}", e)
            })?;

        let updated_project: Project = serde_json::from_value(self.project_value.clone())
            .map_err(|e| {
                self.project_value = old_value.clone();
                format!("Project validation failed after patch: {}", e)
            })?;

        let inverse_patch = json_patch::diff(&self.project_value, &old_value);

        let mut resolved = j2v_timeline::resolve_project(&updated_project)
            .map_err(|e| {
                self.project_value = old_value.clone();
                format!("Timeline re-resolution failed after patch: {}", e)
            })?;

        let _ = j2v_template::bake_resolved_project(&mut resolved, &self.audio_cache);
        self.render_context.layout_cache.clear();
        self.project = updated_project;
        self.resolved = resolved;

        self.history.push(crate::patch::HistoryItem {
            description: description.to_string(),
            forward_patch: effective_patch,
            inverse_patch,
        });

        Ok(())
    }

    pub fn undo(&mut self) -> Result<bool, String> {
        let item = match self.history.undo_stack.pop() {
            Some(item) => item,
            None => return Ok(false),
        };

        let old_value = self.project_value.clone();
        if let Err(e) = json_patch::patch(&mut self.project_value, &item.inverse_patch) {
            self.project_value = old_value;
            self.history.undo_stack.push(item);
            return Err(format!("Undo failed to apply inverse patch: {}", e));
        }

        let updated_project: Project = match serde_json::from_value(self.project_value.clone()) {
            Ok(p) => p,
            Err(e) => {
                self.project_value = old_value;
                self.history.undo_stack.push(item);
                return Err(format!("Undo project validation failed: {}", e));
            }
        };

        let mut resolved = match j2v_timeline::resolve_project(&updated_project) {
            Ok(r) => r,
            Err(e) => {
                self.project_value = old_value;
                self.history.undo_stack.push(item);
                return Err(format!("Undo timeline resolution failed: {}", e));
            }
        };

        let _ = j2v_template::bake_resolved_project(&mut resolved, &self.audio_cache);
        self.render_context.layout_cache.clear();
        self.project = updated_project;
        self.resolved = resolved;

        self.history.redo_stack.push(item);
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool, String> {
        let item = match self.history.redo_stack.pop() {
            Some(item) => item,
            None => return Ok(false),
        };

        let old_value = self.project_value.clone();
        if let Err(e) = json_patch::patch(&mut self.project_value, &item.forward_patch) {
            self.project_value = old_value;
            self.history.redo_stack.push(item);
            return Err(format!("Redo failed to apply forward patch: {}", e));
        }

        let updated_project: Project = match serde_json::from_value(self.project_value.clone()) {
            Ok(p) => p,
            Err(e) => {
                self.project_value = old_value;
                self.history.redo_stack.push(item);
                return Err(format!("Redo project validation failed: {}", e));
            }
        };

        let mut resolved = match j2v_timeline::resolve_project(&updated_project) {
            Ok(r) => r,
            Err(e) => {
                self.project_value = old_value;
                self.history.redo_stack.push(item);
                return Err(format!("Redo timeline resolution failed: {}", e));
            }
        };

        let _ = j2v_template::bake_resolved_project(&mut resolved, &self.audio_cache);
        self.render_context.layout_cache.clear();
        self.project = updated_project;
        self.resolved = resolved;

        self.history.undo_stack.push(item);
        Ok(true)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn get_undo_description(&self) -> Option<String> {
        self.history.undo_description().map(str::to_string)
    }

    pub fn get_redo_description(&self) -> Option<String> {
        self.history.redo_description().map(str::to_string)
    }

    pub fn get_node_json_pointer(&self, node_id: &str) -> Option<String> {
        crate::patch::find_node_json_pointer(&self.project_value, node_id)
    }

    pub fn split_node(
        &mut self,
        node_id_or_pointer: &str,
        split_time: f64,
        is_global: bool,
    ) -> Result<(), String> {
        let pointer = if node_id_or_pointer.starts_with('/') {
            node_id_or_pointer.to_string()
        } else {
            self.get_node_json_pointer(node_id_or_pointer)
                .ok_or_else(|| format!("Node not found: {}", node_id_or_pointer))?
        };

        let node_val = self
            .project_value
            .pointer(&pointer)
            .ok_or_else(|| format!("Target pointer not found in project: {}", pointer))?
            .clone();

        let last_slash = pointer
            .rfind('/')
            .ok_or_else(|| "Invalid pointer: root cannot be split".to_string())?;
        let (parent_path, index_str) = pointer.split_at(last_slash);
        let index: usize = index_str[1..]
            .parse()
            .map_err(|_| "Target pointer does not point to an array element".to_string())?;

        // Determine scene start offset and find resolved timing
        let mut target_resolved: Option<(f64, f64, String, f64)> = None;
        for (s_idx, s) in self.resolved.scenes.iter().enumerate() {
            fn find_res(
                n: &j2v_timeline::types::ResolvedNode,
                ptr: &str,
                cur_ptr: &str,
                scene_start: f64,
            ) -> Option<(f64, f64, String, f64)> {
                let id = n.id.clone().unwrap_or_default();
                if cur_ptr == ptr {
                    return Some((n.resolved_start, n.resolved_end, id, scene_start));
                }
                for (c_idx, c) in n.children.iter().enumerate() {
                    let child_ptr = format!("{}/children/{}", cur_ptr, c_idx);
                    if let Some(found) = find_res(c, ptr, &child_ptr, scene_start) {
                        return Some(found);
                    }
                }
                None
            }
            for (n_idx, n) in s.nodes.iter().enumerate() {
                let base_ptr = format!("/scenes/{}/nodes/{}", s_idx, n_idx);
                if let Some(found) = find_res(n, &pointer, &base_ptr, s.start_time) {
                    target_resolved = Some(found);
                    break;
                }
            }
            if target_resolved.is_some() {
                break;
            }
        }

        let (res_start, res_end, orig_id, scene_start) = target_resolved
            .ok_or_else(|| format!("Target node timing not found for pointer {}", pointer))?;

        let split_time_scene = if is_global {
            split_time - scene_start
        } else {
            split_time
        };

        if split_time_scene <= res_start + 0.03 || split_time_scene >= res_end - 0.03 {
            return Err(format!(
                "Split time {:.2}s is outside or too close to node active interval ({:.2}s..{:.2}s)",
                split_time_scene, res_start, res_end
            ));
        }

        let part1_duration = split_time_scene - res_start;
        let part2_duration = res_end - split_time_scene;

        let mut part2_val = node_val.clone();
        if let Some(obj) = part2_val.as_object_mut() {
            let p2_id = if !orig_id.is_empty() {
                format!("{}_part2", orig_id)
            } else {
                format!("node_part2_{}", index + 1)
            };
            obj.insert("id".to_string(), serde_json::Value::String(p2_id));
            obj.insert(
                "start".to_string(),
                serde_json::Value::String(format!("{:.3}s", split_time_scene)),
            );
            obj.insert(
                "duration".to_string(),
                serde_json::Value::String(format!("{:.3}s", part2_duration)),
            );
            obj.remove("end");
            obj.remove("triggerBy");
            obj.remove("animationIn");
        }

        let insert_path = format!("{}/{}", parent_path, index + 1);
        let patch_ops = vec![
            serde_json::json!({
                "op": "add",
                "path": format!("{}/duration", pointer),
                "value": format!("{:.3}s", part1_duration)
            }),
            serde_json::json!({
                "op": "add",
                "path": insert_path,
                "value": part2_val
            }),
        ];

        let patch_json = serde_json::to_string(&patch_ops)
            .map_err(|e| format!("Failed to serialize split patch: {}", e))?;

        let desc = if !orig_id.is_empty() {
            format!("Split '{}' at {:.2}s", orig_id, split_time_scene)
        } else {
            format!("Split node at {:.2}s", split_time_scene)
        };

        self.apply_patch(&patch_json, &desc)
    }

    pub fn get_project_json(&self) -> String {
        serde_json::to_string_pretty(&self.project_value).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn save_project(&self) -> Result<(), String> {
        let json = self.get_project_json();
        std::fs::write(&self.project_path, json)
            .map_err(|e| format!("Failed to save project to {:?}: {}", self.project_path, e))
    }

    /// Scans the project directory (including `assets/`, `fonts/`, `images/`, `audio/`, `videos/`, `media/`)
    /// and classifies discovered media files for the editor asset browser.
    pub fn get_project_assets(&self) -> Vec<ProjectAssetInfo> {
        let mut assets = Vec::new();
        let project_dir = match self.project_path.parent() {
            Some(p) => p,
            None => return assets,
        };

        let scan_subdirs = ["assets", "fonts", "images", "audio", "videos", "media", "components"];
        let mut scanned_paths = std::collections::HashSet::new();

        fn classify_ext(ext: &str) -> &'static str {
            match ext.to_lowercase().as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "ico" => "image",
                "mp3" | "wav" | "aac" | "ogg" | "flac" | "m4a" | "opus" => "audio",
                "mp4" | "webm" | "mov" | "mkv" | "avi" => "video",
                "ttf" | "otf" | "woff" | "woff2" => "font",
                "lottie" => "lottie",
                "json" => "json",
                _ => "other",
            }
        }

        fn scan_dir_recursive(
            dir: &Path,
            project_dir: &Path,
            assets: &mut Vec<ProjectAssetInfo>,
            scanned: &mut std::collections::HashSet<PathBuf>,
        ) {
            if !dir.is_dir() {
                return;
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            if name.starts_with('.')
                                || name == "target"
                                || name == "build"
                                || name == "node_modules"
                            {
                                continue;
                            }
                        }
                        scan_dir_recursive(&path, project_dir, assets, scanned);
                    } else if path.is_file() {
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let kind = classify_ext(&ext);
                        if kind == "other" && ext != "rhai" {
                            continue;
                        }
                        if scanned.insert(path.clone()) {
                            let rel = path
                                .strip_prefix(project_dir)
                                .unwrap_or(&path)
                                .to_string_lossy()
                                .replace('\\', "/");
                            let name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string();
                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            assets.push(ProjectAssetInfo {
                                name,
                                relative_path: rel,
                                absolute_path: path.to_string_lossy().replace('\\', "/"),
                                asset_type: kind.to_string(),
                                size_bytes: size,
                                extension: ext,
                            });
                        }
                    }
                }
            }
        }

        // 1. Scan subdirectories
        for sub in scan_subdirs {
            let p = project_dir.join(sub);
            if p.exists() {
                scan_dir_recursive(&p, project_dir, &mut assets, &mut scanned_paths);
            }
        }

        // 2. Scan project root directory for media files
        if let Ok(entries) = std::fs::read_dir(project_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    let kind = classify_ext(&ext);
                    if matches!(kind, "image" | "audio" | "video" | "font") {
                        if scanned_paths.insert(path.clone()) {
                            let rel = path
                                .strip_prefix(project_dir)
                                .unwrap_or(&path)
                                .to_string_lossy()
                                .replace('\\', "/");
                            let name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string();
                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            assets.push(ProjectAssetInfo {
                                name,
                                relative_path: rel,
                                absolute_path: path.to_string_lossy().replace('\\', "/"),
                                asset_type: kind.to_string(),
                                size_bytes: size,
                                extension: ext,
                            });
                        }
                    }
                }
            }
        }

        assets.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        assets
    }

    /// Extracts all declared reusable component templates from `project_value["templates"]` and `project.templates`.
    pub fn get_project_templates(&self) -> Vec<ProjectTemplateInfo> {
        let mut list = Vec::new();

        // 1. Check raw project_value templates
        if let Some(templates_obj) = self.project_value.get("templates").and_then(|v| v.as_object()) {
            for (tag, val) in templates_obj {
                let mut params = Vec::new();
                let mut desc = None;
                let mut src = None;

                if let Some(s) = val.as_str() {
                    src = Some(s.to_string());
                } else if let Some(obj) = val.as_object() {
                    if let Some(s) = obj.get("src").and_then(|v| v.as_str()) {
                        src = Some(s.to_string());
                    }
                    if let Some(d) = obj.get("description").and_then(|v| v.as_str()) {
                        desc = Some(d.to_string());
                    }
                    if let Some(p_arr) = obj.get("params").and_then(|v| v.as_array()) {
                        for p in p_arr {
                            if let Some(p_str) = p.as_str() {
                                params.push(p_str.to_string());
                            }
                        }
                    }
                }

                list.push(ProjectTemplateInfo {
                    tag: tag.clone(),
                    description: desc,
                    params,
                    source_path: src,
                });
            }
        }

        // 2. Also check parsed project.templates if not already present
        for (tag, source) in &self.project.templates {
            if !list.iter().any(|t| t.tag == *tag) {
                let src = match source {
                    j2v_types::TemplateSource::Path(p) => Some(p.clone()),
                    j2v_types::TemplateSource::Detailed { src, .. } => Some(src.clone()),
                };
                list.push(ProjectTemplateInfo {
                    tag: tag.clone(),
                    description: None,
                    params: Vec::new(),
                    source_path: src,
                });
            }
        }

        list.sort_by(|a, b| a.tag.cmp(&b.tag));
        list
    }

    /// Copies an external media file into the project directory under `assets/<type>/` (or a custom subfolder)
    /// and returns its `ProjectAssetInfo` with clean relative path.
    pub fn import_asset(
        &self,
        source_path: &Path,
        target_subfolder: Option<&str>,
    ) -> Result<ProjectAssetInfo, String> {
        if !source_path.exists() {
            return Err(format!("Source asset file not found: {}", source_path.display()));
        }
        let project_dir = self
            .project_path
            .parent()
            .ok_or_else(|| "Project path has no parent directory".to_string())?;

        let file_name = source_path
            .file_name()
            .ok_or_else(|| "Source path has no file name".to_string())?
            .to_string_lossy();

        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let subfolder = if let Some(sf) = target_subfolder {
            sf.to_string()
        } else {
            match ext.as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" => {
                    "assets/images".to_string()
                }
                "mp3" | "wav" | "aac" | "ogg" | "flac" | "m4a" => "assets/audio".to_string(),
                "mp4" | "webm" | "mov" | "mkv" => "assets/videos".to_string(),
                "ttf" | "otf" | "woff" | "woff2" => "fonts".to_string(),
                _ => "assets".to_string(),
            }
        };

        let dest_dir = project_dir.join(&subfolder);
        std::fs::create_dir_all(&dest_dir).map_err(|e| {
            format!("Failed to create asset directory {}: {}", dest_dir.display(), e)
        })?;

        let dest_path = dest_dir.join(&*file_name);
        std::fs::copy(source_path, &dest_path).map_err(|e| {
            format!(
                "Failed to copy asset from {} to {}: {}",
                source_path.display(),
                dest_path.display(),
                e
            )
        })?;

        let rel = dest_path
            .strip_prefix(project_dir)
            .unwrap_or(&dest_path)
            .to_string_lossy()
            .replace('\\', "/");

        let size = std::fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
        let kind = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" => "image",
            "mp3" | "wav" | "aac" | "ogg" | "flac" | "m4a" => "audio",
            "mp4" | "webm" | "mov" | "mkv" => "video",
            "ttf" | "otf" | "woff" | "woff2" => "font",
            _ => "other",
        };

        Ok(ProjectAssetInfo {
            name: file_name.to_string(),
            relative_path: rel,
            absolute_path: dest_path.to_string_lossy().replace('\\', "/"),
            asset_type: kind.to_string(),
            size_bytes: size,
            extension: ext,
        })
    }
}
