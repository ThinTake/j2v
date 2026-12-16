use rmcp::{
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    tool, tool_handler, tool_router, ServerHandler,
};

use crate::mcp::handlers::*;
use crate::mcp::types::*;

#[derive(Debug, Clone)]
pub struct J2vMcpServer {
    pub enable_file_tools: bool,
    pub workspace_root: std::path::PathBuf,
}

impl Default for J2vMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl J2vMcpServer {
    pub fn new() -> Self {
        Self {
            enable_file_tools: false,
            workspace_root: std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from(".")),
        }
    }

    pub fn new_with_options(enable_file_tools: bool) -> Self {
        Self {
            enable_file_tools,
            ..Self::new()
        }
    }

    pub fn with_file_tools(mut self, enable: bool) -> Self {
        self.enable_file_tools = enable;
        self
    }

    pub fn with_workspace_root(mut self, workspace_root: std::path::PathBuf) -> Self {
        self.workspace_root = workspace_root;
        self
    }
}

/// Base URL for the hosted MCP server icons advertised in
/// `initialize -> serverInfo.icons`. PNGs are the MUST-support fallback,
/// SVG (`sizes: ["any"]`) is the crisp-scaling enhancement.
pub const MCP_ICON_BASE_URL: &str = "https://assets.thintake.in/j2v";

