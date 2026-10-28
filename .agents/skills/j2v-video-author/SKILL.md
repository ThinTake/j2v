---
name: j2v-video-author
description: Author broadcast-quality videos with the J2V JSON-to-Video engine. Use this skill whenever the user mentions video, launch video, explainer, promo, social clip, vertical short, ad, narration, voiceover, timeline, J2V, project.json, scenes, animation, captions, charts, code walkthrough, or needs to validate, strip, frame, or render a video — even if they don't say J2V explicitly.
---

# J2V Video Author

Describe the video as JSON (scenes, nodes, styles — like HTML/CSS) and J2V renders broadcast MP4 via native Rust + Google Skia. Narration drives the clock: anchor visuals to speech with relative time expressions, never hardcoded timestamps.

> Single-source docs: every guide lives inside the `j2v` binary and is served by
> docs tools. **Prefer the tools over guessing.** If MCP tools are available, use
> `search_docs` / `get_doc` / `list_nodes` / `get_node` / `search_styles`.
> Otherwise use the CLI: `j2v docs search …`, `j2v docs show …`, `j2v nodes …`,
> `j2v styles …`. Run `j2v docs list --audience agent` for the full catalog.

## Tool Access (MCP first, CLI fallback)

- If MCP tools are available (`validate_project`, `capture_frame`, `search_docs`, `get_doc`, …), prefer them — no shell needed.
- Otherwise use the `j2v` CLI. Resolve it in this order: `J2V_BIN` env var if set → `j2v` on `PATH` → `./j2v` / `./j2v.exe` next to the project. Never hardcode install paths.
- PowerShell: `PATH` commands run directly (`j2v validate …`); env-var paths need `&` (`& $env:J2V_BIN validate …`).
- Put all scratch outputs (strips, frames, test renders) in `.j2v/` (create it if missing).

## The 7-Step Loop (follow in order)

1. **The One Thing & Video-Type Extension.** Define one headline, one viewer task, and one concrete datum traveling hook → payoff. Pick format (`1920x1080` 16:9 or `1080x1920` 9:16) and **load the matching extension guide** (`get_doc "agent/extensions/<type>"` / `j2v docs show agent/extensions/<type>`, or read `extensions/<type>.md`):
   - `promo-launch` — Product launches, SaaS tours, promos, UI clickthroughs
   - `explainer` — Conceptual how-it-works, architecture & flow diagrams
   - `coding-tutorial` — Code walkthroughs, CLI/devtool guides, terminal demos
   - `business-data` — KPI dashboards, benchmarks, charts, executive tables
   - `vertical-short` — 9:16 Shorts, Reels, TikToks (platform-safe cage $y \in [180..1480\text{px}]$)
   - `stem-lecture` — Math, physics, algorithms, Typst `<math>`, chalk/blueprint diagrams
   - `news-brief` — Breaking briefs, inverted-pyramid packages, sourced facts
   - `recap-digest` — Top-N countdowns, week-in-review digests, changelogs
2. **Three Storylines (words only, no JSON yet for >15s videos).** Propose A (direct/UI proof), B (medium/metaphor), C (bold/result-first). Each: first-2s hook + beat chain + scene blueprint rotation + palette in 1 line each. Wait for pick.
3. **Director SPEC & Visual Architecture.** Read `get_doc agent/spec` + `get_doc agent/design-and-typography`. Convert every adjective into explicit hexes, px scales, and layout blueprints:
   - **68%–82% Screen Occupancy (Max ≤28% Unclosed Void)**: Never strand content in the top half leaving 450px of blank bottom/right space.
   - **70-25-5 Surface Budget**: 70–75% Ground, 20–25% Elevated Surface (+4–8% lightness step), <5% single Accent hue.
   - **No Clone Scenes**: Never repeat the exact same flat `#0b0f19` + `pattern:grid` background and layout across every scene. Rotate blueprints (`60/40 Split` → `3-Tier Command Center` → `2-Up Comparison` → `Monument/Color Chapter`) and vary atmospheric lighting (off-center radial spotlight, dual-tone split stage, or high-contrast chapter scene).
