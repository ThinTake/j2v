---
name: j2v-video
description: Author broadcast-quality videos with the J2V JSON-to-Video engine. Use this skill whenever the user mentions video, launch video, explainer, promo, social clip, vertical short, ad, narration, voiceover, timeline, J2V, project.json, scenes, animation, captions, charts, code walkthrough, or needs to validate, strip, frame, or render a video — even if they don't say J2V explicitly. (For static graphics, thumbnails, OG cards, carousels, or PNG/WebP badges, use j2v-image.)
---

# J2V Video

Describe the video as JSON (scenes, nodes, styles — like HTML/CSS) and J2V renders broadcast MP4/WebM via native Rust + Google Skia. Narration drives the clock: anchor visuals to speech with relative time expressions, never hardcoded timestamps.

> Single-source docs: every guide lives inside the `j2v` binary and is served by docs tools. **Prefer the tools over guessing.** Use MCP tools (`search_docs`, `get_doc`, `list_nodes`, `get_node`, `search_styles`) when available, or CLI equivalents (`j2v docs search`, `j2v docs show`, `j2v nodes`, `j2v styles`). Run `list_docs(audience: "agent")` / `j2v docs list --audience agent` for the full catalog.
>
> **Static graphics (`images[]`)**: for thumbnails, OG cards, carousels, posters, or transparent PNG/WebP badges, use `j2v-image` (`get_doc agent/image-projects`) and render with `j2v images` (MCP: `render_images`) — no FFmpeg/audio needed.

## Tool Access (MCP first, CLI fallback)

- **MCP mode**: prefer native tools (`validate_project`, `capture_frame`, `capture_strip`, `inspect_timeline`, `search_docs`, `get_doc`, …) — no shell needed.
- **CLI mode**: resolve `j2v` via `J2V_BIN` → `j2v` on `PATH` → `./j2v` next to the project (never hardcode install paths; on PowerShell invoke env-var paths with `& $env:J2V_BIN`).
- Put all scratch outputs and downloaded assets in `.j2v/` (create `.j2v/assets` if missing).

## The 7-Step Loop (Foundation → Story → Polish — follow in order)

> Phase map: Steps 1–2 = **Foundation** (`get_doc agent/storyboard` §1–2); Steps 3–4 = **Story** (`§3`); Steps 5–7 = **Polish** (`§4`). Never write JSON before the brief is approved.

1. **The One Thing & Genre Extension (Creative Defaults, Not Rigid Rules).** Define one headline, one viewer task, and one concrete datum traveling hook → payoff. Pick format (`1920x1080` 16:9 or `1080x1920` 9:16), inspect `get_doc "agent/extensions/README"`, and load the matching extension (`get_doc "agent/extensions/<type>"`): `news-brief`, `explainer`, `stem-lecture`, `business-data`, `promo-launch`, `coding-tutorial`, `vertical-short`, `recap-digest`, or `saas-reel`. Remix 1+ palette token, include 1 contrast Color-Chapter scene, and avoid defaulting to `#090d16` dark-blue/purple + `pattern:grid` without a genre reason.
2. **Three Storylines + Storyboard Brief (words only, no JSON yet for >15s videos).** Propose A (direct/visual proof), B (metaphor), C (bold/result-first) — 1 line each (hook + beat chain + centerpiece + palette). Wait for pick, then fill the `agent/storyboard` §1 brief.
3. **Director SPEC, Visual Centerpieces & Image Policy.** Read `get_doc agent/spec`, `get_doc agent/design-and-typography`, and `get_doc agent/storyboard` §2 (lock tokens + empty shells, validate + strip shells before story nodes).
   - **Mandatory Non-Text Visual Centerpiece (`≥45%` of stage)**: anchor every narrated scene (`>4s`) with an animated visual proof — `<diagram>`/`<flow>` with `attrs.steps`, multi-element `<svg>` (≥8 shapes) animated with native SMIL (`<animate*>`) or `onFrame`/`SvgAnim`, `<math>` (for all formulas/inequalities), `<chart>`, `<icon>` choreography, `<compare>` (images/UI screenshots only — never text/lists), `<rich-code>`+`<terminal>`, `<3d>`, or real `<img>` with `<camera>` motion. **Never ship scenes made only of `div` cards and text**, and never stamp 10+ scenes from one generic `card()` factory helper. Target 68–82% safe-frame occupancy.
   - **Image Authenticity (Hard Editorial Rule)**: for news, history, geography, or real people, **never use AI-generated images**. Fetch verified real photos (`fetch_photo` / `j2v assets fetch-photo "topic" --out .j2v/assets`), apply Ken Burns `camera` push-in (`1.0 → 1.08`), and display the `PHOTO:` credit; otherwise use `svg` locator maps, `chart`, or pull-quotes.
