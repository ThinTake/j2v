---
name: j2v-server-video-author
description: Author broadcast-quality videos using the remote J2V Render Server MCP tools. Use this skill whenever interacting with a J2V HTTP server / MCP service to create project workspaces, upload assets, write/edit templates and scenes, validate, inspect timelines, and render videos remotely — without local CLI commands.
---

# J2V Server Video Author

Author and render broadcast-quality videos entirely on a remote **J2V Render Server** using its Model Context Protocol (MCP) tools. You interact directly with the server's isolated project workspaces to stage modular templates, scene fragments, Rhai scripts, and visual/audio assets without requiring local disk access or CLI binaries.

> Single-source docs: every guide lives inside the J2V server binary and is served by `list_docs` / `get_doc` / `search_docs` / `list_nodes` / `list_styles`. **Prefer the docs tools over guessing.**

> [!IMPORTANT]
> **CRITICAL: IGNORE ALL CLI REFERENCES IN EMBEDDED DOCUMENTATION & GUIDES**
> Documentation pages and guides returned by `get_doc`, `search_docs`, or `list_docs` frequently illustrate concepts using the standalone CLI binary (`j2v validate`, `j2v render`, `j2v frame`, `j2v strip`, shell commands, etc.).
>
> **You MUST ignore all CLI commands, shell syntax, and local file paths in those guides.** You are communicating with a remote J2V server; execute every operation exclusively via the corresponding server MCP tools (`create_project`, `write_project_file`, `validate_project`, `capture_frame`, `start_render`, `get_render_status`). Never attempt to run local `j2v` CLI commands.

---

## 1. Remote Tool Mapping Matrix

Whenever a guide or reference mentions a CLI command or workflow, use the corresponding remote MCP tool:

