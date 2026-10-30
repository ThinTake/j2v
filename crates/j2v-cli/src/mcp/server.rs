use rmcp::{
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    tool, tool_handler, tool_router, ServerHandler,
};

use crate::mcp::handlers::*;
use crate::mcp::types::*;

#[derive(Debug, Clone, Default)]
pub struct J2vMcpServer;

impl J2vMcpServer {
    pub fn new() -> Self {
        Self
    }
}

#[tool_router]
impl J2vMcpServer {
    // --- Validation ---
    #[tool(
        name = "validate_project",
        description = "Validate a J2V video project JSON. Returns validation success status and any errors with exact RFC 6902 JSON Pointers (/scenes/0/nodes/1/attrs/src)."
    )]
    pub async fn validate_project(
        &self,
        Parameters(params): Parameters<ValidateProjectParams>,
    ) -> CallToolResult {
        handle_validate_project(params)
    }

    #[tool(
        name = "j2v_validate_project",
        description = "Alias for validate_project. Validate a J2V video project JSON."
    )]
    pub async fn j2v_validate_project(
        &self,
        Parameters(params): Parameters<ValidateProjectParams>,
    ) -> CallToolResult {
        handle_validate_project(params)
    }

    // --- Timeline Inspection ---
    #[tool(
        name = "inspect_timeline",
        description = "Inspect the resolved project timeline, cumulative scene start/end boundaries, node schedules, and pre-flight timing anomaly warnings without running a full video render."
    )]
    pub async fn inspect_timeline(
        &self,
        Parameters(params): Parameters<InspectTimelineParams>,
    ) -> CallToolResult {
        handle_inspect_timeline(params)
    }

    #[tool(
        name = "j2v_inspect_timeline",
        description = "Alias for inspect_timeline."
    )]
    pub async fn j2v_inspect_timeline(
        &self,
        Parameters(params): Parameters<InspectTimelineParams>,
    ) -> CallToolResult {
        handle_inspect_timeline(params)
    }

    #[tool(
        name = "get_timeline",
        description = "Alias for inspect_timeline."
    )]
    pub async fn get_timeline(
        &self,
        Parameters(params): Parameters<InspectTimelineParams>,
    ) -> CallToolResult {
        handle_inspect_timeline(params)
    }

    // --- Duration ---
    #[tool(
        name = "get_duration",
        description = "Calculate total video duration (or a single scene duration) without rendering. Returns seconds, formatted duration, frame counts, and scene breakdown."
    )]
    pub async fn get_duration(
        &self,
        Parameters(params): Parameters<GetDurationParams>,
    ) -> CallToolResult {
        handle_get_duration(params)
    }

    #[tool(
        name = "j2v_get_duration",
        description = "Alias for get_duration."
    )]
    pub async fn j2v_get_duration(
        &self,
        Parameters(params): Parameters<GetDurationParams>,
    ) -> CallToolResult {
        handle_get_duration(params)
    }

    // --- Frame Capture ---
    #[tool(
        name = "capture_frame",
        description = "Capture a single frame (PNG/JPEG/WebP) at a timestamp without encoding video. Time accepts seconds ('12.5'), frames ('f90'), timecode ('01:02.5'), scene@offset ('intro@1.2s'), or 'end'. Returns the saved image path and metadata."
    )]
    pub async fn capture_frame(
        &self,
        Parameters(params): Parameters<CaptureFrameParams>,
    ) -> CallToolResult {
        handle_capture_frame(params)
    }

    #[tool(
        name = "j2v_capture_frame",
        description = "Alias for capture_frame."
    )]
    pub async fn j2v_capture_frame(
        &self,
        Parameters(params): Parameters<CaptureFrameParams>,
    ) -> CallToolResult {
        handle_capture_frame(params)
    }

    // --- Contact Sheet / Filmstrip ---
    #[tool(
        name = "capture_strip",
        description = "Capture a contact-sheet grid of thumbnails (filmstrip) without encoding video. Sample with explicit times, --every interval, or --count evenly spaced frames. Returns the saved PNG path and grid metadata."
    )]
    pub async fn capture_strip(
        &self,
        Parameters(params): Parameters<CaptureStripParams>,
    ) -> CallToolResult {
        handle_capture_strip(params)
    }

    #[tool(
        name = "j2v_capture_strip",
        description = "Alias for capture_strip."
    )]
    pub async fn j2v_capture_strip(
        &self,
        Parameters(params): Parameters<CaptureStripParams>,
    ) -> CallToolResult {
        handle_capture_strip(params)
    }

    // --- Patch Project ---
    #[tool(
        name = "patch_project",
        description = "Apply an array of RFC 6902 JSON-Patch operations to a J2V video project, then re-validate. Supports in-memory projects and files on disk."
    )]
    pub async fn patch_project(
        &self,
        Parameters(params): Parameters<PatchProjectParams>,
    ) -> CallToolResult {
        handle_patch_project(params)
    }

    #[tool(
        name = "j2v_patch_project",
        description = "Alias for patch_project."
    )]
    pub async fn j2v_patch_project(
        &self,
        Parameters(params): Parameters<PatchProjectParams>,
    ) -> CallToolResult {
        handle_patch_project(params)
    }

    // --- Render Video ---
    #[tool(
        name = "render_video",
        description = "Render a validated J2V video project to an MP4 video file using native high-performance rendering. Set alpha=true to render a transparent WebM (VP9 + alpha) instead; the output path must then end in .webm. Fully supports local and relative file paths."
    )]
    pub async fn render_video(
        &self,
        Parameters(params): Parameters<RenderVideoParams>,
    ) -> CallToolResult {
        handle_render_video(params)
    }

    #[tool(
        name = "j2v_render_video",
        description = "Alias for render_video."
    )]
    pub async fn j2v_render_video(
        &self,
        Parameters(params): Parameters<RenderVideoParams>,
    ) -> CallToolResult {
        handle_render_video(params)
    }

    // --- Bundle Modular Project ---
    #[tool(
        name = "bundle_project",
        description = "Bundle a modular project with external scene files referenced via $ref into a single standalone monolithic project.json."
    )]
    pub async fn bundle_project(
        &self,
        Parameters(params): Parameters<BundleProjectParams>,
    ) -> CallToolResult {
        handle_bundle_project(params)
    }

    #[tool(
        name = "j2v_bundle_project",
        description = "Alias for bundle_project."
    )]
    pub async fn j2v_bundle_project(
        &self,
        Parameters(params): Parameters<BundleProjectParams>,
    ) -> CallToolResult {
        handle_bundle_project(params)
    }

    // --- Split Monolithic Project ---
    #[tool(
        name = "split_project",
        description = "Split a monolithic project.json into modular scene files referenced via $ref."
    )]
    pub async fn split_project(
        &self,
        Parameters(params): Parameters<SplitProjectParams>,
    ) -> CallToolResult {
        handle_split_project(params)
    }

    #[tool(
        name = "j2v_split_project",
        description = "Alias for split_project."
    )]
    pub async fn j2v_split_project(
        &self,
        Parameters(params): Parameters<SplitProjectParams>,
    ) -> CallToolResult {
        handle_split_project(params)
    }

    // --- Voice Discovery & Speech ---
    #[tool(
        name = "list_voices",
        description = "List available TTS voices for a given language based on the enabled service provider for that project/language. Nodes specify 'lang' and 'voice' attributes without depending on provider names."
    )]
    pub async fn list_voices(
        &self,
        Parameters(params): Parameters<ListVoicesParams>,
    ) -> CallToolResult {
        handle_list_voices(params)
    }

    #[tool(
        name = "j2v_list_voices",
        description = "Alias for list_voices. List available TTS voices for a given language based on the enabled service provider."
    )]
    pub async fn j2v_list_voices(
        &self,
        Parameters(params): Parameters<ListVoicesParams>,
    ) -> CallToolResult {
        handle_list_voices(params)
    }

    #[tool(
        name = "list_languages",
        description = "List all supported TTS languages across enabled providers for the project."
    )]
    pub async fn list_languages(
        &self,
        Parameters(params): Parameters<ListLanguagesParams>,
    ) -> CallToolResult {
        handle_list_languages(params)
    }

    #[tool(
        name = "j2v_list_languages",
        description = "Alias for list_languages. List all supported TTS languages across enabled providers."
    )]
    pub async fn j2v_list_languages(
        &self,
        Parameters(params): Parameters<ListLanguagesParams>,
    ) -> CallToolResult {
        handle_list_languages(params)
    }

    // --- Embedded Docs (single-source agent knowledge) ---
    #[tool(
        name = "list_docs",
        description = "List the embedded J2V docs catalog (agent cheatsheets + human references) with token estimates. Filter audience='agent' for workflow guides or 'human' for full references. Then fetch bodies with get_doc."
    )]
    pub async fn list_docs(
        &self,
        Parameters(params): Parameters<ListDocsParams>,
    ) -> CallToolResult {
        handle_list_docs(params)
    }

    #[tool(
        name = "get_doc",
        description = "Fetch one embedded J2V docs page by id (e.g. 'agent/spec', 'reference/nodes/media'). Optional section slices to a '## ' heading; max_chars caps the body (reports truncated)."
    )]
    pub async fn get_doc(
        &self,
        Parameters(params): Parameters<GetDocParams>,
    ) -> CallToolResult {
        handle_get_doc(params)
    }

    #[tool(
        name = "search_docs",
        description = "Ranked keyword search over all embedded J2V docs. Returns id/title/path/section/score/excerpt hits — feed section back into get_doc for a deep-jump. Use before guessing schema, CSS, or word-sync syntax. Agent cheatsheets rank first."
    )]
    pub async fn search_docs(
        &self,
        Parameters(params): Parameters<SearchDocsParams>,
    ) -> CallToolResult {
        handle_search_docs(params)
    }

    #[tool(
        name = "list_nodes",
        description = "List J2V node-group docs (media, tables, typography, code-and-terminal, …) with token estimates. Optional query substring filter. Bodies via get_node."
    )]
    pub async fn list_nodes(
        &self,
        Parameters(params): Parameters<ListNodesParams>,
    ) -> CallToolResult {
        handle_list_nodes(params)
    }

    #[tool(
        name = "get_node",
        description = "Fetch one J2V node-group doc by name (e.g. 'media', 'tables'). Returns the agent cheatsheet and links the full reference. Optional max_chars cap."
    )]
    pub async fn get_node(
        &self,
        Parameters(params): Parameters<GetNodeParams>,
    ) -> CallToolResult {
        handle_get_node(params)
    }

    #[tool(
        name = "list_styles",
        description = "List CSS doc sections (headings + previews) so agents can navigate styles without reading the 34KB css-styles reference."
    )]
    pub async fn list_styles(&self) -> CallToolResult {
        handle_list_styles()
    }

    #[tool(
        name = "search_styles",
        description = "Section-scoped CSS search (e.g. 'border radius', 'flexbox gap'). Returns headed excerpts — the answer without the 34KB dump."
    )]
    pub async fn search_styles(
        &self,
        Parameters(params): Parameters<SearchStylesParams>,
    ) -> CallToolResult {
        handle_search_styles(params)
    }

    // --- Configuration ---
    #[tool(
        name = "get_config",
        description = "Get resolved J2V configuration or a specific key (e.g. 'tts.sarvam.apiKey', 'align.endpoint'). Masks sensitive secrets by default unless reveal=true."
    )]
    pub async fn get_config(
        &self,
        Parameters(params): Parameters<GetConfigParams>,
    ) -> CallToolResult {
        handle_get_config(params)
    }

    #[tool(
        name = "set_config",
        description = "Set a J2V configuration property (e.g. 'tts.sarvam.apiKey', 'align.endpoint', 'sarvam.key'). Saves globally or locally."
    )]
    pub async fn set_config(
        &self,
        Parameters(params): Parameters<SetConfigParams>,
    ) -> CallToolResult {
        handle_set_config(params)
    }
}

#[tool_handler(name = "j2v", version = "0.1.0", instructions = "Native J2V JSON-to-Video Engine MCP Server")]
impl ServerHandler for J2vMcpServer {}
