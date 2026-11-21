# Step 3: Compose in J2V

Translate `brag-plan.md` directly into a modular J2V project. Skip generic J2V brainstorming or `SPEC.md` interviews: `brag-plan.md` is the creative contract.

## Tool Access (Remote MCP First, Local MCP / CLI Fallback)

- **Remote J2V Render Server (default)**: Use `check_connected_services`, `create_project`, `list_assets`, `upload_asset`, `batch_write_project_files`, `write_project_file`, `patch_project_file`, `get_doc`, `validate_project`, `inspect_timeline`, and `get_duration`. Address the project by `projectId`.
- **Local `j2v mcp` server (different tool set)**: It exposes `validate_project`, `inspect_timeline`, `get_duration`, `capture_frame`, `capture_strip`, `render_video`, the docs/icon/template/SFX discovery tools — but **not** `create_project`, `upload_asset`, `patch_project_file`, `start_render`, `get_render_status`, or `check_connected_services`. Address the project by `projectPath` (or inline `project`). If `create_project` is missing from the tool list, you are on this server: write files directly and render with `render_video` (synchronous), not `start_render`.
- **Local `j2v` CLI (fallback)**: Write files directly in `<output-dir>/composition/` and invoke `j2v validate`, `j2v inspect`, `j2v duration`, `j2v voices`, `j2v assets preview-voice`, `j2v frame`, `j2v strip`, and `j2v render`.

When the local MCP/CLI path is active, skip `check_connected_services`; use `j2v voices -l <lang>` and `j2v assets preview-voice` to confirm a voice, or set `"tts": {"align": {"mode": "estimate"}}` while iterating.

## 1. Initialize Workspace and Stage Assets

1. If `--voice` is enabled, check alignment availability first:
   - **Remote server**: call `check_connected_services()`. If `aligner.status === "connected"`, use word-level anchors (`vo@word:<token>`).
   - **Local MCP / CLI**: there is no `check_connected_services`; use `j2v voices -l <lang>` + `j2v assets preview-voice`, or iterate offline with `"tts": {"align": {"mode": "estimate"}}`.
   - If word-level alignment is unavailable, use speech-relative offsets (`vo@start + 0.8s`, `until:vo@end`) or `"align": {"mode": "estimate"}` for iteration.

2. Create the workspace:
   - **Remote server**: call `create_project` with the format preset.
   - **Local MCP / CLI**: create `<output-dir>/composition/` yourself; there is no `create_project`.
   - `landscape`: `"preset": "standard-1080p"` (`1920x1080`)
   - `vertical`: `"preset": "vertical-9-16"` (`1080x1920`)
   - `square`: `"preset": "square"` (`1080x1080`)

3. Stage assets into the project workspace:
   - Audio files are bundled directly in `<skill-dir>/assets/sfx/` (241 48kHz stereo WAV files) and `<skill-dir>/assets/music/` (5 MP3 tracks with beat cues in `cues/`).
   - Consult `<skill-dir>/assets/sfx/sfx-analysis.md` to select low/medium high-frequency risk SFX.
   - Consult `<skill-dir>/assets/music/cues/<track-stem>.music-cues.md` or `.json` to align reveal moments to beat cues.
   - Stage ONLY the specific chosen audio files into the project workspace's `assets/` directory (via `upload_asset(projectId, filename, contentBase64)` for the remote server, or a normal file copy for local MCP/CLI — `Copy-Item` on Windows, `cp` on macOS/Linux) so they resolve via `"src": "assets/<filename>"`. Do not copy all 200+ audio files into a single project.
   - Upload any real project visuals (brand logo SVG/PNG, UI screenshots) into `assets/`.
   - If external audio files are unavailable, use J2V's built-in procedural SFX fallback from `references/audio.md`.

## 2. Stage Modular Scenes (`$ref`)

When the storyboard has 3 or more scenes (almost every brag video), split scenes into standalone files. On the remote server stage them in one round-trip with `batch_write_project_files`; on local MCP/CLI write them directly:

- `project.json`: `version: "1.0"`, `meta` (`title`, `width`, `height`, `fps: 30`, `background`), `fonts`, `variables` (exact project palette tokens), optional `audio` (music bed), optional `tts` (only when `--voice` is on), and `scenes: [{ "$ref": "scenes/01-hook.json" }, ...]`.
- `scenes/01-hook.json`, `scenes/02-reveal.json`, `scenes/03-flow.json`, `scenes/04-outro.json`: compact, independently patchable scene JSON files.
- `templates/<component>.json` (optional): reuse repeated cards, metric pills, or profile items using J2V Rhai templates (`{{ prop }}` load-time expansion).

## 3. Mapping Brag Visual Moments to J2V Nodes

Use J2V's native visual primitives so the video looks like a crafted product demo, not a slide deck:

- **Working app UI**: Styled `div` OS/browser window (`borderRadius: "20px"`, `overflow: "hidden"`, window dots + URL bar) containing real product UI + root-level `cursor` node + `camera` node zooming (`1.0 -> 1.12`) onto the result. Clicks must be waypoint events — a root-level `action` is ignored:
  ```json
  { "tag": "cursor", "attrs": { "waypoints": [
    { "time": "0s", "target": "#cta", "anchor": "center" },
    { "time": "1.5s", "action": "click", "clickDuration": "0.4s" }
  ] } }
  ```
