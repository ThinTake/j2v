use rmcp::schemars;
use serde::{Deserialize, Serialize};

fn default_true() -> Option<bool> {
    Some(true)
}

fn default_zero_s() -> Option<String> {
    Some("0s".to_string())
}

fn default_png() -> Option<String> {
    Some("png".to_string())
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ValidateProjectParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[serde(alias = "align_mode")]
    #[schemars(description = "Optional word-level alignment mode override ('auto', 'estimate', 'off', or 'required').")]
    pub align_mode: Option<String>,
    #[schemars(description = "Optional scene filter (scene IDs, 0-based indices, or inclusive ranges like '0..4') to validate a subset without cloning project.json.")]
    pub scenes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InspectTimelineParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Filter to a single scene by id or 0-based index. Adds a 'selectedScene' field.")]
    pub scene: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(description = "Include frame counts (totalFrames, per-scene frames). Defaults to true.")]
    pub frames: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetDurationParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Report a single scene by id or 0-based index instead of the project total.")]
    pub scene: Option<String>,
    #[schemars(description = "Override fps for frame-count math (default: project meta.fps).")]
    pub fps: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureFrameParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[serde(default = "default_zero_s")]
    #[schemars(description = "When to capture: seconds ('12.5'), frames ('f90'), timecode ('01:02.5'), scene@offset ('intro@1.2s'), or 'end'. Defaults to '0s'.")]
    pub time: Option<String>,
    #[schemars(description = "Scope time selector relative to a specific scene (ID or 0-based index).")]
    pub scene: Option<String>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Destination image file (default: ./<title>-f<time>s.png).")]
    pub output_path: Option<String>,
    #[schemars(description = "Target width in pixels (height auto-calculated to preserve aspect ratio).")]
    pub width: Option<u32>,
    #[serde(default = "default_png")]
    #[schemars(description = "Image format: png, jpeg, or webp. Defaults to 'png'.")]
    pub format: Option<String>,
    #[schemars(description = "Compression quality (1-100) for jpeg and webp (default: 90).")]
    pub quality: Option<u8>,
    #[serde(alias = "return_image")]
    #[schemars(description = "Return rendered image bytes directly as an MCP Image content block in the tool result (default: true).")]
    pub return_image: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSvgParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID on j2v-server. When supplied, svgPath and outputPath must be workspace-relative and are contained inside this project; otherwise paths resolve against the server working directory.")]
    pub project_id: Option<String>,
    #[schemars(description = "Raw SVG markup (static or SMIL-animated). Provide exactly one of svg or svgPath.")]
    pub svg: Option<String>,
    #[serde(alias = "svg_path")]
    #[schemars(description = "Path to an SVG file. Provide exactly one of svg or svgPath.")]
    pub svg_path: Option<String>,
    #[serde(alias = "output_path", alias = "output")]
    #[schemars(description = "Destination PNG file (default: ./.j2v/svg-preview.png).")]
    pub output_path: Option<String>,
    #[schemars(description = "Output width in pixels; height preserves aspect ratio when omitted.")]
    pub width: Option<u32>,
    #[schemars(description = "Output height in pixels; width preserves aspect ratio when omitted.")]
    pub height: Option<u32>,
    #[schemars(description = "Canvas background color (default: transparent).")]
    pub background: Option<String>,
    #[schemars(description = "Sample timestamp in seconds for SMIL-animated SVGs (default: 0.0).")]
    pub time: Option<f64>,
    #[serde(alias = "return_image")]
    #[schemars(description = "Return rendered PNG bytes as an MCP Image content block (default true).")]
    pub return_image: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStripParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Explicit time selectors array or comma-separated string, e.g. ['0', 'intro@50%', 'end']. Mutually exclusive with every/count.")]
    pub times: Option<serde_json::Value>,
    #[schemars(description = "Sample every interval, e.g. '2s', '500ms', '30f'. Mutually exclusive with times/count.")]
    pub every: Option<String>,
    #[schemars(description = "Evenly spaced frame count (default: 8). Mutually exclusive with times/every.")]
    pub count: Option<usize>,
    #[schemars(description = "Scope contact sheet sampling strictly to a specific scene.")]
    pub scene: Option<String>,
    #[schemars(description = "Range start time selector for every/count sampling (default: project start).")]
    pub from: Option<String>,
    #[schemars(description = "Range end time selector for every/count sampling (default: total duration).")]
    pub to: Option<String>,
    #[schemars(description = "Grid column count (default: auto-balanced based on frame count).")]
    pub columns: Option<usize>,
    #[serde(alias = "thumb_width")]
    #[schemars(description = "Thumbnail card width in pixels (default: 720 for landscape, 420 for portrait).")]
    pub thumb_width: Option<u32>,
    #[schemars(description = "Gap between frame cards in pixels (default: 12).")]
    pub gap: Option<u32>,
    #[schemars(description = "Outer canvas padding in pixels (default: 20).")]
    pub pad: Option<u32>,
    #[serde(alias = "label_style")]
    #[schemars(description = "Label presentation mode: 'bar' (bottom footer), 'badge' (corner pill), or 'none' (default: 'bar').")]
    pub label_style: Option<String>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Destination PNG file (default: ./<title>-strip.png).")]
    pub output_path: Option<String>,
    #[serde(alias = "return_image")]
    #[schemars(description = "Return rendered contact sheet image bytes directly as an MCP Image content block in the tool result (default: true).")]
    pub return_image: Option<bool>,
    #[schemars(description = "Batched multi-scene QA mode: scene IDs, 0-based indices, ranges ('0..4'), or 'all' (array or comma-separated string).")]
    pub scenes: Option<serde_json::Value>,
    #[serde(alias = "frames_per_scene")]
    #[schemars(description = "Frames to sample per scene in batched 'scenes' mode (default: 3).")]
    pub frames_per_scene: Option<usize>,
    #[serde(alias = "scenes_per_sheet")]
    #[schemars(description = "Maximum scenes to place on each paginated QA contact sheet in batched 'scenes' mode.")]
    pub scenes_per_sheet: Option<usize>,
    #[serde(alias = "align_mode")]
    #[schemars(description = "Optional word-level alignment mode override ('auto', 'estimate', 'off', or 'required').")]
    pub align_mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InspectNarratorTokensParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional scene ID or 0-based index to inspect.")]
    pub scene: Option<String>,
    #[serde(alias = "narrator_id")]
    #[schemars(description = "Optional specific narrator node ID (e.g. 'vo_english').")]
    pub narrator_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InspectLayoutParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional scene ID or 0-based index to audit. Defaults to the scene containing `time`.")]
    pub scene: Option<String>,
    #[schemars(description = "When to audit: seconds ('12.5'), frames ('f90'), timecode ('01:02.5'), scene@offset ('intro@75%'), or 'end'. Defaults to scene@75% when omitted.")]
    pub time: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchProjectParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Array of RFC 6902 patch operations to apply in order (e.g. [{ op: 'replace', path: '/meta/title', value: 'New' }]).")]
    pub patch: serde_json::Value,
    #[serde(default, alias = "dry_run")]
    #[schemars(description = "Apply and validate without saving changes to disk (default: false).")]
    pub dry_run: Option<bool>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Optional destination file path. If omitted and projectPath is given, updates in-place.")]
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderVideoParams {
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this or projectPath / project_path.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this or project.")]
    pub project_path: Option<String>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Path where the rendered video should be saved (default: ./<title>.mp4, or ./<title>.webm when alpha is true).")]
    pub output_path: Option<String>,
    #[schemars(description = "Render a transparent WebM (VP9 with an alpha channel) instead of an opaque MP4. The output path must end in .webm and the project background must be transparent for the alpha channel to carry any transparency.")]
    pub alpha: Option<bool>,
    #[schemars(description = "Target frames per second override (default: project meta.fps or 30).")]
    pub fps: Option<u32>,
    #[serde(alias = "no_audio")]
    #[schemars(description = "Disable audio mixing and render video only (default: false).")]
    pub no_audio: Option<bool>,
    #[serde(alias = "audio_codec")]
    #[schemars(description = "Audio codec for the muxed track (default: 'aac').")]
    pub audio_codec: Option<String>,
    #[serde(alias = "audio_bitrate")]
    #[schemars(description = "Audio bitrate, e.g. '320k' (default: '320k').")]
    pub audio_bitrate: Option<String>,
    #[serde(alias = "audio_rate")]
    #[schemars(description = "Master mix sample rate in Hz (default: 48000).")]
    pub audio_rate: Option<u32>,
    #[schemars(description = "Number of render worker threads (default: half of available logical CPUs).")]
    pub threads: Option<usize>,
    #[schemars(description = "x264 speed preset: ultrafast, superfast, veryfast, faster, fast, medium, slow, slower, or veryslow (default: 'fast').")]
    pub preset: Option<String>,
    #[schemars(description = "Constant-quality factor 0-51, lower is better quality (default: 18).")]
    pub crf: Option<u8>,
    #[schemars(description = "Target video bitrate, e.g. '4M'. Overrides crf when set.")]
    pub bitrate: Option<String>,
    #[schemars(description = "Video encoder: 'software' (default), 'auto', 'qsv', 'nvenc', 'amf', 'videotoolbox', or 'vaapi'. Note: alpha output always uses 'libvpx-vp9'. Explicit hardware encoders fail if unavailable.")]
    pub encoder: Option<String>,
    #[serde(alias = "encoder_preset")]
    #[schemars(description = "Optional vendor-specific encoder preset override (e.g. NVENC p1..p7, QSV veryfast..slow, AMF speed/balanced/quality).")]
    pub encoder_preset: Option<String>,
    #[schemars(description = "Hardware decoding for video sources: 'none' (default), 'auto', 'd3d11va', 'vaapi', 'videotoolbox', or 'cuda'. Falls back to software on failure.")]
    pub hwaccel: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderImagesParams {
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a J2V image project JSON file on disk. Provide either this or projectJson, not both.")]
    pub project_path: Option<String>,
    #[serde(alias = "project_json")]
    #[schemars(description = "Inline J2V image project JSON object or string. Provide either this or projectPath, not both.")]
    pub project_json: Option<serde_json::Value>,
    #[schemars(description = "Output file path for a single selected image, or output directory for a batch (default: .j2v/images).")]
    pub output: Option<String>,
    #[schemars(description = "Filter images by IDs, 0-based indices, or inclusive ranges like '0..2' (e.g. ['hero', '1..2']).")]
    pub only: Option<Vec<String>>,
    #[schemars(description = "Override output format: png, jpeg (jpg), or webp.")]
    pub format: Option<String>,
    #[schemars(description = "Override compression quality 1-100 for jpeg/webp.")]
    pub quality: Option<u8>,
    #[schemars(description = "Override HiDPI output scale 0.1-4.0.")]
    pub scale: Option<f32>,
    #[schemars(description = "Resize rendered output to this pixel width (preserves aspect ratio).")]
    pub width: Option<u32>,
    #[serde(alias = "inspect_overlay")]
    #[schemars(description = "Draw the layout inspect overlay and include inspect metadata (default: false).")]
    pub inspect_overlay: Option<bool>,
    #[serde(alias = "include_images")]
    #[schemars(description = "Include inline MCP image preview blocks alongside JSON metadata (default: true when <= 4 images are selected, else false).")]
    pub include_images: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListVoicesParams {
    #[schemars(description = "Optional language filter (e.g. 'en', 'hi-IN'). Voices whose language list matches (or '*') are returned.")]
    pub language: Option<String>,
    #[schemars(description = "Optional service id filter (e.g. 'sarvam', 'supertonic-local').")]
    pub service: Option<String>,
    #[schemars(description = "Optional model name filter (e.g. 'supertonic-3', 'bulbul:v4-flash').")]
    pub model: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file to resolve project-specific TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional filter by gender: 'male' or 'female'.")]
    pub gender: Option<String>,
    #[schemars(description = "Optional search keyword to match in voice ID, name, description, or use cases.")]
    pub query: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListLanguagesParams {
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file to resolve project-specific TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional search query to match in language code, name, or native name.")]
    pub query: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListAudioTagsParams {
    #[schemars(description = "Optional service id filter (e.g. 'eleven', 'supertonic-local').")]
    pub service: Option<String>,
    #[schemars(description = "Optional model name or 'service:model' filter (e.g. 'eleven_v3', 'eleven:eleven_v3').")]
    pub model: Option<String>,
    #[schemars(description = "Optional tag category filter (e.g. 'sound', 'delivery', 'emotion', 'pacing').")]
    pub category: Option<String>,
    #[schemars(description = "Optional search keyword to match in tag name, description, aliases, or category.")]
    pub query: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file to resolve project-specific TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

// --- Embedded Docs (single-source agent knowledge) ---

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListDocsParams {
    #[schemars(description = "Filter by audience: 'agent' (workflow cheatsheets), 'human' (full references), or omit/'all' for everything.")]
    pub audience: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetDocParams {
    #[schemars(description = "Docs page id or path, e.g. 'agent/spec', 'reference/nodes/media', 'agent/project-schema'. See list_docs for the catalog.")]
    pub id: String,
    #[schemars(description = "Optional '## ' section heading substring (case-insensitive) to return just that section instead of the whole page.")]
    pub section: Option<String>,
    #[schemars(description = "Optional maximum characters of body returned (reports 'truncated': true when capped).")]
    pub max_chars: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchDocsParams {
    #[schemars(description = "Keyword query, e.g. 'word anchor', 'border radius', 'TTS pace'. Title hits rank highest; agent cheatsheets win ties.")]
    pub query: String,
    #[schemars(description = "Maximum hits returned (default 5, max 20).")]
    pub top_k: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListNodesParams {
    #[schemars(description = "Optional substring filter over node-group name or title (e.g. 'media', 'table').")]
    pub query: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetNodeParams {
    #[schemars(description = "Node group name (e.g. 'media', 'tables', 'typography', 'code-and-terminal') or title keyword.")]
    pub name: String,
    #[schemars(description = "Optional maximum characters of body returned (reports 'truncated': true when capped).")]
    pub max_chars: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchStylesParams {
    #[schemars(description = "CSS property or concept query, e.g. 'border radius', 'flexbox gap', 'font weight'. Searches section-scoped CSS docs.")]
    pub query: String,
    #[schemars(description = "Maximum hits returned (default 5, max 20).")]
    pub top_k: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetProjectSchemaParams {
    #[schemars(
        description = "Optional filter to slice the schema: 'all' (default), 'project', 'image', 'nodes', 'animations', 'timeline', or 'styles'."
    )]
    pub section: Option<String>,
}

// --- Agent asset tooling (mirrors `j2v assets …`) ---

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FetchPhotoParams {
    #[schemars(description = "Search query, e.g. 'tokyo skyline at night'. Wikimedia Commons, freely-licensed only.")]
    pub query: String,
    #[schemars(description = "Photos to download (default 1, max 5).")]
    pub limit: Option<usize>,
    #[serde(alias = "output_dir")]
    #[schemars(description = "Destination directory (default: .j2v/assets).")]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewVoiceParams {
    #[schemars(description = "Sample text, max 200 chars. Uses the exact render TTS routing and warms the shared cache.")]
    pub text: String,
    #[schemars(description = "Language code (default: 'en').")]
    pub lang: Option<String>,
    #[schemars(description = "Strict 'service:model' (default: tts.defaultModel). Required unless configured.")]
    pub model: Option<String>,
    #[schemars(description = "Voice id (default: model/global default voice). Discover via list_voices.")]
    pub voice: Option<String>,
    #[schemars(description = "Speech pace multiplier (default: 1.0).")]
    pub pace: Option<f64>,
    #[schemars(description = "Speech pitch offset (default: 0.0; sarvam only).")]
    pub pitch: Option<f64>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional project file for TTS config + cache dir.")]
    pub project_path: Option<String>,
    #[serde(alias = "output_dir")]
    #[schemars(description = "Destination directory (default: .j2v).")]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSfxParams {
    #[schemars(description = "Effect name (e.g. click, whoosh, typing, swoosh, ding, riser, notification, keypress). Discover via list_sfx.")]
    pub name: String,
    #[schemars(description = "Frequency multiplier 0.25..4 (default 1.0).")]
    pub pitch: Option<f32>,
    #[schemars(description = "Clip length in seconds 0.01..5 (default: catalog default).")]
    pub duration: Option<f32>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Output WAV path (default: .j2v/sfx/<name>.wav).")]
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SuggestMusicParams {
    #[schemars(description = "Mood: 'promo', 'explainer', 'news', or 'short' (default: 'explainer'). Omit with list=true to see all.")]
    pub mood: Option<String>,
    #[schemars(description = "List moods with genre mix levels instead of copying (default: false).")]
    pub list: Option<bool>,
    #[serde(alias = "output_dir")]
    #[schemars(description = "Destination directory (default: .j2v/assets).")]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListTemplatesParams {
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional project directory or project file to discover local project templates.")]
    pub project_path: Option<String>,
    #[schemars(description = "Filter by template category: 'devices' (phone/tablet/desktop/browser mockups with a screen slot), 'layout' (bento grids, cards, flex rows/columns), or 'general' (uncategorized). Omit to list everything grouped by category.")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchTemplatesParams {
    #[schemars(description = "Query string matching template tag, name, description, props, or slots.")]
    pub query: String,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional project directory or project file to discover local project templates.")]
    pub project_path: Option<String>,
    #[schemars(description = "Maximum results to return (default 20).")]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetTemplateParams {
    #[schemars(description = "Template tag name (e.g. 'iphone', 'card').")]
    pub tag: String,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional project directory or project file to discover local project templates.")]
    pub project_path: Option<String>,
}

// --- Built-in icon system (mirrors `j2v icons …`) ---

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchIconsParams {
    #[schemars(description = "Search query, e.g. 'terminal', 'arrow left', 'github'. Empty + set paginates a pack.")]
    pub query: Option<String>,
    #[schemars(description = "Icon set filter: 'lucide' | 'tabler' | 'simple' | 'material'.")]
    pub set: Option<String>,
    #[schemars(description = "Variant filter (tabler: outline|filled; material: outlined|rounded|sharp).")]
    pub variant: Option<String>,
    #[schemars(description = "Maximum results (default 20, max 100).")]
    pub limit: Option<usize>,
    #[schemars(description = "Result offset for pagination (default 0).")]
    pub offset: Option<usize>,
    #[schemars(description = "Include a paste-ready {tag:'icon',attrs:{…}} snippet per hit (default true).")]
    pub include_snippet: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetIconParams {
    #[schemars(description = "Icon set: 'lucide' | 'tabler' | 'simple' | 'material'.")]
    pub set: String,
    #[schemars(description = "Icon name, e.g. 'terminal'. Accepts set:name, _/space/camelCase input.")]
    pub name: String,
    #[schemars(description = "Variant (tabler: outline|filled; material: outlined|rounded|sharp).")]
    pub variant: Option<String>,
    #[schemars(description = "Color override (#hex, ${var}, or 'brand' for Simple Icons).")]
    pub color: Option<String>,
    #[schemars(description = "Stroke width for stroke sets (default 2).")]
    pub stroke_width: Option<f32>,
    #[schemars(description = "Response format: 'svg' | 'node' | 'both' (default 'both').")]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewIconsParams {
    #[schemars(description = "Search query to preview (mutually exclusive with icons).")]
    pub query: Option<String>,
    #[schemars(description = "Explicit icons as 'set:name' entries (mutually exclusive with query).")]
    pub icons: Option<Vec<String>>,
    #[schemars(description = "Icon set filter for query mode.")]
    pub set: Option<String>,
    #[schemars(description = "Variant filter for query mode.")]
    pub variant: Option<String>,
    #[schemars(description = "Max icons (default 24, max 96).")]
    pub limit: Option<usize>,
    #[schemars(description = "Grid columns (default 6).")]
    pub columns: Option<usize>,
    #[schemars(description = "Cell size in px (default 64, clamped 64-256 for grid legibility).")]
    pub size: Option<u32>,
    #[schemars(description = "Icon color (default '#E2E8F0').")]
    pub color: Option<String>,
    #[schemars(description = "Sheet background (default '#0B1220').")]
    pub background: Option<String>,
    #[serde(alias = "output_path")]
    #[schemars(description = "Destination PNG file (default: ./.j2v/icons-preview.png).")]
    pub output: Option<String>,
    #[schemars(description = "Return rendered PNG bytes as an MCP Image block (default true).")]
    pub return_image: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunRhaiParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID (required on multi-tenant j2v-server).")]
    pub project_id: Option<String>,
    #[schemars(description = "Optional relative subdirectory inside the MCP workspace root (path escapes rejected).")]
    pub workspace: Option<String>,
    #[schemars(description = "Rhai script source code executed inside the workspace-jailed sandbox (no shell/network; only workspace fs_* + JSON/regex/XML/word helpers).")]
    pub script: String,
    #[schemars(description = "Optional JSON object/value bound to `args` inside the Rhai script scope.")]
    pub args: Option<serde_json::Value>,
    #[serde(alias = "timeout_ms")]
    #[schemars(description = "Optional execution timeout in milliseconds (100..=30000, default: 10000).")]
    pub timeout_ms: Option<u64>,
}


