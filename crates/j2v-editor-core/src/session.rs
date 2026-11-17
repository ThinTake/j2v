use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use j2v_audio::{ensure_word_timings, AlignOverrides, AudioCache, TtsManager};
use j2v_render::parallel::{
    render_frames_parallel, FramePixelFormat, ParallelRenderOptions, RenderResources,
};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderJobConfig {
    pub output_path: String,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub encoder: Option<String>,
    #[serde(default)]
    pub encoder_preset: Option<String>,
    #[serde(default)]
    pub crf: Option<u8>,
    #[serde(default)]
    pub bitrate: Option<String>,
    #[serde(default)]
    pub alpha: bool,
    #[serde(default)]
    pub no_audio: bool,
    #[serde(default)]
    pub threads: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderProgressEvent {
    pub current_frame: u64,
    pub total_frames: u64,
    pub percent: f64,
    pub fps: f64,
    pub eta_seconds: f64,
    pub active_scene: String,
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

    // --- PHASE 6: PROJECT EXPORT, BUNDLING, DUAL-MODE CODE SYNC & RENDERING ---

    /// Returns the formatted JSON representation of the current project,
    /// optionally writing it to `output_path`.
    pub fn export_project_json(&self, output_path: Option<&Path>) -> Result<String, String> {
        let json_str = serde_json::to_string_pretty(&self.project_value)
            .map_err(|e| format!("Failed to format project JSON: {}", e))?;
        if let Some(path) = output_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, &json_str)
                .map_err(|e| format!("Failed to write project to {}: {}", path.display(), e))?;
        }
        Ok(json_str)
    }

    /// Bundles external `$ref`s and reusable templates into a standalone,
    /// self-contained project JSON written to `output_path`.
    pub fn bundle_project(&self, output_path: &Path) -> Result<String, String> {
        let base_dir = self.project_path.parent().unwrap_or(Path::new("."));
        let bundled_val = j2v_types::bundle_project_value(&self.project_value, base_dir)
            .map_err(|e| format!("Bundle error: {}", e))?;

        let (mut expanded, stats) = j2v_template::expand_project_value_full(bundled_val, base_dir)
            .map_err(|e| format!("Template expansion error: {}", e))?;

        if let Some(obj) = expanded.as_object_mut() {
            obj.remove("templates");
        }

        let json_str = serde_json::to_string_pretty(&expanded)
            .map_err(|e| format!("Failed to format bundled JSON: {}", e))?;

        if let Some(parent) = output_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(output_path, &json_str)
            .map_err(|e| format!("Failed to write bundled project to {}: {}", output_path.display(), e))?;

        let scene_count = expanded
            .get("scenes")
            .and_then(|s| s.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        Ok(format!(
            "Successfully bundled project ({} scenes, {} templates expanded) to {}",
            scene_count,
            stats.templates_expanded,
            output_path.display()
        ))
    }

    /// Splits inline scenes into modular separate files within `scenes_folder`
    /// (e.g. "scenes/01-intro.json") and updates the root project file at `output_project_path`.
    pub fn split_project(
        &mut self,
        scenes_folder: &str,
        output_project_path: &Path,
    ) -> Result<usize, String> {
        let base_dir = self.project_path.parent().unwrap_or(Path::new("."));
        let scenes_dir = base_dir.join(scenes_folder);
        std::fs::create_dir_all(&scenes_dir)
            .map_err(|e| format!("Failed to create scenes directory: {}", e))?;

        let scenes = self
            .project_value
            .get_mut("scenes")
            .and_then(|s| s.as_array_mut())
            .ok_or_else(|| "No scenes array found in project".to_string())?;

        let mut split_count = 0;
        for (idx, scene_val) in scenes.iter_mut().enumerate() {
            if scene_val.get("$ref").is_none() {
                let scene_id = scene_val
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("scene");
                let safe_id: String = scene_id
                    .chars()
                    .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                    .collect();
                let filename = format!("{:02}-{}.json", idx + 1, safe_id);
                let scene_path = scenes_dir.join(&filename);
                let scene_str = serde_json::to_string_pretty(&scene_val)
                    .map_err(|e| format!("Failed to serialize scene: {}", e))?;
                std::fs::write(&scene_path, &scene_str)
                    .map_err(|e| format!("Failed to write scene file {}: {}", scene_path.display(), e))?;

                let rel_ref = format!("{}/{}", scenes_folder.trim_matches('/'), filename);
                *scene_val = serde_json::json!({ "$ref": rel_ref });
                split_count += 1;
            }
        }

        let root_str = serde_json::to_string_pretty(&self.project_value)
            .map_err(|e| format!("Failed to format project JSON: {}", e))?;
        if let Some(parent) = output_project_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(output_project_path, &root_str)
            .map_err(|e| format!("Failed to write root project to {}: {}", output_project_path.display(), e))?;

        Ok(split_count)
    }

    /// Validates raw JSON string without mutating the project state,
    /// returning a serialized `ValidationReport` or JSON syntax error.
    pub fn validate_json(raw_json: &str) -> String {
        let val: Result<serde_json::Value, _> = serde_json::from_str(raw_json);
        match val {
            Ok(v) => {
                let report = j2v_types::validator::validate_project_value(&v);
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
            }
            Err(e) => {
                serde_json::to_string_pretty(&serde_json::json!({
                    "success": false,
                    "summary": {
                        "title": "Invalid JSON Syntax",
                        "scenes": 0,
                        "resolution": "0x0",
                        "fps": 0,
                        "audioTracks": 0
                    },
                    "errors": [{
                        "path": "",
                        "message": e.to_string(),
                        "severity": "error",
                        "line": e.line(),
                        "column": e.column()
                    }],
                    "warnings": []
                }))
                .unwrap_or_else(|_| "{}".to_string())
            }
        }
    }

    /// Applies raw JSON directly into the editor session from the live code editor,
    /// generating an RFC 6902 undo diff and re-resolving timeline & layout.
    pub fn apply_raw_json(&mut self, raw_json: &str, description: &str) -> Result<(), String> {
        let new_value: serde_json::Value = serde_json::from_str(raw_json)
            .map_err(|e| format!("Invalid JSON syntax (line {}, col {}): {}", e.line(), e.column(), e))?;

        let updated_project: Project = serde_json::from_value(new_value.clone())
            .map_err(|e| format!("Project schema validation failed: {}", e))?;

        let mut resolved = j2v_timeline::resolve_project(&updated_project)
            .map_err(|e| format!("Timeline resolution error: {}", e))?;

        let _ = j2v_template::bake_resolved_project(&mut resolved, &self.audio_cache);

        // Record undo history item
        let forward_patch = json_patch::diff(&self.project_value, &new_value);
        let reverse_patch = json_patch::diff(&new_value, &self.project_value);

        self.history.undo_stack.push(crate::patch::HistoryItem {
            description: description.to_string(),
            forward_patch,
            inverse_patch: reverse_patch,
        });
        self.history.redo_stack.clear();

        self.project_value = new_value;
        self.project = updated_project;
        self.resolved = resolved;
        self.render_context.layout_cache.clear();

        Ok(())
    }

    /// Returns the formatted JSON of the current project.
    pub fn get_raw_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&self.project_value)
            .map_err(|e| format!("Failed to format project JSON: {}", e))
    }

    /// Renders the video to disk using hardware acceleration, streaming planar frames
    /// to an FFmpeg stdin memory pipe with real-time progress callbacks and cancellation support.
    pub fn render_video<F>(
        &self,
        config: RenderJobConfig,
        mut on_progress: F,
        cancel_flag: Arc<AtomicBool>,
    ) -> Result<String, String>
    where
        F: FnMut(RenderProgressEvent) + Send + 'static,
    {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err("Rendering was cancelled by user.".to_string());
        }

        let out_path = PathBuf::from(&config.output_path);
        if config.alpha {
            let is_webm = out_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("webm"));
            if !is_webm {
                return Err("Alpha output requires a .webm file container.".to_string());
            }
        }

        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let mut resolved = self.resolved.clone();
        if let Some(fps) = config.fps {
            resolved.fps = fps;
        }
        if let Some(w) = config.width {
            resolved.width = w;
        }
        if let Some(h) = config.height {
            resolved.height = h;
        }

        let width = resolved.width;
        let height = resolved.height;
        let total_frames = ((resolved.total_duration * resolved.fps as f64).round() as u64).max(1);

        let _ = j2v_template::bake_resolved_project(&mut resolved, &self.audio_cache);

        // Encoder planning
        let requested_kind = j2v_encoder::VideoEncoderKind::resolve(config.encoder.as_deref())
            .map_err(|e| e.to_string())?;

        let encoder_plan = j2v_encoder::plan_video_encoder(&j2v_encoder::VideoEncodeRequest {
            kind: requested_kind,
            preset: config.preset.clone().unwrap_or_else(|| "medium".to_string()),
            encoder_preset: config.encoder_preset.clone(),
            crf: config.crf.unwrap_or(23),
            bitrate: config.bitrate.clone(),
            alpha: config.alpha,
            width,
            height,
        })
        .map_err(|e| e.to_string())?;

        // Audio mixdown (48kHz WAV)
        let mix_wav: Option<PathBuf> = if config.no_audio {
            None
        } else {
            let segments = j2v_audio::collect_audio_segments(&self.project, &resolved);
            if segments.is_empty() {
                None
            } else {
                match j2v_audio::mix_segments(&segments, &self.audio_cache, resolved.total_duration, 48000) {
                    Ok(bus) => {
                        let tmp = std::env::temp_dir().join(format!(
                            "j2v_render_mix_{}_{}.wav",
                            std::process::id(),
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(0)
                        ));
                        if j2v_audio::write_stereo_f32_wav(&tmp, &bus, 48000).is_ok() {
                            Some(tmp)
                        } else {
                            None
                        }
                    }
                    Err(_) => None,
                }
            }
        };

        // Determine pixel format and FFmpeg pipe format
        let use_yuv420p = !config.alpha
            && width % 2 == 0
            && height % 2 == 0
            && std::env::var("J2V_PIXEL_FORMAT").as_deref() != Ok("rgba");

        let input_pix_fmt = if config.alpha {
            "yuva420p"
        } else if use_yuv420p {
            "yuv420p"
        } else {
            "rgba"
        };

        let frame_format = if config.alpha {
            FramePixelFormat::Yuva420p
        } else if use_yuv420p {
            FramePixelFormat::Yuv420p
        } else {
            FramePixelFormat::Rgba8888
        };

        // Spawn FFmpeg streaming process
        let mut cmd = Command::new("ffmpeg");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.arg("-y");
        encoder_plan.apply_prefix_args(&mut cmd);
        cmd.arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg(input_pix_fmt)
            .arg("-s")
            .arg(format!("{}x{}", width, height))
            .arg("-r")
            .arg(resolved.fps.to_string())
            .arg("-i")
            .arg("-");

        if let Some(ref wav) = mix_wav {
            cmd.arg("-i").arg(wav);
        }

        cmd.arg("-map").arg("0:v");
        if mix_wav.is_some() {
            let audio_codec = if config.alpha { "libopus" } else { "aac" };
            cmd.arg("-map")
                .arg("1:a")
                .arg("-c:a")
                .arg(audio_codec)
                .arg("-b:a")
                .arg("320k")
                .arg("-ar")
                .arg("48000")
                .arg("-ac")
                .arg("2");
        }

        encoder_plan.apply_codec_args(&mut cmd);
        let container_meta =
            j2v_encoder::ContainerMetadata::from_project_meta(&self.project.meta);
        container_meta.apply_to_cmd(&mut cmd);
        cmd.arg(&out_path);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "Failed to spawn FFmpeg process: {}. Please ensure FFmpeg is installed and accessible on PATH.",
                e
            )
        })?;

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to capture FFmpeg stdin".to_string())?;

        let dt = 1.0 / resolved.fps as f64;
        let frame_times: Vec<f64> = (0..total_frames).map(|i| i as f64 * dt).collect();

        let threads = config.threads.unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| (n.get() / 2).max(1))
                .unwrap_or(1)
        });

        let opts = ParallelRenderOptions {
            threads,
            queue_depth: (threads * 2).max(4),
            pixel_format: frame_format,
        };

        let shared_fonts = j2v_render::fonts::SharedFontRegistry::new(self.font_registry.clone());
        let resources = RenderResources {
            fonts: &shared_fonts,
            images: &self.image_cache,
            videos: &self.video_cache,
            lotties: &self.lottie_cache,
            svgs: &self.svg_cache,
            qrs: &self.qr_cache,
            audios: &self.audio_cache,
            maths: &self.math_cache,
        };

        let cancel_clone = cancel_flag.clone();
        let start_time = Instant::now();
        let mut last_progress = Instant::now();

        let render_res = render_frames_parallel(
            &resolved,
            &frame_times,
            &resources,
            width as i32,
            height as i32,
            &self.render_context.layout_cache,
            &self.render_context.paragraph_cache,
            &self.render_context.background_cache,
            &opts,
            |frame_idx, frame_bytes| {
                if cancel_clone.load(Ordering::SeqCst) {
                    return Err("Render cancelled by user".to_string());
                }

                stdin
                    .write_all(frame_bytes)
                    .map_err(|e| format!("FFmpeg write error: {}", e))?;

                let now = Instant::now();
                let is_last = frame_idx + 1 == total_frames as usize;
                if is_last
                    || now.duration_since(last_progress) >= std::time::Duration::from_millis(150)
                {
                    last_progress = now;
                    let elapsed = start_time.elapsed().as_secs_f64();
                    let current_fps = if elapsed > 0.0 {
                        (frame_idx + 1) as f64 / elapsed
                    } else {
                        0.0
                    };
                    let remaining = total_frames.saturating_sub((frame_idx + 1) as u64);
                    let eta = if current_fps > 0.0 {
                        remaining as f64 / current_fps
                    } else {
                        0.0
                    };
                    let percent = ((frame_idx + 1) as f64 / total_frames as f64) * 100.0;
                    let t = frame_times[frame_idx];
                    let active_scene = resolved
                        .scenes
                        .iter()
                        .find(|s| t >= s.start_time && t <= s.start_time + s.duration)
                        .map(|s| s.id.clone())
                        .unwrap_or_else(|| "Scene".to_string());

                    on_progress(RenderProgressEvent {
                        current_frame: (frame_idx + 1) as u64,
                        total_frames,
                        percent,
                        fps: current_fps,
                        eta_seconds: eta,
                        active_scene,
                    });
                }
                Ok(())
            },
        );

        drop(stdin);

        if cancel_flag.load(Ordering::SeqCst) || render_res.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(ref wav) = mix_wav {
                let _ = std::fs::remove_file(wav);
            }
            if let Err(e) = render_res {
                return Err(format!("Render error: {}", e));
            }
            return Err("Rendering was cancelled by user.".to_string());
        }

        let status = child
            .wait()
            .map_err(|e| format!("Failed to wait for FFmpeg completion: {}", e))?;

        if let Some(ref wav) = mix_wav {
            let _ = std::fs::remove_file(wav);
        }

        if !status.success() {
            return Err(format!("FFmpeg exited with error status {:?}", status.code()));
        }

        let total_time = start_time.elapsed().as_secs_f64();
        let avg_fps = total_frames as f64 / total_time.max(0.001);
        Ok(format!(
            "Successfully rendered {} frames in {:.2}s ({:.1} FPS) to {}",
            total_frames,
            total_time,
            avg_fps,
            out_path.display()
        ))
    }
}
