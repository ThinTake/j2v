---
name: j2v-brag
description: Turn the current project, app, or website into a short (15-25s), polished, shareable launch video using J2V (remote MCP server or CLI), with TTS narration on by default, music, SFX, word-synced motion, captions, and share copy. Use when the user says "/brag", "let's brag about this", "make a launch video", "turn this project into a video", "create a brag video", or wants to showcase what they built with J2V. Reads project code directly with no live URL or screenshots required.
---
# J2V Brag

You built it. Now let's brag about it with J2V.

`j2v-brag` turns a project codebase, app, or website into a tight 15-25 second launch video rendered through the J2V engine (remote J2V MCP server first, `j2v` CLI fallback), complete with product-specific visuals, J2V TTS narration (on by default, `--no-voice` to disable), the bundled Brag CC0 SFX library (with J2V procedural SFX fallback), bundled CC BY 4.0 music beds with beat-sync cues, a best-frame poster, and tone-matched share copy.

The skill bundles a curated local audio library directly inside `<skill-dir>/assets/` (241 48kHz stereo WAV sound effects, 5 upbeat music tracks, metadata analysis in `assets/sfx/sfx-analysis.md`, and beat-sync cue presets in `assets/music/cues/`).

## When to Use

- The user invokes `/brag` or asks to "brag about" a project, app, CLI, or website.
- The user wants a short launch video, promo teaser, or product showcase built directly from source code using J2V.
- The user wants shareable social video formats (16:9 landscape, 9:16 vertical, or 1:1 square) plus ready-to-post launch copy.

## Parsing the Invocation

Parse natural language and optional flags before inspecting the project:

| Option | Values | Default |
| :--- | :--- | :--- |
| `--tone` | Preset or freeform creative direction | inferred from project |
| `--format` | `landscape`, `vertical`, `square` | `landscape` |
| `--duration` | Target seconds (e.g. `20`) | auto (15-25s) |
| `--no-music` | Flag | music on |
| `--no-sfx` | Flag | sfx on |
| `--title` | String | inferred from project |
| `--voice` | Flag (explicitly enable J2V `narrator` TTS) | narration on |
| `--no-voice` | Flag (disable narration) | - |
| `--lang` | Language code (e.g. `en`, `hi-IN`) | `en` |

Canvas presets at 30fps:

- `landscape` -> J2V preset `standard-1080p` (`1920x1080`)
- `vertical` -> J2V preset `vertical-9-16` (`1080x1920`)
- `square` -> J2V preset `square` (`1080x1080`)

Narration is **on by default**. Wire one `narrator` node per scene beat, preview a voice before writing the full script, and use `--no-voice` only when the user asks for a music-only cut or no TTS provider is reachable. Never leave `narrator` nodes without real voice audio in a final render. See `references/narration.md` for service/model selection, voices, word anchors, captions, and fallbacks.

Tone can be one of seven presets (`default`, `polished`, `yc-parody`, `chaotic`, `deadpan`, `cinematic`, `app-store`) or a freeform creative direction (for example, "fake Series A launch from 2016" or "museum exhibit"). Map freeform direction to the nearest preset for pacing while preserving the user's exact phrasing in the plan.

## Output Workspace

Choose a consistent project slug and output location at the start of the run:

- **Remote J2V MCP Server**: Create a workspace with `create_project` using a unique slug such as `brag-<project-slug>` (append a `YYYYMMDD-HHmmss` suffix if a project with that ID already exists or the user wants a new run without overwriting).
- **Local Files / CLI**: Write `brag-plan.md`, `share-copy.txt`, and local outputs under `brag-output/` (or `brag-output-YYYY-MM-DD-HHmmss/` if `brag-output/` already exists).

## Workflow

Execute these four steps in order. Do not skip gates.

### Step 1: Inspect the Project

Read `references/step-1-inspect.md`.

Scan the project codebase (README, routes, UI components, styles, tokens, assets, and CLI/API entrypoints) to extract real product copy, visual identity, and an actual user flow.

**Gate**: You can answer all 9 questions in the brag planning rubric from real project files.

### Step 2: Plan and Storyboard

Read `references/step-2-plan.md`, `references/tones.md`, and `references/narration.md`.

Write `brag-plan.md` answering the rubric, committing to one specific creative angle, selecting the tone, and detailing the beat-by-beat storyboard (scenes, copy, visual proof, timing, transitions, and audio intent).