4. **Speech-First Timing & Word-Synced Motion Choreography (No Static Slides!).** Read `get_doc agent/story-and-pacing` + `get_doc agent/motion-recipes`. Write narration first — one `<narrator>` per idea (1–3 natural sentences; never split sentences across narrator nodes).
   - **Ban Static Presentation Slides**: Never show a static slide where all cards/numbers sit motionless at `0s` while the narrator talks. Every scene MUST choreograph **at least 3 word-synced (`@word:`) motion events** across ~20%, ~50%, and ~75% of the narration!
   - **The Dormant-to-Spotlight Pattern (`animations[]` + `@word:`)**: To avoid both empty holes AND static slides, mount secondary/comparison cards or table rows at `0s` in a **dormant preview state** (`opacity: 0.28, transform: "scale(0.95)"`) via `animations[]` `"from"`, then **ignite** them on the spoken pivot word (`"triggerBy": "vo@word:Meet"`, `opacity: 0.28 → 1.0`, `transform: "scale(1.02)"`, glow border) while dimming the previous focal card (`opacity: 1.0 → 0.45`)!
   - **Mandatory Kinetic Verbs**: Use `<counter>` (`from: 0, to: N`) and `<progress>` triggered on spoken numbers (never static `<p>` numbers for focal KPIs), `<camera>` `animations[]` to pan/zoom between stage zones, `<rich-code typing: true>` + `<terminal>`, `<cursor>` click waypoints, and a live `<waveform audioId="voice" />`.
   - **Anchor Closing CTA Early**: Trigger final CTA bars by `voice@start + 0.4s` (hold ≥3.0s), never on the last word of the voiceover.
5. **Full-Viewport Layout, Spacing Scale & Bulletproof CSS.** Read `get_doc agent/css-styles` + `get_node containers`.
   - **Root Scene Shell**: Wrap every scene in a full-viewport container (`width: "100%", height: "100%", boxSizing: "border-box", padding: "80px 120px", display: "flex", flexDirection: "column", justifyContent: "spaceBetween"`).
   - **4 Scene Blueprints**: Use **60/40 Split Stage**, **3-Tier Command Center** (Header 15% + Main Stage 58% + Bottom 3-Metric Dock 22% — mandatory for tables, charts, waveforms, and flow diagrams!), **Balanced 2-Up Grid**, or **Monument Payoff**.
   - **Geometric Spacing**: Strict steps (`8, 16, 24, 32, 48, 64, 80, 120px`); section gap ≥2.5× item gap; max 2 left-alignment axes; always set `gap` on flex rows so text spans never collide.
6. **Motion Laws & Audio Mix.** Read `get_doc agent/motion-recipes`.
   - Frame 0 composed (no black opening frame). Entrances `cubic-bezier(0.16,1,0.3,1)` (`0.55s`), exits 40–50% shorter (`0.3s` `easeIn`), sibling stagger `60–100ms`.
   - Freeze landed text/cards dead still for ≥65% of scene. Never apply spring overshoot to `<counter>`, `<text>`, or `opacity`. Leave `~0.5s` handles for scene transitions.
7. **Settled-State Verification Gate (Mandatory).** Read `get_doc agent/review-and-qa`. Run `validate` (0 errors, 0 warnings) → `strip` → `frame` at **settled timestamps** (`scene_id@75%` or `vo@word:target~end + 0.6s`, **never** at the exact trigger instant when animation progress is 0!) → pass the 6-Point Visual Audit → `render`.

For clips <10s or single-fix tasks, steps 2–3 collapse to a 5-line mini-SPEC. All other steps stay.

## Hard Contract Rules & Engine Invariants