| CLI Concept in Docs | Remote Server MCP Tool | Purpose & Notes |
| :--- | :--- | :--- |
| `New-Item -ItemType Directory ...` | `create_project` / `list_projects` / `get_project` / `delete_project` | Initialize, list, inspect, or delete isolated project workspaces on the server (`templates/`, `scenes/`, `scripts/`, `assets/`, `project.json`). |
| `j2v bundle ...` / `j2v split ...` | `batch_write_project_files` / `write_project_file` / `run_rhai` | Create or update `project.json`, `scenes/*.json`, `templates/*.json`, or `scripts/*.rhai` directly on the server. Use **`run_rhai`** (`projectId`) for bulk data normalization, multi-scene `$ref` compilation, procedural SVG generation, `j2v_word_anchors`, or companion Markdown deliverables inside the jailed workspace (`projects/<projectId>/`). **Prefer `batch_write_project_files`** to stage multiple files in one round-trip. |
| Listing / deleting workspace files | `list_project_files` / `delete_project_file` | Enumerate workspace files (optional category filter: `template`, `scene`, `script`, `asset`, `spec`) or remove obsolete files. |
| Downloading / saving assets locally | `upload_asset` / `list_assets` | Upload PNG, JPG, WebP, SVG, MP3, WAV, TTF, or GLB assets directly into `projects/<projectId>/assets/<filename>` via base64 or text, or list uploaded server assets. |
| Patching files with jq / editor | `patch_project_file` / `patch_project` | Apply atomic RFC 6902 JSON patch operations or exact target-string replacement to any project file (or dry-run patch a project). |
| Reading project files | `read_project_file` | Read the UTF-8 text or base64 representation of any file in a project workspace. |
| `j2v validate project.json` | `validate_project` | Validate project syntax, node hierarchy, styles, timeline references, and external scene files (`projectId: "..."`, optional `alignMode` & `scenes` slice filter). Returns RFC 6902 JSON pointer errors and warnings. |
| `j2v inspect project.json` | `inspect_timeline` | Inspect the resolved DAG timeline: scene intervals, active node start/end times, and speech alignment verification without rendering. |
| Layout overlap / overflow audit | `inspect_layout` | Audit a scene layout for visual defects without rendering PNGs: sibling overlaps, wrapped pills/headlines, canvas occupancy, and boundary overflows. |
| Word token alignment inspection | `inspect_narrator_tokens` | Verify exact aligned word tokens and generated `@word:<token>` syntax anchors for narrator nodes without guessing. |
| `j2v duration project.json` | `get_duration` | Calculate instant total project duration and individual scene intervals in seconds and frames. |
| `j2v frame project.json -t ...` | `capture_frame` | Extract and render a single keyframe at a settled timestamp. Returns the rendered image block directly (`returnImage: true`). |
| `j2v strip project.json ...` | `capture_strip` | Generate an evenly spaced filmstrip / contact sheet across scenes (supports batched multi-scene `scenes`, `framesPerScene`, `scenesPerSheet`, `alignMode`). Returns the rendered contact sheet image(s) directly. |
| `j2v svg-to-png ...` | `preview_svg` | Rasterize raw static SVG markup or a workspace SVG file directly to PNG without project JSON or FFmpeg. |
| `j2v icons ...` | `list_icon_sets` / `search_icons` / `get_icon` / `preview_icons` | Search vendored icon packs (`lucide`, `tabler`, `simple`, `material`), fetch paste-ready `<icon>` nodes/SVGs, and render labeled PNG contact sheets. |
| `j2v render project.json -o ...` | `start_render` (alias: `submit_render_job`) | Enqueue a process-isolated video render task to the server's asynchronous task queue. Returns immediately with `jobId`. |
| Polling render progress | `get_render_status` (alias: `check_render_job`) | Query active render progress, FPS, elapsed time, error diagnostics, and final video artifact URL (`/artifacts/<jobId>/<file>`). |
| Terminating a render | `cancel_render` | Cancel a running or queued render task. |
| Checking speech / aligner services | `check_connected_services` | Verify latency and online health of MMS Forced Aligner, Supertonic TTS, and Sarvam AI. |
| `j2v voices --list-languages` | `list_languages` | List TTS languages from the configured service catalog, with the owning `service`/`model` for each. |
| `j2v voices -l <lang>` | `list_voices` / `list_audio_tags` | List voices from the configured service catalog (supports `service`, `model`, `language`, `gender`, `query`, `projectId`) and inspect supported inline `[tag]` speech audio tags per model. Never hardcode voice IDs. |
| `j2v assets preview-voice` | `preview_voice` | Synthesize a ≤200-char sample through the exact render routing, warm the TTS cache, and return `narratorAttrs` to reuse verbatim. |
| Complete schema discovery (`j2v schema`) | `get_project_schema` | Single-call complete discovery of project schema, all 55 node tags with key attributes, animation presets, transitions, easings, and timeline syntax. Supports optional `section` filter. |
| `j2v docs list / show / search` | `list_docs`, `get_doc`, `search_docs` | Search and read Diátaxis documentation, genre extensions, motion recipes, and node specs. |
| `j2v nodes ...`, `j2v styles ...` | `list_nodes`, `list_styles` | Enumerate all 55 node tags and 156 CSS style properties. |

> Note: `list_templates` / `get_template` exist in the local CLI MCP server only; on the remote server, read `get_doc("agent/templates")` and stage custom templates with `write_project_file`.

---

## 2. The 7-Step Authoring Workflow on J2V Server

Follow this loop in order for every video authored through the server (3 phases: Foundation Steps 1-2, Story Steps 3-4, Polish Steps 5-7 — see `get_doc(id: "agent/storyboard")`):

```mermaid
flowchart TD
    A["1. Check Services & Init Project (create_project)"] --> B["2. The One Thing & Genre-Locked Palette (get_doc)"]
    B --> C["3. Upload Visual & Audio Assets (upload_asset)"]
    C --> D["4. Stage Modular Templates & Scenes (write_project_file)"]
    D --> E["5. Pre-flight Validation & Timeline DAG (validate_project, inspect_timeline)"]
    E --> F["6. Settled-State Frame Inspection (capture_frame)"]
    F --> G["7. Enqueue Render & Monitor Job (start_render, get_render_status)"]
```