**Gate**: `brag-plan.md` exists with a full storyboard whose scene durations sum to 15-25 seconds (or the user's explicit `--duration`), a voiceover script unless `--no-voice`, and anchor words for visual reveals. Every factual product claim is grounded in the codebase.

### Step 3: Compose in J2V

Read `references/step-3-compose.md`, `references/audio.md`, and `references/narration.md`.

Build the J2V project using the remote J2V MCP server tools (`create_project`, `list_assets`, `upload_asset`, `batch_write_project_files`, `write_project_file`). If `create_project` is not in the tool list you are on the local `j2v mcp` server (which has `validate_project`/`capture_*`/`render_video` but no project/asset/render-queue tools): write files directly with those tools or the local `j2v` CLI, using `projectPath` instead of `projectId`.

- `j2v-brag` owns the product angle, storyboard, tone, copy, and audio direction. Skip any generic J2V brainstorming or `SPEC.md` interview; `brag-plan.md` is the creative contract.
- Use modular scene files (`scenes/01-hook.json`, `scenes/02-reveal.json`, etc.) referenced via `$ref` in `project.json` whenever there are 3 or more scenes.
- Audio assets are bundled in `<skill-dir>/assets/sfx/` and `<skill-dir>/assets/music/`. They are not pre-staged on the server. Stage ONLY the specific chosen audio files into the project workspace (`upload_asset` on the remote server, or a normal file copy on local MCP/CLI — `Copy-Item` on Windows, `cp` on macOS/Linux) rather than copying all 200+ files per video.
- Prefer the bundled Brag CC0 SFX (`assets/sfx/{interface,impact,casino,ui,keyboard}/...` in 48kHz WAV) and music cues; fall back cleanly to J2V's built-in procedural SFX (`pop`, `click`, `typing` with `syncTo`, `swoosh`, `whoosh`, `riser`, `thud`, `chime`) when external audio files are absent.
- **Narration (default on)**: if the user has not named a voice (or the video needs more than one), **ask them to choose** — offer 3–5 `list_voices` candidates with id, gender and character, recommend one, and wait (see `references/narration.md` §1a). Then discover/preview via `list_languages` → `list_voices` → `preview_voice` (MCP), or `j2v voices -l <lang> --project project.json` + `j2v assets preview-voice --model <service:model> --project project.json` (CLI). Pin `model="service:model"` on each narrator (or `tts.defaultModel` **and** `tts.defaultVoice` in `project.json`), add one `narrator` node per scene beat, and anchor visual reveals to `@word:<token>` (or speech-relative offsets if the aligner is offline). Use `until:vo@end + 0.4s` for scene durations. Vertical captions must bind `"audioId": "<narrator-id>"` or they render nothing. If no provider is reachable, fall back to `--no-voice` and tell the user; do not ship silent narrator nodes.

**Gate**: `validate_project` (or `j2v validate`) passes with 0 errors and 0 warnings; `get_duration` / `inspect_timeline` confirms total duration is within 15-25s (or `--duration`); and narration is wired with a voice the user chose or approved (or deliberately disabled with `--no-voice`).

### Step 4: Audit, Render, and Deliver

Read `references/step-4-deliver.md`.

1. Run `capture_strip` and settled-state `capture_frame` checks (`scene-id@75%`) to verify visual hierarchy, contrast, readability, and zero layout clipping.
2. Enqueue the render via `start_render` (`fps: 30`, `encoder: "auto"`, `crf: 18`) and poll `get_render_status` until completed on the remote server; on local `j2v mcp` use `render_video` (synchronous), or run `j2v render` locally.
3. Confirm the final render actually contains voice audio (not just music) when narration is on; check the narrator schedule and the muxed audio. Capture the strongest settled beat as the poster image (`brag.jpg` via `capture_frame`). In local CLI/FFmpeg workflows, also bake `brag.jpg` as frame 0 of `brag.mp4` so idle thumbnails on Slack, X, and Discord show the poster.
4. Write `share-copy.txt` (1-3 tone-matched sentences, postable as-is) and present the video, poster, and share copy to the user.

**Gate**: Final video renders cleanly, voice audio is confirmed when narration is on, best-frame poster is captured, and `share-copy.txt` is written.

## Tone System

Seven presets ship in `references/tones.md`. Presets are starting points, not rigid limits.

| Tone | Energy | One-liner |
| :--- | :--- | :--- |
| `default` | Playful, clean, postable | The good-vibes default |
| `polished` | Serious, elegant | For projects that are not jokes |
| `yc-parody` | Deadpan startup energy | Fake seriousness applied to absurd projects |
| `chaotic` | Fast, loud, aggressive | Over-the-top and unhinged |
| `deadpan` | Calm, dry, understated | The joke is that nothing is a joke |
| `cinematic` | Dramatic, trailer-scale | Big motion, bigger claims |
| `app-store` | Smooth, feature-card clean | Corporate but not boring |

## Creative Laws

These apply to every brag video regardless of tone:

- **Short.** 15-25 seconds. Not one second more without an explicit `--duration`. Narration does not extend the window.
- **Readable.** High pace comes from snappy motion and cuts, never from flashing text off screen. Hold short labels ~0.8s settled; hold sentences ~0.3s per word (minimum ~1.2s). Fast-in, then hold.
- **Specific.** The video must feel built for this exact project, not any SaaS template.
- **Show the thing.** At least one centerpiece scene must show actual product UI, working user flow, CLI/code output, or real copy. If the app displays data about real people (messages, contacts, customer, health, or finance records), use obviously placeholder records rather than real database rows or exports.
- **No generic SaaS language.** Phrases like "Streamline your workflow" or "Supercharge productivity" are banned. Use the project's actual claims and voice.
- **The hook is everything.** The first 2-3 seconds earn the rest of the video. Plan the hook first.
- **Funny earns its place.** Humor comes from the product's real premise or specificity, not from trying too hard.

Starting shape (adapt freely):

`Hook (2-3s) -> Reveal (2-4s) -> 2-3 sharp highlights (5-12s) -> Punchline/outro (2-4s)`

## Gotchas

- **camelCase JSON only**: J2V rejects kebab-case style keys (`font-size` fails; use `fontSize`, `backgroundColor`, `borderRadius`, `boxSizing`).
- **Mandatory time units**: Always write `"2.5s"`, `"500ms"`, `"90f"`, or `"0"`. Bare numbers are parsed as node IDs.
- **Easing warning trap**: On released J2V 0.1.10 / 0.1.11 builds, avoid `cubic-bezier(0.16, 1, 0.3, 1)` (the validator misparses its args as spring stiffness and emits a clamp warning); use named easings like `easeOutCubic`. Current `main` fixes that false positive, so cubic-bezier is safe once the fix ships. Springs (`spring(220, 14)`) are fine on node animations, but a spring on a scene `transition` triggers an overshoot warning — use `easeInOut` / `easeOut` there.
- **Visible text goes in `content`**: Put on-screen copy in `content` on `h1`/`p`/`span`/`label` nodes. Released J2V builds render only `content`; `attrs.text` is for `narrator` scripts, `callout`, and `qrcode`. Current `main` also accepts `attrs.text` as a fallback, but `content` is the portable form.
- **Directional transitions only**: `slide` and `wipe` are invalid and fail validation. Use `slideLeft`/`slideRight`/`slideUp`/`slideDown`, `wipeLeft`/`wipeRight`/`wipeUp`/`wipeDown`, or `diagonalWipe`.
- **Cursor clicks need waypoints**: A root-level `cursor` `action: "click"` is ignored. Put the click in `attrs.waypoints` with `{"time": "...", "action": "click", "clickDuration": "0.4s"}`.
- **Captions need a source**: `captions` renders nothing without `"attrs": {"audioId": "<narrator-id>"}` (or explicit `cues`).
- **Narration is on by default**: Wire `narrator` nodes unless the user passed `--no-voice`. A brag video without voice should be a deliberate choice, not the default.
- **Pin the TTS model**: Set `model="service:model"` on each narrator (or `tts.defaultModel` + `tts.defaultVoice` in `project.json`). A machine-global default otherwise wins over an unpinned narrator. Discover/preview voices with `--project project.json`.
- **No silent narrator nodes**: If TTS preview fails, switch providers or use `--no-voice`. `align.mode=estimate` gives timing but no voice audio — never use it for the final render.
- **Audio-reactivity needs an opt-in**: `audio.*` is zeroed unless the reactive node sets `"attrs": {"audioSrc": "assets/music/<track>.mp3"}` or `"audioId": "<node-id>"`.
- **Local MCP is not the remote server**: `create_project`, `upload_asset`, `start_render`, `get_render_status`, and `check_connected_services` only exist on the remote server. On local `j2v mcp`, use `projectPath` + `render_video`; `create_project` missing from the tool list is the signal.
- **Code snippets with braces**: Set `"raw": true` on `rich-code`, `code`, or `terminal` nodes displaying `{{ }}` or `={{ }}` so the Rhai engine treats them verbatim.
- **Ungrounded claims**: `validate_project` checks layout and syntax, not factual truth. Verify every stat, name, and feature claim on screen exists in the project files.