- **camelCase JSON only**: `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`. Style objects require camelCase (`fontSize`, `boxSizing`); kebab-case works only in CSS strings.
- **Time units required**: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"`, or `"0"`. Bare numbers are parsed as node IDs. Timecodes (`01:23.45`) work only in CLI `-t` selectors.
- **Box sizing**: Sizing defaults to `content-box`. **Never** combine `width: "100%"` or `height: "100%"` with `padding` without `"boxSizing": "border-box"`.
- **Kickers & Pills**: Prefer unboxed uppercase kickers (`fontSize: "16px", fontWeight: 700, letterSpacing: "2px", color: "${accent}"`). Every bordered pill badge **MUST** set `"whiteSpace": "nowrap", "flexShrink": 0, "alignSelf": "flex-start"` (≤3 words, no fixed `width`) so text never wraps onto 2 lines or clips capsule borders.
- **Typography floors**: Hero `68–96px` (≤2 lines, ≤36 chars @1080p / ≤24 chars @9:16, `letterSpacing: "-2px"`), section head `48–60px`, body `≥28px`, card/table cells `22–26px`, code/terminal `20–24px` (`tabular-nums` on all counters/numbers). Max 3 font sizes per scene.
- **Node lifecycle traps**:
  - Pin every scripted `<terminal>` with `"duration": "until:voice@end"` (otherwise it auto-unmounts as soon as typing finishes).
  - On `<counter>` and `<progress>`, put the count/fill roll time inside `"attrs": {"from": 0, "to": 159, "duration": "1.2s"}` and keep node-level `"duration": "until:voice@end + 0.5s"` (putting `"duration": "1.2s"` on the node itself unmounts the counter after 1.2s!).
  - Mount `<chart>` and `<table>` with the scene header (`voice@start + 0.15s`), and pair them with a side callout or Tier-3 bottom KPI dock.
  - Give KPI cards and their inner `<counter>` the same trigger so empty boxes never sit on screen.
  - Inside inline `<svg>` `content` strings, write literal `#hex` colors (`${var}` does not expand inside SVG markup) and `stroke-width >= 3`.
  - With `${var}` border colors, use longhands (`borderWidth`, `borderStyle`, `borderColor`), never `"border": "2px solid ${border}"`.
- **BANNED**: Bottom/right dead-space deserts (>28% unclosed void), identical `#0b0f19` + `pattern:grid` cloned across every scene, late-word container pop-ins, orphaned `→` arrows, 2-line wrapped pill badges, 3 identical cards in a row, drift-while-reading, `@keyframes` / `transition:` CSS.

## CLI Dispatch

```powershell
New-Item -ItemType Directory -Force -Path .j2v | Out-Null
j2v validate project.json --json                          # must be 0 errors, 0 warnings
j2v inspect project.json --timings --json                 # verify @word: spans
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png        # 8-frame contact sheet
j2v frame project.json -t "scene_id@75%" -o .j2v/spot.png # sample SETTLED state
j2v frame project.json -t "vo@word:engine~end + 0.6s" -o .j2v/word.png
j2v render project.json -o .j2v/final.mp4                 # --alpha needs .webm + transparent bg
```

Docs & extension lookup (MCP: `list_docs`, `get_doc`, `search_docs`, `list_nodes`, `get_node`, `search_styles`):

```powershell
j2v docs list --audience agent                            # all agent guides + extensions
j2v docs show agent/extensions/promo-launch               # load a video-type extension
j2v docs show agent/spec                                  # SPEC + density contract + bans
j2v docs show agent/design-and-typography                 # type scale, 7 palettes, bg systems
j2v nodes show containers                                 # 4 full-viewport scene blueprints
j2v docs show agent/review-and-qa                         # 6-point visual audit & triage
```

## Reusable Components (`j2v-rhai-templates`)

If a video needs repeated data-driven components (stat cards, leaderboards, bar races) or per-frame reactive motion (`={{ }}` / `onFrame`), pair with the `j2v-rhai-templates` skill (`get_doc agent/templates` + `get_doc agent/frame-dynamics`). This skill's SPEC, full-viewport occupancy, and verification rules still govern every scene.