### Step 1: Health Check & Project Workspace Initialization
Before creating nodes, check connected speech services to know whether word-level alignment is available:
1. Call `check_connected_services()`:
   - If `aligner.status === "connected"`, word-level speech anchors (`"triggerBy": "vo@word:<token>"`) are fully functional.
   - If `aligner.status !== "connected"`, stick to speech-relative offsets (`"triggerBy": "vo@start + 0.8s"`, `"until:vo@end"`).
2. Call `create_project`:
   ```json
   {
     "id": "explainer-quantum-v1",
     "title": "Quantum Computing Explained",
     "preset": "standard-1080p"
   }
   ```
   Presets available:
   - `"standard-1080p"`: 1920x1080 Landscape (16:9)
   - `"vertical-9-16"`: 1080x1920 Vertical (Reels / Shorts / TikTok)
   - `"square"`: 1080x1080 Square (Instagram / LinkedIn)
   - `"empty"`: Blank canvas
3. If the video uses narration, discover the live voice catalog for that
   project instead of hardcoding a voice:
   ```
   list_languages({ projectId })
   list_voices({ language: "en", projectId, query: "upbeat" })
   preview_voice({ text: "One sentence.", lang: "en", model: "<service:model>", voice: "<returned id>", projectId })
   ```
   **Ask the user to choose when they have not named a voice** (or the video needs
   several voices, e.g. one per language): present 3–5 candidates with `id`,
   `service:model`, gender and one line of character, recommend the tone-matched
   one, and wait before writing narrator nodes. Choose for them only when they
   delegate ("you pick", "any voice") or the run is non-interactive — then say
   which voice you used.
   Reuse the returned `narratorAttrs` in the narrator node. Narrators select
   voices with strict `model="service:model"` (or the project's
   `tts.defaultModel`); `list_languages` reports the owning service/model
   for each language.

### Step 2: The One Thing & Genre Starting Point (Examples)
Define one headline, one viewer task, and one concrete datum traveling hook → payoff.
Load the genre extension guide via `get_doc` (e.g. `get_doc(id: "agent/extensions/news-brief")` or `explainer`, `stem-lecture`, `business-data`, `promo-launch`, `coding-tutorial`, `vertical-short`, `recap-digest`, `saas-reel`). Then fill the `agent/storyboard` brief (title, viewer task, one datum, 3-7 chapters with visual proof per chapter, narration draft) and lock tokens + empty shells before story nodes.