4. **Speech-First Timing & Progressive Spatial Choreography.** Read `get_doc agent/story-and-pacing` + `get_doc agent/motion-recipes`. Write narration first — one `narrator` per idea (1–3 natural sentences; never split a sentence across narrator nodes).
   - **Never cut off narration**: set narrated scene durations to `"until:<vo>@end + 0.6s"` (or omit `scene.duration` to auto-fit) — never hardcode guessed seconds (`"12s"`) on narrated scenes; generated TTS WAVs persist automatically in project-local `assets/tts/` (keep any custom `tts.cacheDir` consistent across commands).
   - **Voice selection & TTS `narrator` rule**: if the user has not named a voice (or multiple voices are needed), ask before writing narrator nodes. Present 3–5 live `list_voices` candidates (`id`, `service:model`, gender, character), recommend one, wait for approval, and use `preview_voice` **only to preview a model's voice and language selection** (never to generate TTS audio for the video). Copy `narratorAttrs` into the scene narrator and **omit `attrs.src`** — setting `src` disables TTS synthesis.
   - **Word & phrase anchors**: bind beats to `vo@word:<token>` (`#1`/`#2`/`#last` for repeats), `vo@phrase:"..."`, or `vo@after:prev@word:...`. Aim for 2–3 visual beats per chapter (3–4s each) so `@15%`, `@50%`, and `@85%` frames visibly evolve.
   - **Opener, real subject motion & global chrome**: Scene 1 opens composed at `0s` with full opacity (no `animationIn` on the Scene-1 hero; dock center → top-left on Beat 1, or cold-open on a monument numeral/full-bleed visual). Mount supporting elements on `@word:` beats inside a `position: "relative"` stage (zero pre-mounted `opacity: 0.28` spoilers; zero flex reflow jumps). Animate the **actual subject** (`<diagram>` `steps`, `<svg>` SMIL or `onFrame`/`SvgAnim` state changes, `<presenter>` ink, `<camera>` zoom, `<compare>` wipe, `<counter>` roll) — **never fake motion** by adding a per-scene `<progress>` bar or a tiny bouncing dot over static text cards. Place any video-wide progress bar or watermark ONCE in root `overlays[]`, never inside individual scenes. Add karaoke `captions` (`audioId`) per genre policy. Anchor closing CTA by `voice@start + 0.4s` (hold ≥3.0s).
5. **Layout, Blueprints & Bundled Templates First.** Read `get_doc agent/css-styles`, `get_node containers`, and `get_doc agent/blueprints`. **Templates first:** before hand-building device frames (`iphone`, `laptop`, `browser`) or grids (`bento-grid`), call `list_templates` + `get_template <tag>` (catalog: `get_doc agent/templates`). Wrap every scene in a full-viewport `boxSizing: "border-box"` shell (`padding: "72px 112px"` on 16:9; `"180px 64px 340px 64px"` on 9:16).
6. **Motion Laws & Audio Mix.** Read `get_doc agent/sound-and-voice`. Entrances `cubic-bezier(0.16,1,0.3,1)` (`0.55s`), exits `0.3s` `easeIn`, stagger `60–100ms`, `~0.5s` handles for transitions. Duck music beds under narration.
7. **Settled-State Visual Audit.** Read `get_doc agent/review-and-qa`. Run validate (0 errors, 0 warnings) → strip → settled-state frame checks (`scene_id@75%` or `vo@word:target~end + 0.6s`) → inspect PNGs + self-critique 3 weakest frames → render.

## Hard Engine & Editorial Invariants vs Creative Defaults

> **Authority Split:** **Hard Invariants** cause validator/render failures or factual-integrity violations and must never be broken. Genre palettes, corner radii, framing rotations, and motion recipes are **Creative Defaults (Soft)** — remix them freely.

### Engine & Editorial Invariants (Hard)

- **camelCase JSON only**: `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`; style objects require camelCase (`fontSize`, `boxSizing`).
- **Time units required**: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"`, or `"0"`. Bare numbers are parsed as node IDs.
- **Box sizing**: set `"boxSizing": "border-box"` whenever combining `width: "100%"` / `height: "100%"` with `padding`.
- **Visible text vs `attrs.text`**: put on-screen copy in `content` on `h1`–`h6`/`p`/`span`/`text`/`label` and semantic inline/block HTML tags (`a`, `code`, `mark`, `q`, `del`, `ins`, `pre`, `blockquote`, `output`, `button`, …; static UI mockup tags `input`/`textarea`/`select`/`meter`/`details`/`dialog` also render from `attrs` — see `get_node containers` & `get_node typography`); reserve `attrs.text` for `narrator`, `callout`, and `qrcode`.
- **Pills & typography**: every bordered pill badge MUST set `"whiteSpace": "nowrap", "flexShrink": 0, "alignSelf": "flex-start"` (≤3 words, no fixed `width`). Keep hero `68–96px` (≤2 lines), section head `48–60px`, body `≥28px`, card/table `22–26px`, code/terminal `20–24px` (`tabular-nums`), max 3 font sizes per scene.
- **Node lifecycle traps**:
  - Pin scripted `terminal` with `"duration": "until:voice@end"`.
  - On `counter` / `progress`, set `attrs.rollDuration` / `attrs.fillDuration` and keep node `"duration": "until:voice@end + 0.5s"`.
  - `callout` and `cursor` accept element targeting (`"target": "#node_id"`, `"anchor"`, `"offset": [dx, dy]`) or `%` coordinates.
  - Inline `svg` supports `${var}` and `currentColor` (`stroke-width >= 3`). Composite border shorthands (`"border": "2px solid ${accent}"`) decompose automatically.
  - Set `"raw": true` on `rich-code`/`code`/`terminal` displaying literal `{{ }}` or `={{ }}`.
  - Never use CSS `transition:` (use `animationIn`/`animationOut`, `animations[]`, or native CSS `@keyframes` / `.animate-*`).