/// Icon set advertised in `initialize -> serverInfo.icons`.
/// Keep in sync with `dist/mcp-icons/mcp-server-icons.json`.
pub fn mcp_server_icons() -> Vec<rmcp::model::Icon> {
    let base = MCP_ICON_BASE_URL;
    vec![
        rmcp::model::Icon::new(format!("{base}/j2v-icon-48.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["48x48".to_string()]),
        rmcp::model::Icon::new(format!("{base}/j2v-icon-256.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["256x256".to_string()]),
        rmcp::model::Icon::new(format!("{base}/j2v-icon.svg"))
            .with_mime_type("image/svg+xml")
            .with_sizes(vec!["any".to_string()]),
        rmcp::model::Icon::new(format!("{base}/j2v-icon-mark-256.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["256x256".to_string()])
            .with_theme(rmcp::model::IconTheme::Light),
        rmcp::model::Icon::new(format!("{base}/j2v-icon-mark-light-256.png"))
            .with_mime_type("image/png")
            .with_sizes(vec!["256x256".to_string()])
            .with_theme(rmcp::model::IconTheme::Dark),
    ]
}

#[tool_router]
impl J2vMcpServer {
    // --- Validation ---
    #[tool(
        name = "validate_project",
        description = "Validate a J2V video or image project JSON. Returns validation success status and any errors with exact RFC 6902 JSON Pointers (/scenes/0/nodes/1/attrs/src)."
    )]
    pub async fn validate_project(
        &self,
        Parameters(params): Parameters<ValidateProjectParams>,
    ) -> CallToolResult {
        tokio::task::spawn_blocking(move || handle_validate_project(params))
            .await
            .unwrap_or_else(|e| rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(format!("validate_project task failed: {e}"))]))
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
        name = "inspect_narrator_tokens",
        description = "Inspect word-level timing tokens, speech alignment, and generated '@word:<token>' anchor syntax targets for narrator nodes."
    )]
    pub async fn inspect_narrator_tokens(
        &self,
        Parameters(params): Parameters<InspectNarratorTokensParams>,
    ) -> CallToolResult {
        handle_inspect_narrator_tokens(params)
    }

    #[tool(
        name = "inspect_layout",
        description = "Audit a scene layout for visual defects without rendering PNGs: sibling overlaps, wrapped pills/headlines, canvas occupancy/dead zones, and WCAG text contrast. Defaults to scene@75% when time is omitted."
    )]
    pub async fn inspect_layout(
        &self,
        Parameters(params): Parameters<InspectLayoutParams>,
    ) -> CallToolResult {
        handle_inspect_layout(params)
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

    // --- Standalone SVG Preview ---
    #[tool(
        name = "preview_svg",
        description = "Rasterize a static or SMIL-animated SVG directly to PNG without a J2V project or FFmpeg. Provide inline svg markup or an svgPath, optionally set width/height/background/time (seconds for SMIL preview), and receive outputPath plus an MCP Image block by default."
    )]
    pub async fn preview_svg(
        &self,
        Parameters(params): Parameters<PreviewSvgParams>,
    ) -> CallToolResult {
        tokio::task::spawn_blocking(move || handle_preview_svg(params))
            .await
            .unwrap_or_else(|e| {
                rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(
                    format!("preview_svg task failed: {}", e),
                )])
            })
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
        tokio::task::spawn_blocking(move || handle_capture_strip(params))
            .await
            .unwrap_or_else(|e| rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(format!("capture_strip task failed: {e}"))]))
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

    // --- Render Images ---
    #[tool(
        name = "render_images",
        description = "Render a J2V image project (top-level 'images' array) to PNG/JPEG/WebP files in one batch without FFmpeg or audio. Supports per-image dimensions, HiDPI scale, quality, format override, 'only' selection (IDs, indices, ranges), optional inspect overlay, and inline preview image blocks (default true for <= 4 images). Use render_video for video projects and capture_frame for a single video timestamp."
    )]
    pub async fn render_images(
        &self,
        Parameters(params): Parameters<RenderImagesParams>,
    ) -> CallToolResult {
        tokio::task::spawn_blocking(move || handle_render_images(params))
            .await
            .unwrap_or_else(|e| {
                rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(
                    format!("render_images task failed: {e}"),
                )])
            })
    }

    // --- Voice Discovery & Speech ---
    #[tool(
        name = "list_voices",
        description = "List available TTS voices from the configured service catalog along with per-model speech audio-tag capability summaries (supportsAudioTags/audioTags). Filter by service, model, language, gender, or query. Narrator nodes select voices with strict 'model=\"service:model\"' plus 'voice'; defaults come from tts.defaultModel/tts.defaultVoice."
    )]
    pub async fn list_voices(
        &self,
        Parameters(params): Parameters<ListVoicesParams>,
    ) -> CallToolResult {
        handle_list_voices(params)
    }

    #[tool(
        name = "list_languages",
        description = "List all supported TTS languages across enabled services in the merged config catalog."
    )]
    pub async fn list_languages(
        &self,
        Parameters(params): Parameters<ListLanguagesParams>,
    ) -> CallToolResult {
        handle_list_languages(params)
    }

    #[tool(
        name = "list_audio_tags",
        description = "List configured TTS models and their supported inline [tag] speech audio tags (e.g. [laugh], [sigh], [whisper]). Models without audioTags report supportsAudioTags=false and strip [tag] markers before synthesis."
    )]
    pub async fn list_audio_tags(
        &self,
        Parameters(params): Parameters<ListAudioTagsParams>,
    ) -> CallToolResult {
        handle_list_audio_tags(params)
    }

    // --- Agent Assets (mirrors `j2v assets …`) ---
    #[tool(
        name = "fetch_photo",
        description = "Fetch a freely-licensed real-world photo (Wikimedia Commons, Wikipedia fallback) into .j2v/assets/. Verifies size/decodability and returns a paste-ready img snippet + PHOTO credit. Never fabricate imagery for news/real-world videos."
    )]
    pub async fn fetch_photo(
        &self,
        Parameters(params): Parameters<FetchPhotoParams>,
    ) -> CallToolResult {
        handle_fetch_photo(params)
    }

    #[tool(
        name = "preview_voice",
        description = "Synthesize a short voice sample (max 200 chars) through the exact render TTS routing (strict service:model or tts.defaultModel). Warms the shared TTS cache so the next render reuses it. Returns the WAV path, duration, and narrator attrs to reuse verbatim."
    )]
    pub async fn preview_voice(
        &self,
        Parameters(params): Parameters<PreviewVoiceParams>,
    ) -> CallToolResult {
        handle_preview_voice(params)
    }

    #[tool(
        name = "suggest_music",
        description = "Copy a bundled royalty-free loopable music bed (promo/explainer/news/short) into .j2v/assets/ with genre mix levels + ducking preset. Use list=true to see all moods."
    )]
    pub async fn suggest_music(
        &self,
        Parameters(params): Parameters<SuggestMusicParams>,
    ) -> CallToolResult {
        handle_suggest_music(params)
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

    #[tool(
        name = "get_project_schema",
        description = "Get the complete J2V project specification, supported node types with attributes, animation presets, transition presets, easings, and timeline syntax. Allows agents to discover everything in a single call. Optional 'section' filter: 'all' (default), 'project', 'image', 'nodes', 'animations', 'timeline', 'styles'."
    )]
    pub async fn get_project_schema(
        &self,
        Parameters(params): Parameters<GetProjectSchemaParams>,
    ) -> CallToolResult {
        handle_get_project_schema(params)
    }

    // --- Template Discovery & Inspection ---
    #[tool(
        name = "list_templates",
        description = "ALWAYS call first before hand-building any device mockup (phone/tablet/laptop/browser), bento grid, row/column layout, or scene flex shell from divs — a bundled template almost certainly exists. Returns templates grouped by category (devices, layout, scenes, general) with per-category descriptions; pass category to filter. Then get_template for the snippet."
    )]
    pub async fn list_templates(
        &self,
        Parameters(params): Parameters<ListTemplatesParams>,
    ) -> CallToolResult {
        handle_list_templates(params)
    }

    #[tool(
        name = "search_templates",
        description = "Search reusable node templates by keyword matching tag name, description, props, or slots. Prefer list_templates with a category filter when browsing; use this for keyword lookup. NEVER hand-build device frames or bento grids — search first."
    )]
    pub async fn search_templates(
        &self,
        Parameters(params): Parameters<SearchTemplatesParams>,
    ) -> CallToolResult {
        handle_search_templates(params)
    }

    #[tool(
        name = "get_template",
        description = "Get full specification, props, defaults, slots, and a usage snippet for one reusable template tag. Call after list_templates/search_templates to get the exact paste-ready JSON for the template."
    )]
    pub async fn get_template(
        &self,
        Parameters(params): Parameters<GetTemplateParams>,
    ) -> CallToolResult {
        handle_get_template(params)
    }

    #[tool(
        name = "list_sfx",
        description = "List procedural UI sound effects (click, whoosh, typing, chime, swoosh, ding, riser, notification, keypress, …) for attrs.sfx on audio nodes. No external files needed."
    )]
    pub async fn list_sfx(&self) -> CallToolResult {
        handle_list_sfx()
    }

    #[tool(
        name = "preview_sfx",
        description = "Synthesize one procedural sound effect to a WAV file (offline, deterministic). Returns the file path, duration, sample rate, and cache key — never a binary blob. Read the file from disk to audition."
    )]
    pub async fn preview_sfx(
        &self,
        Parameters(params): Parameters<PreviewSfxParams>,
    ) -> CallToolResult {
        handle_preview_sfx(params)
    }

    // --- Built-in Icon System (`<icon set="lucide" name="terminal" />`) ---
    #[tool(
        name = "list_icon_sets",
        description = "List vendored icon packs (lucide, tabler, simple, material) with counts, variants, and licenses."
    )]
    pub async fn list_icon_sets(&self) -> CallToolResult {
        handle_list_icon_sets()
    }

    #[tool(
        name = "search_icons",
        description = "Search vendored icons by keyword (e.g. 'terminal', 'arrow left', 'github'). Returns set/name/variant plus a paste-ready icon node snippet. Search first, then get_icon for the exact SVG."
    )]
    pub async fn search_icons(
        &self,
        Parameters(params): Parameters<SearchIconsParams>,
    ) -> CallToolResult {
        handle_search_icons(params)
    }

    #[tool(
        name = "get_icon",
        description = "Get one vendored icon as SVG and/or a paste-ready {tag:'icon',attrs:{…}} node. Use after search_icons to lock the exact set/name/variant."
    )]
    pub async fn get_icon(
        &self,
        Parameters(params): Parameters<GetIconParams>,
    ) -> CallToolResult {
        handle_get_icon(params)
    }

    #[tool(
        name = "preview_icons",
        description = "Render a labeled PNG contact sheet for a query or an explicit set:name list so you can SEE icons before committing. Returns outputPath + bytes and (by default) an MCP Image block."
    )]
    pub async fn preview_icons(
        &self,
        Parameters(params): Parameters<PreviewIconsParams>,
    ) -> CallToolResult {
        handle_preview_icons(params)
    }

    // --- Sandboxed Agent Scripting ---
    #[tool(
        name = "run_rhai",
        description = "Execute a sandboxed Rhai script jailed to the configured workspace directory (workspace-jailed fs_read/fs_write/fs_mkdir/fs_list/fs_glob/fs_copy/fs_remove, parse_json/to_json/to_json_pretty, regex_*, xml_escape, gcd, j2v_word_tokens, j2v_word_anchors, and j2v stdlib math/easing). Replaces unsafe Python/shell scripts; no shell, network, or outside-workspace access."
    )]
    pub async fn run_rhai(
        &self,
        Parameters(params): Parameters<RunRhaiParams>,
    ) -> CallToolResult {
        let root = self.workspace_root.clone();
        tokio::task::spawn_blocking(move || handle_run_rhai_in_workspace(&root, params))
            .await
            .unwrap_or_else(|e| rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(format!("run_rhai task failed: {e}"))]))
    }
}