**Genre Starting Points (Creative Defaults — Soft, remix freely; avoid default dark-blue/purple `#090d16` or full `pattern:grid` without a genre reason):**
- **`news-brief` (BBC / Reuters)**: Daylight `#F4F5F7` + Ink `#0F141C` + Crimson `#C8102E`, sharp corners, real `img` photos only (`0` AI images — Hard Rule), two-tier chyrons, `ticker`.
- **`explainer` (Vox / Kurzgesagt)**: Warm Paper `#F5EFE6` + Terracotta `#D94E28` + Cobalt `#1E56A0`, serif headings (`Fraunces`), bespoke `svg` vector diagrams, `compare` wipes, `callout` leader pins.
- **`stem-lecture` (3Blue1Brown / MIT)**: Forest Chalkboard `#122620` (Chalk `#FAF6EE`, Amber `#F59E0B`) or Textbook Ivory `#FAF7F0`, coordinate plots, `chart`, color-matched `math` RaTeX/LaTeX formulas.
- **`business-data` (FT / Economist)**: FT Warm Salmon `#FFF1E5` or Swiss Ivory `#F8FAFC` + Claret `#990F3D` / Teal `#0F766E`, `chart` (`area`, `line`, `bar`, `donut`), `table` with `progress`.
- **`promo-launch` (Apple Bento / Linear)**: Daylight Alabaster `#F7F7F5` or Carbon Matte `#0A0A0C` + International Orange `#FF4F00`, UI cards with `cursor`, product `img`, `camera` zoom.
- **`coding-tutorial` (Catppuccin / Gruvbox)**: Warm Espresso `#181825` + Peach `#FAB387`, architecture `svg` + live `rich-code` (`typing: true`) + pinned `terminal`.
- **`vertical-short` (Reels / TikTok / Shorts)**: Platform-safe cage ($y \in [180..1480\text{px}]$), high-contrast Acid Lime `#BEF264` on Charcoal `#111113`, giant Zone-2 visual centerpiece + Zone-3 karaoke `captions`.
- **`recap-digest` (Monocle / The Verge)**: Warm Stone `#F2EFE9` + `2px solid #111111` ink borders + Crimson `#E11D48`, top `progress` (`mode: "segmented"`) rail, giant `108px` item numerals (`01`–`04`), and right-hand proof frame.
- **`saas-reel` (Notion / Linear Vertical Reel)**: Warm Paper `#FBFBFD` + `pattern:dots`, Accent Orange `#EA580C`, `Caveat` + `Plus Jakarta Sans`, `<phone-frame>` mockups, lined paper registers, notification toasts, and `<mark>` highlights.

### Step 3: Upload Project Assets (Abundance: 15-20 candidates, use strongest 70%)
Upload any non-text visual centerpieces (real photos, company logos, background audio tracks, custom SVG icons) using `upload_asset`:
```json
{
  "projectId": "explainer-quantum-v1",
  "filename": "quantum-chip.png",
  "contentBase64": "<base64_encoded_png>"
}
```
The asset is automatically saved to `projects/explainer-quantum-v1/assets/quantum-chip.png` and is accessible in your project JSON via `"src": "assets/quantum-chip.png"`.

### Step 4: Modular Scenes Architecture & Staging ($ref)

> [!IMPORTANT]
> **Modular Scenes Threshold**:
> - **1 to 2 scenes with $\le 10$ nodes per scene**: Can remain inline within `project.json`.
> - **$\ge 3$ scenes OR any scene with $> 10$ nodes**: prefer modular scene files (recommended — avoids token truncation) (`scenes/01-hook.json`, `scenes/02-problem.json`, etc.) referenced via `"$ref"` in `project.json`.

#### Why Modular Scenes are Critical for Agents:
1. **Context Window & Output Token Protection**: Multi-scene broadcast videos with rich SVG vector graphics, typography, and animation keyframes quickly reach 800–2,000 lines of JSON. Inlining everything into one file risks output token exhaustion, syntax truncation, and bracket mismatches. Modular scenes keep individual scene files compact (50–150 lines).
2. **Surgical Iterative Patching**: When fixing Scene 2 or adjusting a narration token in Scene 3, use `write_project_file` or `patch_project_file` targeting **only** `scenes/02-problem.json`. The rest of the project is never modified or risked.
3. **Incremental Verification Gate**: You can write `scenes/01-hook.json`, run `validate_project`, and run `capture_frame(projectId, time: "scene-01-hook@75%")` to verify visual hierarchy and settled state before authoring subsequent scenes.
4. **Zero-Overhead Server Resolution**: You do **NOT** need any `split_project` or `bundle_project` MCP tools on the server! All server tools (`validate_project`, `inspect_timeline`, `get_duration`, `capture_frame`, `capture_strip`, `start_render`) automatically resolve and inline `$ref` files relative to the project workspace directory on-the-fly.

#### Step-by-Step Modular Authoring Pattern:

**Fast Path: Batch Stage Everything via `batch_write_project_files` (Recommended)**:
To avoid issuing multiple sequential HTTP tool calls and prevent connection timeouts, stage `project.json`, all scene files, and templates in a single round-trip:

```json
// batch_write_project_files
{
  "projectId": "explainer-quantum-v1",
  "files": [
    {
      "path": "project.json",
      "contentText": "{\n  \"version\": \"1.0\",\n  \"meta\": { \"title\": \"Quantum Computing\", \"width\": 1920, \"height\": 1080, \"fps\": 30 },\n  \"scenes\": [\n    { \"$ref\": \"scenes/01-hook.json\" },\n    { \"$ref\": \"scenes/02-problem.json\" }\n  ]\n}"
    },
    {
      "path": "scenes/01-hook.json",
      "contentText": "{\n  \"id\": \"scene-01-hook\",\n  \"duration\": \"6.5s\",\n  \"nodes\": [\n    { \"id\": \"vo\", \"tag\": \"narrator\", \"attrs\": { \"text\": \"Classical processors struggle with exponential combinations.\" } }\n  ]\n}"
    },
    {
      "path": "scenes/02-problem.json",
      "contentText": "{\n  \"id\": \"scene-02-problem\",\n  \"duration\": \"7.0s\",\n  \"nodes\": [\n    { \"id\": \"vo2\", \"tag\": \"narrator\", \"attrs\": { \"text\": \"Quantum bits leverage superposition.\" } }\n  ]\n}"
    }
  ]
}
```

Or stage individual files incrementally using `write_project_file`:

1. **Write the Root `project.json`** with executive metadata, fonts, global styles, and clean `$ref` pointers:
   ```json
   // write_project_file
   {
     "projectId": "explainer-quantum-v1",
     "path": "project.json",
     "contentText": "{\n  \"version\": \"1.0\",\n  \"meta\": {\n    \"title\": \"Quantum Computing Architecture\",\n    \"width\": 1920,\n    \"height\": 1080,\n    \"fps\": 30,\n    \"background\": \"#0b0f19\"\n  },\n  \"scenes\": [\n    { \"$ref\": \"scenes/01-hook.json\" },\n    { \"$ref\": \"scenes/02-problem.json\" },\n    { \"$ref\": \"scenes/03-solution.json\" },\n    { \"$ref\": \"scenes/04-payoff.json\" }\n  ],\n  \"overlays\": []\n}"
   }
   ```

2. **Author Each Scene as a Standalone File** in `scenes/<number>-<slug>.json`:
   ```json
   // write_project_file
   {
     "projectId": "explainer-quantum-v1",
     "path": "scenes/01-hook.json",
     "contentText": "{\n  \"id\": \"scene-01-hook\",\n  \"duration\": \"6.5s\",\n  \"background\": \"#0b0f19\",\n  \"transition\": {\n    \"type\": \"fade\",\n    \"duration\": \"0.5s\"\n  },\n  \"nodes\": [\n    {\n      \"id\": \"vo\",\n      \"tag\": \"narrator\",\n      \"attrs\": { \"text\": \"Classical processors struggle with exponential combinations.\" }\n    },\n    {\n      \"id\": \"stage\",\n      \"tag\": \"div\",\n      \"style\": { \"width\": \"100%\", \"height\": \"100%\", \"boxSizing\": \"border-box\", \"padding\": \"72px 112px\" },\n      \"children\": [\n        {\n          \"id\": \"headline\",\n          \"tag\": \"h1\",\n          \"content\": \"The Combinatorial Wall\",\n          \"style\": { \"fontSize\": \"72px\", \"fontWeight\": 800, \"color\": \"#f8fafc\" }\n        }\n      ]\n    }\n  ]\n}"
   }
   ```

3. **Optional Property Overrides on `$ref`**:
   Any properties declared on the reference object in `project.json` override the values in the external scene file:
   ```json
   {
     "$ref": "scenes/02-problem.json",
     "duration": "7.5s",
     "background": "#1e293b"
   }
   ```

