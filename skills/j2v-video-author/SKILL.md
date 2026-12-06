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
- Put all scratch outputs and downloaded assets in `.j2v/` (create `.j2v/assets` if missing).

## The 7-Step Loop (3 phases: Foundation → Story → Polish — follow in order)

> Phase map: Steps 1–2 = **Foundation** (brief + tokens + shells, see
> `get_doc agent/storyboard` §1–2). Steps 3–4 = **Story** (assets + beats +
> self-critique, see `agent/storyboard` §3). Steps 5–7 = **Polish** (layout,
> sound, QA, see `agent/storyboard` §4). Never jump to JSON before the brief
> is approved.

1. **The One Thing & Genre Starting Point (Examples, Not Rules).** Define one headline, one viewer task, and one concrete datum traveling hook → payoff. Pick format (`1920x1080` 16:9 or `1080x1920` 9:16) and **start from the matching extension guide as inspiration** (`get_doc "agent/extensions/<type>"`). **Examples:** remix 1 palette token for surprise, include 1 contrast Color-Chapter scene, rotate Split / Full-Bleed / 3-Tier / Color-Chapter so thumbnails differ. Avoid defaulting to dark-blue/purple (`#090d16`/`#38bdf8`) or full-screen `pattern:grid` without a genre reason.
   - `news-brief` — **Broadcast Journalism (BBC / Reuters)**: Daylight `#F4F5F7` + Ink `#0F141C` + Crimson `#C8102E`, sharp `0–4px` corners, **real `img` photos only** (Ken Burns `camera` push-in + `PHOTO:` credit; **0 AI-generated images**), `svg` locator maps, two-tier lower-third chyrons, live `ticker`.
   - `explainer` — **Warm Editorial & Visual Metaphor (Vox / Kurzgesagt)**: Warm Paper `#F5EFE6` + Terracotta `#D94E28` + Cobalt `#1E56A0`, serif display (`Fraunces`/`Playfair Display`), bespoke multi-layer `svg` illustrations/schematics, `compare` image wipes (photos/schematics), and `callout` leader pins (zero dark grids!).
   - `stem-lecture` — **Geometry-First Proof (3Blue1Brown / MIT OCW)**: Forest Chalkboard `#122620` (Chalk `#FAF6EE`, Amber `#F59E0B`, Coral `#FB7185`) or Textbook Ivory `#FAF7F0`; **show geometry first** (`svg` coordinate plots/vectors/rays, `3d` solids, `chart` curves) + color-matched `math` RaTeX/LaTeX derivations.
   - `business-data` — **Executive & Financial Intelligence (FT / Economist)**: FT Warm Salmon `#FFF1E5` or Swiss Ivory `#F8FAFC` + Claret `#990F3D` / Teal `#0F766E`, crisp top hairlines, `chart` (`area`, `line`, `bar`, `donut`), `callout` outlier annotations, and `table` with inline `progress`.
   - `promo-launch` — **High-Craft Product Showcase (Apple Bento / Linear)**: Daylight Alabaster `#F7F7F5` or Carbon Matte `#0A0A0C` + International Orange `#FF4F00` / Emerald `#10B981`, interactive UI window with `cursor` clicks, `compare` before/after image slider, product `img`, and `camera` push-ins.
   - `coding-tutorial` — **Developer Walkthrough (Catppuccin / Gruvbox)**: Warm Espresso `#181825` + Peach `#FAB387` + Green `#A6E3A1`, pairing a data-flow `svg` architecture diagram with live `rich-code` (`typing: true`, `codeSteps` diffs), `callout` line pointers, and pinned `terminal`.
   - `vertical-short` — **9:16 Kinetic Poster (Reels / TikTok / Shorts)**: High-contrast Acid Lime `#BEF264` on Charcoal `#111113` or Electric Coral `#FF4D2D` on Cream `#FAF6F0`, platform-safe cage ($y \in [180..1480\text{px}]$), giant Zone-2 visual centerpiece + Zone-3 karaoke `captions`.
   - `recap-digest` — **Editorial Magazine Roundup (Monocle / The Verge)**: Warm Stone `#F2EFE9` + `2px solid #111111` ink borders + Crimson `#E11D48`, top `progress` (`mode: "segmented"`) rail, giant `108px` item numerals (`01`–`04`), and dedicated right-hand `img` / `svg` / `chart` proof frame.
   - `saas-reel` — **Vertical SaaS, Mobile & Fintech Reel (Notion / Linear)**: Warm Paper `#FBFBFD` + `pattern:dots`, Accent Orange `#EA580C`, dual-font voice (`Caveat` + `Plus Jakarta Sans`), tangible `<phone-frame>` mockups, lined paper registers, notification toasts, and `<mark>` word highlights.
