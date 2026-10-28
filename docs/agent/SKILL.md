---
name: j2v-video-author
description: Author broadcast-quality videos with the J2V JSON-to-Video engine. Use this skill whenever the user mentions video, launch video, explainer, promo, social clip, vertical short, ad, narration, voiceover, timeline, J2V, project.json, scenes, animation, captions, charts, code walkthrough, or needs to validate, strip, frame, or render a video — even if they don't say J2V explicitly.
---

# J2V Video Author

Describe the video as JSON (scenes, nodes, styles — like HTML/CSS) and J2V renders broadcast MP4. No browser, no headless Chrome. Narration drives the clock: anchor visuals to speech with relative time expressions, never hardcoded timestamps.

> Single-source docs: every guide lives inside the `j2v` binary and is served by
> docs tools. **Prefer the tools over guessing.** If MCP tools are available, use
> `search_docs` / `get_doc` / `list_nodes` / `get_node` / `search_styles`.
> Otherwise use the CLI: `j2v docs search …`, `j2v docs show …`, `j2v nodes …`,
> `j2v styles …`. Run `j2v docs list` for the full catalog.

## Tool Access (MCP first, CLI fallback)

- If MCP tools are available (`validate_project`, `capture_frame`, `search_docs`, …), prefer them — no shell needed.
- Otherwise use the `j2v` CLI. Resolve it in this order: `J2V_BIN` env var if set → `j2v` on `PATH` → `./j2v` / `./j2v.exe` next to the project. Never hardcode install paths.
- PowerShell: `PATH` commands run directly (`j2v validate …`); env-var paths need `&` (`& $env:J2V_BIN validate …`).
- Put all scratch outputs (strips, frames, test renders) in `.j2v/` (create it if missing).

## The 7-Step Loop (follow in order)

1. **The One Thing.** One headline, one viewer doing one real task, one concrete datum traveling hook → payoff. Pick format: `1920x1080` landscape or `1080x1920` vertical, duration budget.
2. **Three Storylines (words only, no JSON yet for >15s videos).** Propose A (direct), B (metaphor/medium-driven), C (bold). Each: first 2s + beat chain + look + voice in 1 line each. Wait for pick.
3. **Director SPEC.** Convert adjectives to numbers — `search_docs "SPEC"` / `get_doc agent/spec`. Write hexes, px + % of H, easings, damping ratios. Enforce BANNED defaults.
4. **Speech-first timing.** Write narration script first — one narrator node per idea (a full sentence or two), natural punctuation doing the dramatic work. Sync to individual words, never split the narrator: `start: "vo@word:engine#2~end + 0.2s"`, `duration: "until:vo@word:done~end"`. Details: `get_doc agent/sound-and-voice` + `get_doc agent/project-schema`.
5. **Layout & composition.** Flexbox/grid layout + specialized nodes (code, charts, tables…). Persistent branding in root `overlays: []`. Node cheatsheets: `list_nodes`, then `get_node <name>`.
6. **Motion & mix.** Asymmetric easings (exits 40–50% shorter), overlap 30–50%, stagger, reading holds. Music `0.14–0.2` under voice `1.0`. Details: `get_doc agent/motion-recipes`.
7. **Verification gate (mandatory).** `validate` → `strip` → `frame` → `render`. Full checklist: `get_doc agent/review-and-qa`. Never deliver unvalidated JSON.

For clips <10s or single-fix tasks, steps 2–3 collapse to a 5-line mini-SPEC. All other steps stay.

## Contract Rules

