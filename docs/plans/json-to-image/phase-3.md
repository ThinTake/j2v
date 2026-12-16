# Phase 3: MCP Tools & Render Server Integration (`j2v-cli/src/mcp`, `j2v-server`)

**Prerequisites:** Phase 2 complete and green.  
**Goal:** Expose JSON-to-Image rendering as a first-class workflow in both the local stdio MCP server (`j2v mcp`) and the remote HTTP/streamable-MCP render server (`j2v-server`), with workspace-jailed paths, inline image preview support, and zero breaking changes to existing video tools.

---

## 1. Local MCP Server (`crates/j2v-cli/src/mcp/`)

1. **`types.rs` — Add `RenderImagesParams`:**
   - `project_path: Option<String>` (path to JSON file)
   - `project_json: Option<serde_json::Value>` (inline JSON alternative — matches `validate_project` / `capture_frame`)
   - `output: Option<String>` (file path for single image or output directory for batch; defaults to `.j2v/images`)
   - `only: Option<Vec<String>>` (filter by image IDs, 0-based indices, or ranges `"0..2"`)
   - `format: Option<String>` (`"png"`, `"jpeg"`, `"webp"`)
   - `quality: Option<u8>` (`1..=100`)
   - `scale: Option<f32>` (`0.1..=4.0`)
   - `width: Option<u32>`
   - `inspect_overlay: Option<bool>` (default `false`)
   - `include_images: Option<bool>` (default `true` when `<= 4` images selected, else `false` to protect agent context windows; returns MCP `ContentBlock::image` base64 thumbnails alongside the JSON metadata!)
2. **`handlers.rs` — Add `handle_render_images(params: RenderImagesParams) -> CallToolResult`:**
   - Pre-validate via the template-aware static validation pipeline; return structured validation errors on failure.
   - Render using the shared-cache batch renderer from Phase 2.
   - Return JSON metadata (`success`, `count`, `outputDir`, `images[]` with `id`, `outputPath`, `width`, `height`, `logicalWidth`, `logicalHeight`, `scale`, `format`, `bytes`, `renderTimeMs`, `inspect?`, `warnings`) plus optional inline `ContentBlock::image` entries (resized to preview width `<= 1280px` if HiDPI `@2x`/`@4x` so base64 payloads stay compact!).
3. **Update Existing MCP Handlers:**
   - `handle_validate_project`: automatically handles `"images"` projects (using Phase 1 static validation + template expansion).
   - `handle_get_project_schema`: accept `"image"` in `section` (`"all"`, `"project"`, `"image"`, `"nodes"`, `"animations"`, `"timeline"`, `"styles"`).
   - `server.rs`: register the `render_images` tool on the `#[tool_router]` with a clear, concise description (distinct from `render_video` and `capture_frame`) and ensure `sanitize_tools` passes cleanly.

---

## 2. Remote Render Server (`crates/j2v-server/src/`)

1. **Streamable MCP Tool (`crates/j2v-server/src/mcp_tools.rs`):**
   - Expose `render_images` on `J2vMcpServer` taking `project_id` + optional `project_file` (default `"project.json"`), `output`, `only`, `format`, `quality`, `scale`, `width`, `inspect_overlay`, `include_images`.
   - Anchor `output` inside the project workspace via `resolve_workspace_output(&self.projects_dir, &project_id, output, "images")` and relativize every `images[i].outputPath` back to workspace-relative paths (preserving `outputAbsolutePath`, mirroring `relativize_workspace_paths` for `sheets[]`!).
   - Enforce workspace containment (`join_contained`) on `project_file` and `output`.
2. **HTTP REST Endpoints (`crates/j2v-server/src/routes.rs`):**
   - `POST /api/projects/{id}/images`: renders an image project inside workspace `projects/{id}/`, writes outputs inside the workspace, and returns JSON with workspace-relative download URLs (`/api/projects/{id}/files/<rel_path>`).
   - `POST /api/images`: accepts inline image project JSON + options; for single-image requests with `Accept: image/*` (or `?raw=true`) returns raw image bytes with `Content-Type: image/png|jpeg|webp`, otherwise returns JSON metadata (with base64 or artifact URLs).
   - `POST /api/validate` & `POST /api/projects/{id}/validate`: auto-detect `"images"` projects cleanly.
   - `GET /api/schema?section=image`: serves `get_project_spec(Some("image"))`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-template -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
cargo check -p j2v-cli --tests --locked
cargo check -p j2v-server --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests in `j2v-cli` and `j2v-server` covering:
  - `RenderImagesParams` JSON schema sanitization (`sanitize_tools` produces valid OpenAI/MCP tool schema).
  - `handle_validate_project` returning `success: true` on an inline `"images"` project and `success: false` when both `"scenes"` and `"images"` are present.
  - Workspace path relativization on `images[].outputPath` in `j2v-server/src/mcp_tools.rs`.