2. **Three Storylines + Storyboard Brief (words only, no JSON yet for >15s videos).** Propose A (direct/visual proof), B (medium/metaphor), C (bold/result-first). Each: first-2s hook + beat chain + visual centerpiece per scene + genre palette in 1 line each. Wait for pick — then fill the `agent/storyboard` §1 brief (title, viewer task, one datum, 3–7 chapters with visual proof per chapter, narration draft, success look). No JSON until the brief is approved.
3. **Director SPEC, Attentive Visuals & Image Sourcing Policy.** Read `get_doc agent/spec` + `get_doc agent/design-and-typography` + `get_doc agent/storyboard` S2 (foundation gate: lock tokens, build empty shells, `validate`+`strip` shells before story nodes).
   - **Suggested Visual Centerpiece (example direction (`≥45%` of Stage)**: Every scene MUST feature an attentive visual centerpiece ('img' photo, `<diagram>`/`<flow>` topology/stack/sequence/waterfall/mindmap, rich multi-element 'svg' illustration with ≥8 vector shapes, 'chart', 'compare' image wipe, 'rich-code'+'terminal', 'math'+'3d', or a crafted comparative card stage). **Avoid static presentation-style slides (walls of unstyled plain text or bullet lists without motion).** When presenting cards, metrics, or comparisons, give them visual identity: distinct surface colors, badges/pills, icons, and word-synced reveals. For competitor or feature comparisons, use side-by-side comparative cards (flex row) or a `<table>` — reserve `<compare>` strictly for visual media (photos/UI screenshots). (Tangible skeuomorphic artifacts — smartphone device frames, lined paper registers, chat notification toasts, analog clocks, interactive OS windows — are celebrated centerpieces in `saas-reel` and `promo-launch`).
   - **Image Sourcing & Authenticity Rules**:
     - **Real-World / News / History / Geography / Public Figures (`news-brief`, factual explainers/recaps)**: **NEVER use AI-generated images. Fetch real photos with the asset tooling** — `fetch_photo` / `j2v assets fetch-photo "topic" --out .j2v/assets` (Wikimedia Commons, license-gated, verified `>5KB`, returns the `img` snippet + mandatory `PHOTO:` credit) — frame with 'img' (`objectFit: "cover"`) + 'camera' slow push-in (`zoom: 1.0 → 1.08`), and display the returned credit. When offline or no real photo exists for a metric beat, use a custom 'svg' locator map, 'chart', or official document pull-quote — never fabricated imagery.
     - **Conceptual / Product / Creative Topics**: Use image generation or search tools only if available (saving to `.j2v/assets/`), or craft multi-layered inline 'svg' illustrations (cross-sections, schematics, vector metaphors) + 'callout' pins + 'compare' image sliders.
   - **68%–82% Screen Occupancy & Zero Neon/Grid Clichés**: Fill 68–82% of the safe frame. **NEVER** use blue/purple neon glows or full-screen `pattern:grid` / `pattern:blueprint` across videos.
4. **Speech-First Timing & Progressive Spatial Choreography (No Static Slides!).** Read `get_doc agent/story-and-pacing` + `get_doc agent/motion-recipes`. Write narration first (draft per-chapter lines in the storyboard brief, then encode) — one 'narrator' per idea (1–3 natural sentences; never split sentences across narrator nodes).
   - **Voice choice belongs to the user**: if they have not named a TTS voice — or the video needs several (one per language, or per character/role) and any is unnamed — **ask before writing narrator nodes.** Offer 3–5 real `list_voices` candidates (`id`, `service:model`, gender, one line of character), lead with the tone-matched recommendation, and wait for the answer. Pick for them only when they delegate ("you pick", "any voice") or the run is headless, and say which voice you used. Then reuse the `preview_voice` `narratorAttrs` verbatim.
   - **Word & Phrase Anchors**: Scored speech triggers bind directly to narration words. When a word repeats, a bare `vo@word:<token>` automatically defaults to instance `#1` with an informative notice; for explicit targeting use `vo@word:<token>#1` / `#2` / `#last`, exact phrase anchors (`vo@phrase:"our code runs"`), or sequential chronological triggers (`vo@after:prev_node@word:code`).
   - **Chapters over monoliths + Minimum 3 `@word:` Spatial Beats Per Scene (see `agent/storyboard` S3 and `agent/story-and-pacing` S6: prefer 2-3 beats per chapter at 3-4s each — photo/map/chart or svg step/highlight/payoff — over one 9s static layout)**: Every scene must pass through 3 distinct spatial layouts (`@15%` Hero Focus → `@50%` Split Stage + First Reveal → `@85%` Full Stage / Slot Swap).
   - **Hero Opener — Dock & Expand (or Bold Alternative) → Dock & Expand**: Open Scene 1 at `0s` with ONLY the Hero Title group seeded large and centered (`animations[]` `"from": "translate(420px, 280px) scale(1.38)"`, `transformOrigin: "top left"`, and **no `animationIn` on the Scene-1 hero** — entrance presets start at `opacity: 0` and would blank Frame 0). On the first pivot word (`"triggerBy": "vo@word:..."`), dock it to its top-left slot (`"to": "translate(0px, 0px) scale(1.0)"`) while the Visual Centerpiece enters (`slideInRight` / `scaleIn`). For promo/shorts you may instead cold-open on a monument numeral (`159 FPS`) or full-bleed visual + dock on Beat 1 — any opener is valid if Frame 0 is composed at full opacity. Scenes 2+ SHOULD open with `animationIn` entrances (`start: "0.1s"`) since the transition covers the cut.
   - **Persistent karaoke `captions`**: add one `<captions>` node per scene bound to the narrator (`attrs: {audioId, wordHighlight: true}`, see `agent/motion-recipes` Pattern 6) whenever the genre's Captions Policy says ON/ALWAYS ON (`agent/story-and-pacing` §2); keep it `16px–24px` clear of chyrons/tickers.
   - **Incremental Mounting, Never Faded Spoilers**: Mount supporting cards/diagram layers/terminals at their spoken keyword (`"triggerBy": "vo@word:<token>"` + `animationIn: {"preset": "popIn"}` / `fadeInUp` / `slideInRight`). **NEVER** mount unread cards at `0s` with `opacity: 0.28` — dimming (`1.0 → 0.45`) is only for receding already-read cards. Use absolute `left`/`top` inside a `position: "relative"` stage so incremental mounts never trigger flex reflow jumps; or cycle 2–3 steps through one focal slot (`animationOut: slideOutUp` → next `animationIn`).
   - **Kinetic Visual Verbs + Continuous Life**: Drive 'camera' macro-to-wide pull-backs (`zoom: 1.35 → 1.0` on Beat 1, push `1.0 → 1.12` on late outliers), 'compare' image wipes (`attrs.position: 0.15 → 0.85`), 'callout' target pins, 'counter' rolls (`attrs.rollDuration: "1.2s"`), 'progress' fills (`attrs.fillDuration: "1.6s"`), 'rich-code' (`typing: true`), `<diagram>`/`<flow>` progressive `steps` reveals (`@word:` / `triggerBy`), `svg` diagram builds (`step`/`draw`/`visibleIds` from `onFrame`), and 'terminal' execution directly from `vo@word:<token>`. Keep landed centerpieces alive mandatorily with continuous CSS animations (`.animate-float`, `.animate-pulse`, `.animate-glow`, `.animate-bounce`), paint-only `={{ sin(t) }}` micro-float, or voice-reactive `audio.rms` pulses.
   - **Motion examples (pick what fits story): most lively scenes have >=1 continuous motion (camera zoom/pan tween, compare image wipe tween 0.15->0.85, counter roll, rich-code typing/codeSteps, CSS utility classes `.animate-float` / `.animate-pulse` / `@keyframes`, or ={{ sin(t) }} float) PLUS >=2 `@word:`-triggered animations (mount + transform/compare/counter/callout). Example: a scene with only 1 mount + captions often feels static — add camera, compare, counter, or float if it serves the beat.
    - **Anchor Closing CTA Early**: Trigger final takeaway/CTA bars by `voice@start + 0.4s` (hold ≥3.0s).
5. **Genre-Authentic Layout & Bulletproof CSS (+ bundled templates first).** Read `get_doc agent/css-styles` + `get_node containers`. **Templates first:** before hand-building any device frame or grid layout, call `list_templates` (`devices`, e.g. `iphone`; `layout`, e.g. `bento-grid`) + `get_template <tag>` — never recreate frames or grids from `div`s. Full catalog: `get_doc agent/templates`.
   - Wrap every scene in a full-viewport container (`width: "100%", height: "100%", boxSizing: "border-box", padding: "72px 112px"` on 16:9 or `"180px 64px 340px 64px"` on 9:16).
   - Vary framings so no two scenes share a silhouette (`40/60 Visual Stage` → `Full-Bleed Media + Chyron` → `3-Tier Data/Diagram Command Center` → `Color-Chapter Payoff`).
6. **Motion Laws & Audio Mix.** Read `get_doc agent/motion-recipes`.
   - Frame 0 composed (no black opening frame): the hero/hook is fully opaque at `0s` (no `animationIn` on the first node). Entrances `cubic-bezier(0.16,1,0.3,1)` (`0.55s`), exits `0.3s` `easeIn`, stagger `60–100ms`. Leave `~0.5s` handles for scene transitions.
7. **Settled-State Visual Audit (Outcome Check).** Read `get_doc agent/review-and-qa`. Run `validate` (0 errors, 0 warnings) → `strip` → `frame` at settled timestamps (`scene_id@75%` or `vo@word:target~end + 0.6s`) → inspect PNGs + run the `agent/storyboard` S3 self-critique (list 3 weakest frames, swap/split/cut, re-strip). Examples of good outcomes: distinct thumbnails per scene, `@30%` has fewer cards than `@75%`, 2s-apart frames differ outside captions, no text overlap → `render`.

## Hard Engine & Editorial Invariants vs Creative Defaults

> **Authority Split:** Items in **Engine & Editorial Invariants (Hard)** cause validator/render failures or factual-integrity violations and must never be broken. Genre palettes, corner radii, framing rotations, beat counts, and motion recipes above are **Creative Defaults (Soft)** — remix them freely to serve the story.

### Engine & Editorial Invariants (Hard)

- **camelCase JSON only**: `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`. Style objects require camelCase (`fontSize`, `boxSizing`); kebab-case works only in CSS strings.
- **Time units required**: `"2.5s"`, `"500ms"`, `"90f"`, `"1m"`, or `"0"`. Bare numbers are parsed as node IDs.
- **Box sizing**: Always set `"boxSizing": "border-box"` whenever combining `width: "100%"` or `height: "100%"` with `padding`.
- **Kickers & Pills**: Prefer unboxed uppercase kickers (`fontSize: "16px", fontWeight: 700, letterSpacing: "2px", color: "${accent}"`). Every bordered pill badge **MUST** set `"whiteSpace": "nowrap", "flexShrink": 0, "alignSelf": "flex-start"` (≤3 words, no fixed `width`).
- **Typography floors**: Hero `68–96px` (≤2 lines, ≤36 chars @1080p / ≤24 chars @9:16, `letterSpacing: "-2px"`), section head `48–60px`, body `≥28px`, card/table cells `22–26px`, code/terminal `20–24px` (`tabular-nums` on all counters/numbers). Max 3 font sizes per scene.
- **Node lifecycle traps**:
  - Pin every scripted 'terminal' with `"duration": "until:voice@end"` (otherwise it auto-unmounts when typing finishes).
  - On 'counter' and 'progress', put the animation length in `attrs.rollDuration` / `attrs.fillDuration` respectively (e.g. `"attrs": {"from": 0, "to": 159, "rollDuration": "1.2s"}`) and keep node-level `"duration": "until:voice@end + 0.5s"` (putting `"duration": "1.2s"` on the node unmounts it after 1.2s!). Mount the dock card wrapper itself at its spoken keyword (`"triggerBy": "vo@word:..."` + `animationIn: {"preset": "popIn"}`) so the card never sits half-empty.
  - 'callout' and 'cursor' support direct element targeting: `"target": "#node_id"` (or `"node_id"`), `"anchor": "top-right"` (or `"center"`), and `"offset": [dx, dy]` — resolving the target element's computed layout rect automatically. Percentage coordinates (`"x": "75%"`, `"y": "40%"`) and container nesting are fully supported. When using manual scene pixels, keep `y >= 350` and `labelY >= 290` to avoid top scene headers.
  - Inside inline 'svg' `content` strings, `${var}` template expansion is supported, and `stroke="currentColor"` / `fill="currentColor"` inherits dynamically from `style.color` (keep `stroke-width >= 3`).
  - Composite shorthands (`"border": "2px solid ${accent}"`, `outline`, and side borders) automatically decompose into width, style, and color in the AST, allowing variables inside composite border declarations.
  - On 'rich-code', 'code', or 'terminal', when displaying code containing `{{ ... }}` or `={{ ... }}` templates, set `"attrs": { "raw": true }` (or `"raw": true` at node root) so the template engine preserves the content as literal text without Rhai evaluation.
- **Video boundary containment & overflow warnings**: Visual elements must stay within the canvas ([0, 0, width, height]). `j2v validate`, `frame`, `strip`, and `render` (and MCP equivalents) detect layout overflow and emit warnings if elements bleed outside the canvas. To silence intentional edge bleeds (ambient background glows, decorative backdrop shapes), set `"allowOverflow": true` (or `"attrs": { "allowOverflow": true }`) on the node, or wrap elements in an in-bounds container with `"overflow": "hidden"`.
- **Avoid (examples):** same dark-blue/purple + `pattern:grid` across every genre, static presentation-style bullet slides (give cards icons, badges, and word-synced motion), using `<compare>` for text/lists (use side-by-side cards or `<table>`), large dead voids, 2-line wrapped pills. **Hard rules:** no AI-generated images for news/real people/places, no `transition:` CSS (use scene transitions, `animationIn`/`animationOut` presets, or `animations[]`; for continuous loops and keyframes, standard CSS `@keyframes` and `.animate-*` utility classes are natively supported).

## Modular Scenes Architecture for Multi-Scene Videos ($ref)

- **Mandatory Threshold**:
  - **1 to 2 scenes with $\le 10$ nodes per scene**: Inline within `project.json` is acceptable.
  - **$\ge 3$ scenes OR any scene with $> 10$ nodes**: **MUST** be authored as modular scene files (`scenes/01-hook.json`, `scenes/02-problem.json`, etc.) referenced via `"$ref"` in `project.json`.
- **Why Modular Scenes Matter for Agents**:
  - **Token Window Economy**: Multi-scene videos easily reach 800–2,000 lines of JSON. Inlining everything into one file risks output token exhaustion, syntax truncation, and bracket mismatches. Modular scenes keep individual scene files compact (50–150 lines).
  - **Surgical Iterative Editing**: To revise Scene 2, edit only `scenes/02-problem.json`. Unaffected scenes are never re-generated or put at risk.
- **Master `project.json` Layout**:
  ```json
  {
    "version": "1.0",
    "meta": { "title": "Project Title", "width": 1920, "height": 1080, "fps": 30 },
    "scenes": [
      { "$ref": "scenes/01-hook.json" },
      { "$ref": "scenes/02-problem.json" },
      { "$ref": "scenes/03-solution.json" }
    ]
  }
  ```
- **CLI Commands & Tooling**:
  - `j2v split project.json -d scenes/`: Decomposes a monolithic `project.json` into modular scene files (`scenes/01-<id>.json`, `scenes/02-<id>.json`).
  - `j2v bundle project.json -o bundled.json`: Inlines external `$ref` scenes and expands templates into a single self-contained JSON file (useful for inspection or offline packaging).
  - *Note for MCP Mode*: In MCP environments, `split_project` and `bundle_project` are CLI-only subcommands. Engine operations (`validate_project`, `inspect_timeline`, `capture_frame`, `capture_strip`, `start_render`) automatically resolve and inline `$ref` files on-the-fly without requiring pre-bundling.

## CLI Dispatch

```powershell
New-Item -ItemType Directory -Force -Path .j2v/assets | Out-Null
j2v assets fetch-photo "tokyo tower at night" --out .j2v/assets  # real photo + PHOTO: credit
j2v assets preview-voice --text "Pipeline covers Q3…" --lang en --model supertonic-local:supertonic-3 --voice M1  # hear the persona, warms TTS cache
j2v assets music --mood news --out .j2v/assets                  # bed + ducking snippet
j2v validate project.json --json                          # must be 0 errors, 0 warnings (--align-mode estimate / --scenes 0..4 supported)
j2v inspect project.json --timings --json                 # verify @word: spans
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png        # 8-frame contact sheet (--scenes 0..14 --frames-per-scene 3 --scenes-per-sheet 5 for batches)
j2v frame project.json -t "scene_id@75%" -o .j2v/spot.png # sample SETTLED state
j2v frame project.json -t 2.0s --inspect-overlay -o .j2v/inspect.png # safe zones, 3D gizmos, bounds
j2v svg-to-png .j2v/diagram.svg -o .j2v/diagram.png # preview standalone SVG; MCP: preview_svg
j2v render project.json -o .j2v/final.mp4                 # --alpha needs .webm + transparent bg
```

Docs & extension lookup (MCP: `list_docs`, `get_doc`, `search_docs`, `list_nodes`, `get_node`, `search_styles`):

```powershell
j2v docs list --audience agent                            # all agent guides + extensions
j2v docs show agent/extensions/news-brief                 # load genre-locked extension
j2v docs show agent/spec                                  # SPEC + visual centerpiece contract
j2v docs show agent/design-and-typography                 # genre palettes, image sourcing, SVGs
j2v nodes show containers                                 # genre scene blueprints
j2v docs show agent/review-and-qa                         # visual audit & genre authenticity gate
```

## Icons (`<icon>` — prefer over hand-written SVG glyphs)

For single glyphs and logos, **prefer `<icon set="lucide" name="terminal" size="24" color="${accent}" />`** over pasting raw `<svg>` path data. Search first (`search_icons` / `j2v icons search`), then `get_icon` for the exact SVG + node snippet, and `preview_icons` / `j2v icons sheet` to see candidates. Sets: `lucide` (default), `tabler` (`outline`|`filled`), `simple` (`brand` logos, `color: "brand"` for official hex), `material` (`outlined`|`rounded`|`sharp`, `snake_case` names). Full guide: `get_node icons`.

## Diagrams & Flowcharts (`<diagram>` / `<flow>`)

For architecture graphs, layered stacks (e.g. OSI model), HTTP/RPC sequence diagrams, timing waterfalls, or mindmaps/radial hubs, **prefer `<diagram>` (or alias `<flow>`)** over hand-positioning `<svg>` rectangles and arrows. Pick `attrs.layout`: `"layered"` (DAG flowcharts), `"stack"` (vertical layers with `badge`), `"sequence"` (lifelines + message arrows), `"waterfall"` (Gantt/timing bars with `unit` & `totalDuration`), `"mindmap"` (two-sided tree), or `"radial"` (360° orbit around `root`). Drive incremental reveals via `attrs.steps` with narration triggers (`vo@word:...`) and focus `#id:nodeId` / `#id:from->to` with `callout`, `highlight`, or `pointer`. Full guide: `get_node diagram`.

## Reusable Components (`j2v-rhai-templates` — templates FIRST, never hand-roll)

If a video needs a device frame or grid/stack layout, a bundled
template already exists — check BEFORE writing `div`s. First call
`list_templates` filtered by category (`devices`, e.g. `iphone`, for mockups;
`layout`, e.g. `bento-grid`, for grids and flex rows/columns), then
`get_template "<tag>"` for the paste-ready snippet
(CLI: `j2v templates list --category devices`, `j2v templates show iphone`).
The full need→tag catalog lives in `get_doc agent/templates`. For repeated data-driven
components (stat cards, leaderboards, bar races) or per-frame reactive motion
(`={{ }}` / `onFrame`), pair with the `j2v-rhai-templates` skill
(`get_doc agent/templates` + `get_doc agent/frame-dynamics`).