- camelCase JSON only. `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`.
- Time values in JSON **require units**: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"` (or `"0"`). A bare number is read as a node id, not seconds. Timecodes (`01:23.45`) work only in CLI `-t` selectors, never in JSON.
- Word anchors (`vo@word:engine#2~end`) target `<narrator>` nodes only, and work in `start`, `duration` (`until:`), `triggerBy`, and animation triggers. A bare `word:the` occurring multiple times is a validation error — disambiguate with `#2`, `#last`, a quoted phrase, or an index (`word:12`). Never chop narration into per-line nodes for timing; keep one narrator node per idea and anchor to its words.
- Style objects are strictly camelCase (`{"fontSize": "24px"}`). Kebab-case (`font-size`) is valid only when `style` is written as a CSS string (`"style": "font-size: 24px;"`).
- Sizing defaults to `content-box` (like CSS): `width`/`height` set the content box; padding and borders grow the painted box. Never combine `width: "100%"` with horizontal `padding` — it overflows; use `boxSizing: "border-box"` for full-bleed padded panels. Details: `search_styles "box sizing"` / `get_doc agent/css-styles`.
- Visual nodes default to scene end if no end given. Overlay nodes with no timing span the whole video.
- Never use CSS `@keyframes`, `transition:`, or other web-only properties. Never animate opacity with springs.
- Typography floors: hero 4–9% of H, body ≥2.6% (28px @1080p), max 6 words/hero line, 90% action-safe / 80% title-safe. Details: `search_docs "typography scale safe zones"`.
- BANNED by default: dark void + floating neon orbs, text drifting while read, 3 generic rounded cards in a row, identical slide-ups everywhere, docked corner logo. Full list: `get_doc agent/spec`.

## CLI Dispatch

```powershell
New-Item -ItemType Directory -Force -Path .j2v | Out-Null
j2v validate project.json --json          # must be 0 errors, 0 warnings
j2v duration project.json --json
j2v inspect project.json --json
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png
j2v frame project.json -t "scene_id@50%" -o .j2v/spot.png
j2v frame project.json -t "vo@word:engine" -o .j2v/word.png  # jump to a spoken word
j2v inspect project.json --timings --json   # word tables (estimated:true = heuristic)
j2v render project.json -o .j2v/final.mp4  # --alpha needs .webm + transparent bg
j2v patch project.json -p '[{"op":"replace","path":"/meta/title","value":"X"}]' --dry-run
j2v voices -l en --json                   # TTS voices for a language
```

Docs tools (same knowledge as MCP, for when MCP is unavailable):

```powershell
j2v docs list                             # full embedded docs catalog
j2v docs search "word anchor" --top-k 5   # ranked excerpts, no guessing
j2v docs show agent/spec                  # a full guide, chunked
j2v docs show reference/css-styles --section "flexbox" --max-chars 4000
j2v nodes list                            # node-group catalog
j2v nodes show media                      # one node group, chunked
j2v styles search "border radius"         # CSS property help without the 34KB dump
```

MCP equivalents: `validate_project`, `inspect_timeline` (alias `get_timeline`), `get_duration`, `capture_frame`, `capture_strip`, `patch_project`, `render_video`, `bundle_project`, `split_project`, `list_voices`, `list_languages`, `list_docs`, `get_doc`, `search_docs`, `list_nodes`, `get_node`, `list_styles`, `search_styles`. All accept a project path or inline JSON where applicable. Rendering (`render_video` / `render`) needs FFmpeg on `PATH`.

Word alignment runs automatically wherever `@word:` refs exist (sidecar cache → HTTP aligner → estimator); nothing extra to call. Flags/env only when overriding: `--align-mode auto|off|required|estimate` on `render`/`frame`/`strip`/`duration`/`inspect` (+ `--align-endpoint`, `--align-timeout` on `render`), or `J2V_ALIGN_MODE` / `J2V_ALIGN_ENDPOINT` / `J2V_ALIGN_API_KEY` / `J2V_ALIGN_TIMEOUT`.

## Reusable Components (optional extension)

If a video needs repeated components (stat cards, leaderboards, data-driven lists/grids) or per-frame reactive motion, hand that part to the `j2v-rhai-templates` skill: reusable tags in `templates/<tag>.json` registered under project `templates{}`, params via `attrs`, `{{ }}` load-time expressions, `={{ }}`/`onFrame` frame dynamics. This skill's rules still apply (SPEC, narration-first timing, validation gate) — templates only change how nodes are authored, not the workflow.