4. **Reusable Templates**:
   When repeating UI components (e.g. `<metric-card>`, `<telemetry-row>`), stage them in `templates/<name>.json` using `write_project_file` and reference them as custom tags.
   ```json
   // write_project_file
   {
     "projectId": "explainer-quantum-v1",
     "path": "templates/metric-card.json",
     "contentText": "{\n  \"name\": \"metric-card\",\n  \"props\": {\n    \"title\": { \"type\": \"string\", \"required\": true },\n    \"value\": { \"type\": \"string\", \"required\": true }\n  },\n  \"root\": {\n    \"tag\": \"div\",\n    \"style\": { \"background\": \"#1e293b\", \"borderRadius\": \"12px\", \"padding\": \"24px\", \"display\": \"flex\", \"flexDirection\": \"column\", \"gap\": \"8px\" },\n    \"children\": [\n      { \"tag\": \"span\", \"content\": \"{{ props.title }}\", \"style\": { \"fontSize\": \"20px\", \"color\": \"#94a3b8\" } },\n      { \"tag\": \"span\", \"content\": \"{{ props.value }}\", \"style\": { \"fontSize\": \"48px\", \"fontWeight\": 700, \"color\": \"#f8fafc\" } }\n    ]\n  }\n}"
   }
   ```

### Step 5: Pre-Flight Validation & Timeline DAG Inspection
Never submit a render without validating:
1. Call `validate_project(projectId: "explainer-quantum-v1")`.
   - Inspect `errors` and `warnings`.
   - All errors MUST be fixed before rendering.
   - Inspect video boundary overflow warnings: the validator checks computed layouts and warns if any element exceeds the canvas (`[0, 0, width, height]`).
   - Address any timing anomalies (e.g. overlapping `'narrator'` nodes, out-of-range word offsets).
2. Call `inspect_timeline(projectId: "explainer-quantum-v1", frames: true)`.
   - Verifies scene start/end intervals, narration durations, and total frame counts.

### Step 6: Settled-State Keyframe Audit Gate
Visual inspection is mandatory before triggering long encodes:
1. Call `capture_frame`:
   ```json
   {
     "projectId": "explainer-quantum-v1",
     "time": "scene-1@75%"
   }
   ```
   Always sample at **settled timestamps** (`scene_id@75%` or `vo@word:target~end + 0.6s`), not during entrance fades at `0.1s`.
   - **Direct Image Inspection**: `capture_frame` and `capture_strip` return the rendered PNG/WebP base64 image content block directly in the response (`returnImage: true` by default). You can immediately review the visual frame in your context without an extra `read_project_file` turn.
   - If elements exceed the stage, `capture_frame` also returns boundary overflow diagnostics in `warnings`.
2. Verify:
   - Visual Centerpiece example: one bold anchor (~45%+) so strips differ; text-only grids tend to read flat.
   - Text does not wrap awkwardly or overlap.
   - Contrast and typography conform strictly to the chosen genre.

### Step 7: Enqueue Render & Monitor Job
Once validated and visually audited:
1. Call `start_render`:
   ```json
   {
     "projectId": "explainer-quantum-v1",
     "fps": 30,
     "encoder": "auto",
     "crf": 18
   }
   ```
   Returns `jobId: "job_a1b2c3d4"`.
2. Poll `get_render_status(jobId: "job_a1b2c3d4")` periodically until status reaches `"completed"` or `"failed"`.
3. When completed, the video is ready at `videoUrl` (e.g. `/artifacts/job_a1b2c3d4/quantum_computing_explained.mp4`).

---

## 3. Engine Invariants (hard) + Creative Examples (soft)

Recipes in `motion-recipes`, `spec 1b/2b`, `vertical-short`, `storyboard`, `story-and-pacing S6` are examples (hero dock, incremental reflow, param-driven `svg` step/draw/highlight, camera/compare/counter/float, chapter/subscene beats every 3-4s). Pick what serves the beat. Outcomes to pass: Frame 0 composed, validate 0/0, distinct strips, 2s-apart frames differ outside captions, `@30%` fewer cards than `@75%` for builds, every visual proves its sentence (self-critique 3 weakest frames, swap/split/cut), CTA holds 3s+.

