# Review, Visual Audit & QA Gate

Run in order (MCP tool or CLI — identical checks). Stop on any failure, fix the JSON, and re-run. Route all scratch outputs to `.j2v/`.

## 1. Schema & Timeline Validation (0 Errors, 0 Warnings Required)

`validate_project` · `j2v validate project.json --json`

- For offline/pre-TTS checks of `@word:` anchors, pass `alignMode: "estimate"` (`--align-mode estimate`). To check specific slices of a multi-scene project without cloning `project.json`, pass `scenes: ["0..4"]` (`--scenes 0..4` or scene IDs).
- Read exact RFC 6902 `path` (`/scenes/0/nodes/2/style/fontSize`).
- When using `@word:` refs, verify every referenced word exists verbatim in its `'narrator'` text and run `inspect_narrator_tokens` / `j2v inspect project.json --timings --json` to confirm word spans resolve cleanly.
- Warnings count: the validator flags **faded spoilers** (pre-mounted `opacity.from < 0.6`), **static text-card-only narrated scenes** (zero non-text visual centerpiece), **plain-text math formulas** inside `h1`–`h6`/`p`/`span` (use `<math>`), **per-scene linear `<progress>` bars** (≥3 scenes — move to root `overlays[]`), and **hardcoded scene durations shorter than narration**. Fix every warning before proceeding — a warning-clean validate is the gate.

## 1.5 Deterministic Layout Telemetry (`inspect_layout` — BEFORE Any PNG)

`inspect_layout` · `j2v inspect project.json --layout --time "scene_id@75%" --json`

- Run **before** `capture_strip` / `capture_frame`: catches sibling overlaps, wrapped pills/headlines, canvas dead zones, and WCAG contrast failures without rendering pixels.
- Defaults to `scene@75%` when `time` is omitted (`inspect_layout({ projectPath, scene, time })` in MCP). Audit one settled timestamp per scene (e.g. `"0@75%"`, `"1@75%"`) and fix JSON first — then spend GPU on filmstrips.
- Reads exact `overlaps[]` (`nodeA ↔ nodeB`, `area`, `ratio`), `emptyZones[]` (`"bottom 420px empty (y > 660)"`), `textMetrics[]` (`wrappedPillWarning`), and `contrastIssues[]` (`ratio` vs `threshold 4.5 / 3.0`). Zero overlaps + zero contrast issues is the gate to Step 2.
- `presenter` check: `j2v frame project.json -t "scene@60%" --inspect-overlay -o .j2v/presenter-inspect.png` draws each presenter action target as a dashed `#F97316` rect + `"N: verb"` badge — verify placement in one frame.
- `presenter` pacing check: extract one frame **mid-gesture** per ink verb (`-t "vo@word:<anchor> + 0.4s"`): ink must be visibly drawing or done, never absent; the pointer must ride the ink, never jump mid-travel. If a gesture is cut off or the pointer teleports, the narration is too dense — spread that section's `@word:` anchors ~4–5 words apart (see `reference/nodes/interactive-and-cues.md` §E) and re-strip.

## 2. Contact-Sheet Filmstrip (`strip.png`)

`capture_strip` · `j2v strip project.json -n 8 -c 4 -o .j2v/strip.png`

- For large multi-scene projects, use **batched paginated mode** in one call instead of external scripts or loops: `capture_strip({ projectPath: "project.json", scenes: ["0..14"], framesPerScene: 3, scenesPerSheet: 5, alignMode: "estimate", outputPath: ".j2v/qa.png" })` (CLI: `j2v strip project.json --scenes 0..14 --frames-per-scene 3 --scenes-per-sheet 5 -o .j2v/qa.png`), producing `.j2v/qa-01.png`, `.j2v/qa-02.png`, etc. from a single loaded project pass.

> [!TIP]
> In MCP environments, `capture_strip`, `capture_frame`, and `preview_svg` return the rendered image block directly in the tool response (`returnImage: true` by default), allowing AI agents to audit layout visually in a single turn without separate file-reading operations. For standalone SVG artwork, call `preview_svg({ svg, time: 1.5 })` or `preview_svg({ svgPath, time: 1.5 })` (omit `time` for `0.0s`) instead of building a wrapper project; CLI parity is `j2v svg-to-png <file.svg> --time 1.5 -o .j2v/preview.png`.

Inspect the filmstrip image visually against the **7-Point Visual, Genre & Spatial Audit** below before proceeding.

## 3. Settled-State Frame Spot-Checks (CRITICAL: Sample Settled States, Never Trigger Starts!)

`capture_frame` · `j2v frame project.json -t "scene_id@75%" -o .j2v/settled.png`

- **NEVER spot-check at the exact instant of a word trigger** (`-t "vo@word:effortless"`): at `t = trigger_start`, `animationIn` is at progress `0.0` (invisible!), producing a false blank frame.
- Always add `+ 0.6s` or sample at `~end + 0.5s` or `scene_id@75%` / `scene_id@85%`:
  ```powershell
  j2v frame project.json -t "vo@word:effortless~end + 0.6s" -o .j2v/spot-chart.png
  j2v frame project.json -t "scene-close@80%" -o .j2v/spot-close.png
  ```