- **Boundary containment**: keep visuals inside `[0, 0, width, height]`; use `"overflow": "hidden"` or `"allowOverflow": true` for intentional decorative bleeds.
- **Modular scenes (`$ref`)**: for **≥3 scenes OR any scene with >10 nodes**, split into `scenes/01-hook.json`, etc. referenced via `{"$ref": "scenes/..."}` in `project.json` (details: `get_doc agent/project-schema` §Modular Scenes).

## Semantic Node Selection Matrix (Pick the Right Primitive First)

| Content Intent | Mandatory J2V Node / Layer | Forbidden Fallback |
| :--- | :--- | :--- |
| Equations, exponents, fractions, inequalities, asymptotics | `<math>` (`content` LaTeX + `width`/`height`) | `h1`/`h2`/`p`/`span` plain text |
| Recognizable objects, UI actions, status markers, logos | `<icon>` (`search_icons` → `lucide`/`tabler`/`simple`/`material`) | Plain text bullets or hand-coded SVG paths |
| Pipelines, architectures, trees, state transitions, step traces | `<diagram>` / `<flow>` with `attrs.steps` (+ `<presenter>`) | Bordered `div` text cards |
| Real-world metaphors, kinetic props, live verb choreography, high-frequency scale | Multi-element `<svg>` (≥8 shapes) + native SMIL (`<animate*>`) or `onFrame`/`SvgAnim` motion | Text paragraphs describing the metaphor |
| Video-wide timeline progress bar or persistent brand watermark | Root `overlays[]` (ONE global node across the video) | Per-scene `<progress>` bars inside `scenes[]` |
| Quantitative metrics, series comparisons, before/after visuals | `<chart>`, `<counter>`, `<table>`, `<compare>` (images/SVG only) | Unstructured text boxes |

## Icons, Diagrams & Reusable Components

- **Icons (`<icon>`)**: prefer `<icon set="lucide" name="terminal" size="24" color="${accent}" />` over raw SVG paths. Search with `search_icons` / `get_icon` / `preview_icons` (`get_node icons`).
- **Diagrams (`<diagram>` / `<flow>`)**: prefer `<diagram>` (`layered`, `stack`, `sequence`, `waterfall`, `mindmap`, `radial`) with `attrs.steps` over hand-positioned SVG boxes (`get_node diagram`).
- **Templates & Frame Dynamics**: check bundled templates (`list_templates` / `get_template`) before hand-rolling device frames or grids; pair with `j2v-rhai-templates` (`get_doc agent/templates` + `get_doc agent/frame-dynamics`) for data-driven components or `={{ }}`/`onFrame` motion.

## Quick Tool / CLI Dispatch

```sh
mkdir -p .j2v/assets
j2v assets fetch-photo "tokyo tower at night" --out .j2v/assets          # real photo + PHOTO: credit
j2v assets preview-voice --text "Pipeline covers Q3…" --lang en --model supertonic-local:supertonic-3 --voice M1 # audition voice/lang only (never set narrator src)
j2v assets music --mood news --out .j2v/assets                           # bed + ducking snippet
j2v validate project.json --json                                         # MCP: validate_project (0 errors, 0 warnings)
j2v inspect project.json --timings --json                                # MCP: inspect_timeline / inspect_narrator_tokens
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png                       # MCP: capture_strip
j2v frame project.json -t "scene_id@75%" -o .j2v/spot.png                # MCP: capture_frame
j2v images images.json -o .j2v/images --json                             # MCP: render_images (static packs)
j2v svg-to-png .j2v/diagram.svg -o .j2v/diagram.png                      # MCP: preview_svg
j2v render project.json -o .j2v/final.mp4                                # --alpha needs .webm + transparent bg
```

Docs lookup (`list_docs`, `get_doc`, `search_docs`, `list_nodes`, `get_node`, `search_styles`):
`j2v docs list --audience agent` · `j2v docs show agent/extensions/README` · `j2v docs show agent/blueprints` · `j2v docs show agent/spec` · `j2v docs show agent/review-and-qa`