## 3b. Critical Engine Invariants & Authoring Rules

1. **camelCase JSON Only**:
   - Node attributes, tag names, and style properties use camelCase: `fontSize`, `boxSizing`, `backgroundColor`, `borderRadius`, `alignItems`, `justifyContent`.
   - Kebab-case in JSON objects is rejected by the validator.
2. **Mandatory Time Units**:
   - Always supply units: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"`, or `"0"`. Bare numbers like `2.5` or `10` are parsed as node ID references!
3. **Box Sizing Contract**:
   - Always include `"boxSizing": "border-box"` when specifying `width: "100%"` or `height: "100%"` alongside `padding` or `border`.
4. **Visual Centerpiece Example (~45%+):**
   - Example: text-only bullet slides tend to underperform — prefer a photo/diagram/chart/compare/code anchor.
   - Examples of anchors: real `img` photo with Ken Burns push-in, declarative `<diagram>` / `<flow>` (`layered`, `stack`, `sequence`, `waterfall`, `mindmap`, `radial`), rich multi-element `svg` vector diagram ($\ge 8$ shapes), `chart`, `compare` before/after wipe, live typing `rich-code`, or `math` derivation.
5. **Real-World Photos & Authenticity**:
   - For news/history/real figures: prefer real photos (no AI-generated imagery).
   - Download authentic public-domain or Wikimedia Commons photos, verify they are $>5\text{ KB}$, and always provide a `PHOTO:` / `SOURCE:` attribution credit.
6. **Word-Level Speech Synchronization**:
   - Example: bind dynamic entrances, color highlights, camera zooms, and chart rollups to speech via `vo@word:<token>`.
   - Avoid hardcoded timestamps where possible — they break when tempo shifts.
7. **Typography Floors**:
   - Hero headlines: `68–96px` (maximum 2 lines).
   - Section headers: `48–60px`.
   - Body copy: $\ge 28\text{px}$.
   - Card captions & table cells: `22–26px`.
   - Max 3 font sizes per scene.
8. **Displaying Code Snippets (`raw: true`)**:
   - When displaying J2V templates, Rhai hooks, or reactive code containing `{{ ... }}` or `={{ ... }}` inside `rich-code`, `code`, or `terminal`, set `"attrs": { "raw": true }` (or `"raw": true` at node root).
   - This instructs the template engine to treat the code content as literal verbatim text, avoiding accidental Rhai template expansion errors.
9. **Video Boundary Containment & Intentional Overflow (`allowOverflow: true`)**:
   - All visual elements should stay strictly within canvas dimensions (`[0, 0, width, height]`).
   - The engine automatically emits overflow warnings during `validate_project`, `capture_frame`, `capture_strip`, and rendering if elements bleed beyond the canvas edges (e.g. `exceed video boundary (1920x1080) on right (overflows by 80px)`).
   - If an edge bleed is intentional (e.g. ambient background glows, decorative backdrop shapes, or oversized full-bleed imagery), set `"allowOverflow": true` (or `"attrs": { "allowOverflow": true }`) on the node, or wrap the elements in an in-bounds container with `"style": { "overflow": "hidden" }`.

---

## 4. Reusable Templates & Rhai Scripting

When creating dynamic data visualizations, counters, sine motion, or reusable components:
- Stage custom component definitions in `templates/<name>.json` using `write_project_file`.
- Reference custom tags directly in `project.json` (e.g. `<metric-card title="Revenue" value="$4.2M" />`).
- For frame-reactive scripts, write Rhai hooks into `scripts/<name>.rhai` using `write_project_file`.
- Read embedded documentation guides via `get_doc("agent/templates")` and `get_doc("agent/frame-dynamics")` for detailed scripting APIs and slot mechanics (remembering to ignore CLI references).