## 4. The Mandatory 7-Point Visual, Genre & Spatial Audit

Before running `j2v render`, visually inspect your `strip.png` and settled `frame` PNGs for these 7 checks. **If any check fails, fix the JSON and re-extract the frame:**

| # | Audit Check | Pass Criteria | How to Fix if Failing |
| :--- | :--- | :--- | :--- |
| **1** | **Genre Authenticity (No Blue/Purple Grid Clone!)** | Video looks unmistakably like its genre (`news-brief` = BBC/Reuters daylight/crimson + sharp chyrons; `explainer` = Warm Paper `#F5EFE6` + serif + illustration; `stem-lecture` = Forest Chalkboard `#122620` or Ivory + geometry; `business-data` = FT Salmon `#FFF1E5` or Economist White). **Zero unrequested dark-blue/purple neon grids (`#090d16` + `pattern:grid`)!** | Replace dark-blue/purple `#090d16` + `pattern:grid` with the locked palette from `agent/design-and-typography` and remove `pattern:grid` / `pattern:blueprint`. |
| **2** | **Attentive Non-Text Visual Centerpiece (`≥45%` Stage)** | Every scene features a rich visual centerpiece (`img` photo, 10+ element `svg` illustration/diagram/map, `chart`, `compare` wipe, `math`+`3d`, or `rich-code`+`terminal`). **Zero scenes made only of `div` boxes and text!** | Add a real verified `img` photo (for news/real-world — **never AI-generated**), a multi-layer `svg` schematic, `chart`, or `compare` slider occupying 45–65% of the stage. |
| **3** | **Screen Space Occupancy (68%–82%, No Dead Deserts)** | Active content fills **68%–82%** of the frame height. No blank bottom 400px (`y > 600`) or empty right half (`x > 960`). | Wrap scene in a full-viewport shell (`height: "100%", boxSizing: "border-box", padding: "72px 112px", justifyContent: "spaceBetween"`). Add a Tier-3 bottom dock or lower-third chyron. |
| **4** | **Progressive Spatial Choreography (No Faded Spoilers at `0s`!)** | Comparing `@15%`, `@50%`, and `@85%` frames in `strip.png` shows **progressive spatial evolution**: `@15%` has a centered Hero Title or singular visual hook (zero faded future cards!), `@50%` docks the title and mounts the Visual Centerpiece + Card 1, and `@85%` mounts Card 2 / Terminal or swaps slots. | Remove `start: "0s"` + `opacity: 0.28` from secondary cards. Add Center-to-Corner `transform` docking on the Hero Title (`translate(420px, 280px) scale(1.38) → translate(0px, 0px) scale(1.0)`) and set `triggerBy: "vo@word:..."` + `animationIn: {"preset": "popIn"}` on secondary cards. |
| **5** | **Pill, Kicker & Text Integrity** | Zero 2-line wrapped pill badges, zero text spilling through borders, headlines ≤ 2 lines, zero overlapping callouts or mashed spans. | Add `"whiteSpace": "nowrap", "flexShrink": 0, "alignSelf": "flex-start"` on pills. Add `"gap": "12px"` between flex row spans. |
| **6** | **Component Liveness & Sizing** | `terminal` and `counter` stay visible until scene end; code/terminal windows aren't 70% empty; tables/charts have readable labels (`≥ 20px`). | Pin `terminal` and `counter` with `duration: "until:voice@end + 0.5s"` (put counter roll time in `attrs.rollDuration: "1.2s"`, progress fill in `attrs.fillDuration`!). |
| **8** | **Distinct Silhouettes (Anti-Clone)** | Strip thumbnails are distinguishable at a glance — different framing + centerpiece per scene, 1 monument + 1 full-bleed moment | Reshoot one scene with alternate framing/centerpiece; change palette token |
| **9** | **Motion + Build (outcome check)** | Lively scenes often have continuous motion + incremental reveals; flag if `@30%` has fewer cards than `@75%`; 2s-apart settled frames differ outside captions | Split single SVG into layers (base + pin/card per @word); add camera/compare/counter/float |
| **10** | **Every Visual Earns Its Sentence** | No decorative filler: each photo/diagram/chart proves the sentence spoken over it | List 3 weakest frames, swap asset / split beat / cut sentence, re-strip |
| **11** | **Information Density (New Proof Every 3-4s)** | Chapters hold 2-3 beats; 2s-apart settled frames differ outside captions; no 9s monologue over one layout | Split chapter into subscene slot-swaps or `svg` step/draw/highlight beats |
| **7** | **Closing CTA / Payoff Dwell** | The final scene's takeaway / CTA bar is visible in the settled strip frame and holds for `≥ 3.0s`. | Anchor the closing takeaway/CTA to `voice@start + 0.4s`, never the last word of the voiceover. |

## 5. Editorial Self-Critique Pass (Before Final Render)

Technical QA passing is not enough. After the 10/11-check table:

1. Write down the 3 weakest strip frames (which visual fails to prove its sentence?).
2. For each: swap the asset (you over-gathered spares in `agent/storyboard` S3), split one beat into two sub-beats, or cut the sentence.
3. Re-run `strip` + settled `frame` checks. Ship only when every frame earns its place.

## 6. Final Render

`render_video` · `j2v render project.json -o .j2v/final.mp4` (transparent overlay: project background `"transparent"` + `-o .j2v/out.webm --alpha`).

## 7. Defect Triage Quick Reference

| Symptom | Root Cause & Exact Fix |
| :--- | :--- |
| **Viewer can read the whole scene at `t = 0s` / all cards appear faded then brighten** | Faded-spoiler slide deck: cards mounted at `0s` with `animations[]` `"from": 0.28`. `j2v validate` now warns at `/scenes/<n>/nodes/<i>/animations/<j>/properties/opacity/from`. Remove the `0s` mounts: keep only the centered Hero Title at `0s` (no `animationIn`), dock it on Beat 1, and mount each card on `triggerBy: "vo@word:..."` + `animationIn`. Dim (`1.0 → 0.45`) only cards that were already read. |
| **`@15%`/`@50%`/`@85%` strip frames look identical (only brightness changes)** | Zero progressive spatial evolution: everything pre-placed in one flex shell. Move the scene into a `position: "relative"` stage (Blueprint 5) with absolute slots, and add motion beats at ~20/50/75% (`animationIn` mounts, `animationOut` slot swap, `camera` push/pull). |
| **First frame of the video is blank / black** | The opening node has an `animationIn` (all presets start at `opacity: 0`), or nothing mounts until a later `@word:`. Give the hero/hook no `animationIn` and seed its dock position with `animations[]` `"from"` so it is fully composed at `t = 0s`. |
| **Video looks like a generic dark-blue/purple dashboard with grid lines** | Used the banned `#090d16` + `#38bdf8` + `pattern:grid` cliché. Switch to the Genre Palette in `agent/design-and-typography` (`#F5EFE6` Warm Paper, `#F4F5F7` Broadcast, `#FFF1E5` FT Salmon, `#122620` Chalkboard) and delete `pattern:grid`. |
| **Scene looks like a PowerPoint slide with only text boxes** | Missing a Visual Centerpiece (validator warns on text-card-only narrated scenes). Dedicate 45–65% of the stage to a `<diagram>`/`<flow>` with `steps`, a multi-element `<svg>` + `onFrame`/Rhai animation, `<math>`, `<chart>`, `<icon>` choreography, or a real `<img>` + `<camera>`. |
| **Every scene has its own resetting progress bar / fake motion dot** | Scene-local `<progress>` bars (validator warns when repeated in ≥3 scenes) or a tiny bouncing dot over static cards do not create engaging video. Remove per-scene `<progress>` nodes, put at most ONE global progress bar in root `overlays[]`, and animate the actual subject visual (`agent/nodes/graphics-and-fx` §2b). |
| **Math formulas look ugly in `h2`/`p` (e.g. `(log n)^(log n) < n / log n`)** | Plain typography used instead of `<math>` (validator warns on formula syntax in text nodes). Replace with `{"tag": "math", "content": "...", "style": {"width": "...", "height": "..."}}`. |
| **Scene cuts off narration before the last words finish** | Hardcoded numeric `scene.duration` or mismatched TTS cache between `inspect` and `render`. Always set `"duration": "until:<vo>@end + 0.6s"` (or omit `duration`), keep the project-local `assets/tts/` store (or matching `tts.cacheDir`), and check `inspect_timeline` for `narrator-exceeds-scene-duration` warnings. |
| **`counter` or `progress` disappears after 1.2s** | Put `"duration": "1.2s"` at the node level instead of inside `attrs`. Set node `"duration": "until:voice@end + 0.5s"` and `"attrs": {"rollDuration": "1.2s"}` on `counter` (or `"fillDuration": "1.2s"` on `progress`). |
| **Lower 400–600px of screen is empty** | Content used fixed `top` or short cards without a full-height flex shell. Use `height: "100%", boxSizing: "border-box", justifyContent: "spaceBetween"` + a Tier-3 bottom dock or chyron. |
| **Pill badge text wraps & clips border** | Set `"alignSelf": "flex-start", "whiteSpace": "nowrap", "flexShrink": 0`, remove fixed `width`, keep ≤ 3 words. |
| **`terminal` disappears mid-scene** | Scripted `terminal` auto-unmounts when typing finishes. Add `"duration": "until:voice@end + 0.5s"` on `terminal`. |
| **Inline `svg` paths/strokes invisible** | Check `stroke-width >= 3` and valid color syntax. `${variable}` **does** expand inside inline `svg` `content`; `currentColor` follows `style.color`. For glyphs use `<icon>` with `color: "${accent}"`. |
| **`border: "2px solid ${border}"` missing** | Shorthand border variable parsing trap. Use `"borderWidth": "2px", "borderStyle": "solid", "borderColor": "${border}"`. |
