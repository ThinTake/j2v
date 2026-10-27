---
name: j2v-video-author
description: Author broadcast-quality videos with the J2V JSON-to-Video engine. Use this skill whenever the user mentions video, launch video, explainer, promo, social clip, vertical short, ad, narration, voiceover, timeline, J2V, project.json, scenes, animation, captions, charts, code walkthrough, or needs to validate, strip, frame, or render a video — even if they don't say J2V explicitly.
---

# J2V Video Author

Describe the video as JSON (scenes, nodes, styles — like HTML/CSS) and J2V renders broadcast MP4. No browser, no headless Chrome. Narration drives the clock: anchor visuals to speech with relative time expressions, never hardcoded timestamps.

## Tool Access (MCP first, CLI fallback)

- If MCP tools are available (`validate_project`, `capture_frame`, …), prefer them — no shell needed. Full list below.
- Otherwise use the `j2v` CLI. Resolve it in this order: `J2V_BIN` env var if set → `j2v` on `PATH` → `./j2v` / `./j2v.exe` next to the project. Never hardcode install paths.
- PowerShell: `PATH` commands run directly (`j2v validate …`); env-var paths need `&` (`& $env:J2V_BIN validate …`).
- Put all scratch outputs (strips, frames, test renders) in `.j2v/` (create it if missing).

## The 7-Step Loop (follow in order)

1. **The One Thing.** One headline, one viewer doing one real task, one concrete datum traveling hook → payoff. Pick format: `1920x1080` landscape or `1080x1920` vertical, duration budget.
2. **Three Storylines (words only, no JSON yet for >15s videos).** Propose A (direct), B (metaphor/medium-driven), C (bold). Each: first 2s + beat chain + look + voice in 1 line each. Wait for pick.
3. **Director SPEC.** Convert adjectives to numbers — see `references/spec.md`. Write hexes, px + % of H, easings, damping ratios. Enforce BANNED defaults.
4. **Speech-first timing.** Write narration script first — prefer FEWER, LONGER takes: one narrator node per idea (a full sentence or two), with natural punctuation doing the dramatic work. Small pauses for suspense come from commas and pacing, not node splits. Sync to individual words, never split the narrator. Anchor visuals: `start: "vo@word:engine#2~end + 0.2s"`, `duration: "until:vo@word:done~end"`. See `references/project-schema.md` + `references/sound-and-voice.md`.
5. **Layout & composition.** Flexbox/grid layout + specialized nodes (code, charts, tables…). Persistent branding in root `overlays: []`. Read only the `references/nodes/*.md` files the scene needs.
6. **Motion & mix.** Asymmetric easings (exits 40–50% shorter), overlap 30–50%, stagger, reading holds. Music `0.14–0.2` under voice `1.0`. See `references/motion-recipes.md`.
7. **Verification gate (mandatory).** `validate` → `strip` → `frame` → `render`. See `references/review-and-qa.md`. Never deliver unvalidated JSON.

For clips <10s or single-fix tasks, steps 2–3 collapse to a 5-line mini-SPEC. All other steps stay.

## Contract Rules

- camelCase JSON only. `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`.
- Time values in JSON **require units**: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"` (or `"0"`). A bare number is read as a node id, not seconds. Timecodes (`01:23.45`) work only in CLI `-t` selectors, never in JSON.
- Word anchors (`vo@word:engine#2~end`) target `<narrator>` nodes only, and work in `start`, `duration` (`until:`), `triggerBy`, and animation triggers. A bare `word:the` occurring multiple times is a validation error — disambiguate with `#2`, `#last`, a quoted phrase, or an index (`word:12`). Never chop narration into per-line nodes for timing; keep one narrator node per idea and anchor to its words.
- Style objects are strictly camelCase (`{"fontSize": "24px"}`). Kebab-case (`font-size`) is valid only when `style` is written as a CSS string (`"style": "font-size: 24px;"`).
- Visual nodes default to scene end if no end given. Overlay nodes with no timing span the whole video.
- Never use CSS `@keyframes`, `transition:`, or other web-only properties. Never animate opacity with springs.
- Typography floors: hero 4–9% of H, body ≥2.6% (28px @1080p), max 6 words/hero line, 90% action-safe / 80% title-safe. Details in `references/design-and-typography.md`.
- BANNED by default: dark void + floating neon orbs, text drifting while read, 3 generic rounded cards in a row, identical slide-ups everywhere, docked corner logo. Full list in `references/spec.md`.

## CLI Dispatch

```powershell
New-Item -ItemType Directory -Force -Path .j2v | Out-Null
j2v validate project.json --json          # must be 0 errors, 0 warnings
j2v duration project.json --json          # pace estimate 150 WPM when offline
j2v inspect project.json --json           # resolved intervals
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png
j2v frame project.json -t "scene_id@50%" -o .j2v/spot.png
j2v frame project.json -t "vo@word:engine" -o .j2v/word.png  # jump to a spoken word
j2v inspect project.json --timings --json   # dump every narrator's word table (estimated:true = heuristic, not measured)
j2v render project.json -o .j2v/final.mp4  # --alpha needs .webm + transparent bg
j2v patch project.json -p '[{"op":"replace","path":"/meta/title","value":"X"}]' --dry-run
j2v voices -l en --json                   # TTS voices for a language
```

MCP equivalents: `validate_project`, `inspect_timeline` (alias `get_timeline`), `get_duration`, `capture_frame`, `capture_strip`, `patch_project`, `render_video`, `bundle_project`, `split_project`, `list_voices`, `list_languages`. All accept a project path or inline JSON. Rendering (`render_video` / `render`) needs FFmpeg on `PATH`.

Word alignment runs automatically wherever `@word:` refs exist (sidecar cache → HTTP aligner → estimator); nothing extra to call. Flags/env only when overriding: `--align-mode auto|off|required|estimate` on `render`/`frame`/`strip`/`duration`/`inspect` (+ `--align-endpoint`, `--align-timeout` on `render`), or `J2V_ALIGN_MODE` / `J2V_ALIGN_ENDPOINT` / `J2V_ALIGN_API_KEY` / `J2V_ALIGN_TIMEOUT`.

## Reusable Components (optional extension)

If a video needs repeated components (stat cards, leaderboards, data-driven lists/grids) or per-frame reactive motion, hand that part to the `j2v-rhai-templates` skill: reusable tags in `templates/<tag>.json` registered under project `templates{}`, params via `attrs`, `{{ }}` load-time expressions, `={{ }}`/`onFrame` frame dynamics. This skill's rules still apply (SPEC, narration-first timing, validation gate) — templates only change how nodes are authored, not the workflow.

## Reference Map (progressive disclosure)

- `references/spec.md` — numbers + BANNED list. Read every video.
- `references/story-and-pacing.md` — 3-storyline templates, beats, reading holds.
- `references/design-and-typography.md` — scale, palettes, safe zones, banding.
- `references/motion-recipes.md` — easings, stagger, springs, transition picker, handles.
- `references/project-schema.md` — Project/Scene/overlays/stylesheets + time grammar.
- `references/animation-and-transitions.md` — full preset/easing catalog.
- `references/css-styles.md` — styles, stylesheets, flexbox/grid, borders, text.
- `references/sound-and-voice.md` — narrator schema, mix levels, captions.
- `references/review-and-qa.md` — checklist, strip inspection, defect triage.
- `references/nodes/*.md` — load per-scene only: typography, containers, code-and-terminal, data-display, tables, media, graphics-and-fx, interactive-cues, math-and-3d.