#[tool_handler(name = "j2v", version = "0.1.0", instructions = "J2V JSON-to-Video Engine MCP Server")]
impl ServerHandler for J2vMcpServer {
    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let supports_cache_hints = context.protocol_version().is_some_and(|version| {
            version >= rmcp::model::ProtocolVersion::V_2026_07_28
        });
        let mut tools = Self::tool_router().list_all();
        if !self.enable_file_tools {
            tools.retain(|t| !crate::mcp::is_file_editing_tool(&t.name));
        }
        let tools = crate::mcp::schema::sanitize_tools(tools);
        Ok(rmcp::model::ListToolsResult {
            result_type: Some(rmcp::model::ResultType::COMPLETE),
            tools,
            meta: None,
            next_cursor: None,
            ttl_ms: supports_cache_hints.then_some(0),
            cache_scope: supports_cache_hints.then_some(rmcp::model::CacheScope::Public),
        })
    }

    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        if !self.enable_file_tools && crate::mcp::is_file_editing_tool(name) {
            return None;
        }
        let mut tool = Self::tool_router().get(name).cloned()?;
        crate::mcp::schema::sanitize_tool(&mut tool);
        Some(tool)
    }

    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        if !self.enable_file_tools && crate::mcp::is_file_editing_tool(&request.name) {
            return Err(rmcp::ErrorData::new(
                rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                format!(
                    "Tool '{}' is disabled. Start j2v MCP with '--enable-file-tools' or set J2V_ENABLE_FILE_TOOLS=true to enable file editing tools.",
                    request.name
                ),
                None,
            ));
        }
        let tcc = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        Self::tool_router().call(tcc).await
    }

    fn get_info(&self) -> rmcp::model::ServerConfig {
        rmcp::model::ServerConfig::new(
            rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .build(),
        )
        .with_server_info(
            rmcp::model::Implementation::new("j2v", env!("CARGO_PKG_VERSION"))
                .with_title("J2V")
                .with_description("J2V JSON-to-Video Engine")
                .with_website_url("https://thintake.in/j2v")
                .with_icons(crate::mcp::mcp_server_icons()),
        )
        .with_instructions("J2V JSON-to-Video Engine MCP Server".to_string())
    }
}