- **CLI / Developer tool**: `rich-code` with `"typing": true`, or a `terminal` with a `commands` script (terminals type their commands automatically via `typingSpeed`; `typing: true` is a `rich-code` attribute, not a `terminal` one). Pair with `keyboard/keypress-*.wav` or procedural `"sfx": "typing", "syncTo": "<node-id>"`. Set `"raw": true` whenever displayed code contains `{{ }}` or `={{ }}`.
- **Before / After transformation**: `compare` split-slider node animating `attrs.position` from `0.15` to `0.85`.
- **Live numbers / metrics**: `counter` node with `rollDuration: "1.0s"`, `progress` bar, or `chart` (`bar`, `line`, `area`, `donut`).
- **Custom brand graphics**: Multi-element `svg` vector diagrams or vendored icons (`search_icons` / `get_icon` -> `icon` node).
- **Audio-reactive subtle motion**: When music is active and tone permits, use J2V Rhai `={{ }}` or `onFrame` reading `audio` to subtly breathe a hero glow, backdrop halo, or card scale (never raw equalizer bars unless the product is an audio app). `audio.*` is zeroed unless the reactive node opts in with `"attrs": {"audioSrc": "assets/music/<track>.mp3"}` (project-relative) or `"attrs": {"audioId": "<audio-or-narrator-node-id>"}` — set one of those on the node whose style/attrs the expression drives.

For exact node attributes or animation names, call `get_doc` (for example `agent/extensions/promo-launch`, `agent/nodes/interactive-and-cues`, `agent/animation-and-transitions`, or `agent/frame-dynamics`) rather than guessing.

## 4. Voiceover Rules (Opt-In Only: `--voice`)

When `--voice` is OFF (default):

- Do NOT add `narrator` nodes, `tts` config, `captions`, or sidechain ducking. Keep the video 100% visual + music + SFX.

When `--voice` is ON:

- Add one `narrator` node per scene inside `scene.nodes[]` (never at project root).
- Pick the provider explicitly. For Supertonic voices (`M1`-`M5`, `F1`-`F5`), set `"tts": {"defaultService": "supertonic"}` so the router does not send `M1` to Sarvam. For Indic languages, route by language: `"tts": {"defaultService": "supertonic", "languages": {"hi-IN": "sarvam"}, "sarvam": {"model": "bulbul:v4-flash"}}` and use a voice returned by `j2v voices -l hi-IN` (Sarvam does not accept `M1`). Verify one line with `preview_voice` / `j2v assets preview-voice` before wiring the full script.
- Anchor visual beats to `vo@word:<token>` (verify exact tokens with `inspect_narrator_tokens` if punctuation or duplicate words appear; disambiguate duplicates with `#1`, `#2`, `#last`).
- Keep total duration strictly within **15-25 seconds** (or `--duration`). Check `get_duration` after wiring narrators; if speech overruns 25s, tighten the script instead of stretching the video.
- Enable sidechain ducking on the music bed (`"ducking": {"depth": 0.15, "attack": 0.3, "release": 0.8}`).
- For `vertical` (9:16) with `--voice`, add `captions` in the safe lower zone (`y` between `180px` and `1480px`) bound to the narrator: `"attrs": {"audioId": "<narrator-id>", "wordHighlight": true, "maxLines": 2}`. Without `audioId` (or explicit `cues`) captions render nothing. Keep captions OFF by default on 16:9 landscape unless the scene is quote-driven.

## 5. J2V Engine Invariants

Verify every file obeys these engine rules:

- **camelCase only** for all style keys and attributes (`fontSize`, `backgroundColor`, `borderRadius`, `boxSizing`, `justifyContent`, `alignItems`).
- **Visible text uses `content`**: Put on-screen copy in `content` on `h1`/`p`/`span`/`label` nodes. Released J2V builds render only `content`; `attrs.text` is for `narrator` scripts, `callout`, and `qrcode`. Current `main` also accepts `attrs.text` as a fallback, but `content` is portable to older servers.
- **Explicit time units** on all durations, starts, and delays (`"2.5s"`, `"400ms"`, `"0"`).
- **Box sizing**: Include `"boxSizing": "border-box"` on every container combining `width: "100%"` or `height: "100%"` with `padding` or `border`.
- **Safe easings**: Use named easings (`easeOutCubic`, `easeOutQuart`, `easeInOutCubic`) for node animations and transitions. Springs (`spring(220, 14)`) are for node animations only - a spring on a scene `transition` triggers an overshoot warning. On released J2V 0.1.10 / 0.1.11 builds, avoid `cubic-bezier(0.16, 1, 0.3, 1)` because the validator misparses its args as spring stiffness and emits a clamp warning; current `main` fixes that false positive, so prefer `easeOutCubic` only for compatibility with older servers.
- **Typography floors**: Hero headlines `68-96px` (max 2 lines), section headers `48-60px`, body copy `>= 28px`, card captions `22-26px`. Max 3 font sizes per scene.
- **Boundary containment**: Keep all readable elements inside canvas bounds. Mark intentional full-bleed glows or backdrops with `"allowOverflow": true` or wrap in `"overflow": "hidden"`.
- **Performance**: Animate paint-only `transform` and `opacity` rather than layout properties (`width`, `height`, `margin`).

## 6. Grounding Factual Claims Audit

`validate_project` checks syntax and layout, not truth. Before moving to Step 4, audit every line of on-screen text and narration:

- **Must be grounded in the project**: Product name, numbers, metrics, benchmarks, feature claims, CLI flags, URLs, and quotes. If the repo does not say "10x faster", delete it and quote what the repo actually says.
- **Free to invent**: Framing, hooks, tone, transitions, and comedic setup that do not assert unverified product facts.

## Pre-Delivery Self-Review Gate

Run `validate_project(projectId)` and `inspect_timeline(projectId, frames: true)`:

- `validate_project` returns **0 errors and 0 warnings** (including 0 boundary overflow warnings).
- Total duration is **15-25 seconds** (or matches `--duration`).
- At least one scene shows real product UI, working flow, CLI/code output, or verbatim copy.
- All factual claims are grounded in project files.
- Reading-time floor is respected on every readable line.
