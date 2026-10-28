# Review, Visual Audit & QA Gate

Run in order (MCP tool or CLI — identical checks). Stop on any failure, fix the JSON, and re-run. Route all scratch outputs to `.j2v/`.

## 1. Schema & Timeline Validation (0 Errors, 0 Warnings Required)

`validate_project` · `j2v validate project.json --json`

- Read exact RFC 6902 `path` (`/scenes/0/nodes/2/style/fontSize`).
- When using `@word:` refs, verify every referenced word exists verbatim in its `<narrator>` text and run `j2v inspect project.json --timings --json` to confirm word spans resolve cleanly.

## 2. Contact-Sheet Filmstrip (`strip.png`)

`capture_strip` · `j2v strip project.json -n 8 -c 4 -o .j2v/strip.png`

Inspect the filmstrip image visually against the **6-Point Visual & Spatial Audit** below before proceeding.

## 3. Settled-State Frame Spot-Checks (CRITICAL: Sample Settled States, Never Trigger Starts!)

`capture_frame` · `j2v frame project.json -t "scene_id@75%" -o .j2v/settled.png`

- **NEVER spot-check at the exact instant of a word trigger** (`-t "vo@word:effortless"`): at `t = trigger_start`, `animationIn` is at progress `0.0` (invisible!), producing a false blank frame.
- Always add `+ 0.6s` or sample at `~end + 0.5s` or `scene_id@75%` / `scene_id@85%`:
  ```powershell
  j2v frame project.json -t "vo@word:effortless~end + 0.6s" -o .j2v/spot-chart.png
  j2v frame project.json -t "scene-close@80%" -o .j2v/spot-close.png
  j2v frame project.json -t "scene-hook@75%" -w 360 -o .j2v/mobile-legibility.png
  ```

## 4. The Mandatory 6-Point Visual & Spatial Audit

Before running `j2v render`, visually inspect your `strip.png` and settled `frame` PNGs for these 6 defects. **If any check fails, fix the JSON and re-extract the frame:**

| # | Audit Check | Pass Criteria | How to Fix if Failing |
| :--- | :--- | :--- | :--- |
| **1** | **Screen Space Occupancy (No Dead Deserts)** | Active content fills **68%–82%** of the frame height. No blank bottom 400px (`y > 600`) or empty right half (`x > 960`). | Wrap scene in a full-viewport shell (`height: "100%", boxSizing: "border-box", padding: "80px 120px", justifyContent: "spaceBetween"`). Add a Tier-3 bottom telemetry/verdict dock under short tables/diagrams. |
| **2** | **Structural Completeness Across Time** | No half-empty comparison grids or orphaned `→` arrows floating in empty space during the first half of a scene. | Mount structural cards/columns at `0s` or `voice@start + 0.15s`. Group `[→ + Step Card]` in one timed wrapper or trigger only internal counters/highlights on `@word:`. |
| **3** | **Pill, Kicker & Text Integrity** | Zero 2-line wrapped pill badges, zero text spilling through borders, headlines ≤ 2 lines, zero mashed spans (`"VOICESupertonic"`). | Add `"whiteSpace": "nowrap", "flexShrink": 0, "alignSelf": "flex-start"` (or switch to an unboxed uppercase kicker). Add `"gap": "12px"` between flex row spans. |
| **4** | **Scene-to-Scene Visual Variety** | Consecutive scenes vary layout geometry (Split → 3-Tier Dock → Monument/Chapter) and background atmosphere (spotlight shift, split-stage tone step, or color chapter). | Never repeat the exact same flat `#0b0f19` + `pattern:grid` across every scene. Add off-center radial spotlights (`cx: 65%, cy: 50%`), dual-tone split stages, or an inverted chapter scene. |
| **5** | **Component Liveness & Sizing** | `<terminal>` stays visible until scene end; code/terminal windows aren't 70% empty; waveforms show active bars; tables/charts have readable labels (`≥ 20px`). | Pin `<terminal>` with `duration: "until:voice@end"`; set code/terminal `fontSize: 22` and match box height to line count; pair charts/tables with KPI summary cards. |
| **6** | **Closing CTA / Payoff Dwell** | The final scene's CTA bar (`$ cargo install …`, URL, or QR) is visible in the settled strip frame and holds for `≥ 3.0s`. | Never anchor the CTA to the last word of the voiceover (`word:today`). Trigger it at `voice@start + 0.4s` or the first sentence. |

## 5. Final Render

`render_video` · `j2v render project.json -o .j2v/final.mp4` (transparent overlay: project background `"transparent"` + `-o .j2v/out.webm --alpha`).

## 6. Defect Triage Quick Reference

| Symptom | Root Cause & Exact Fix |
| :--- | :--- |
| **Lower 400–600px of screen is empty** | Content used fixed `top` or short cards without a full-height flex shell. Use `height: "100%", boxSizing: "border-box", justifyContent: "spaceBetween"` + a Tier-3 bottom summary row. |
| **Pill badge text wraps & clips border** | Flex column stretched or constrained the pill. Set `"alignSelf": "flex-start", "whiteSpace": "nowrap", "flexShrink": 0`, remove fixed `width`, keep ≤ 3 words. |
| **Right half of screen is blank for 7s** | Second comparison card triggered on a late `@word:`. Mount both cards at `voice@start + 0.15s`; use `@word:` to roll the counter or highlight the border. |
| **Floating arrows (`→`) pointing at nothing** | Arrow node has no `triggerBy` while step cards are delayed. Wrap `[Arrow + Step Card]` in one flex container with a shared `triggerBy`. |
| **`<terminal>` disappears mid-scene** | Scripted `<terminal>` auto-unmounts when typing finishes. Add `"duration": "until:voice@end"` on the `<terminal>` node. |
| **Empty white/dark card sits blank for 3s** | Card mounted at `0s` while inner `<counter>` triggered at `@60%`. Give the card and its counter the same trigger (or ≤0.15s stagger). |
| **Inline `<svg>` paths/strokes invisible** | `${variable}` does NOT expand inside inline `<svg>` `content` strings. Use literal `#hex` colors inside SVG markup and `stroke-width >= 3`. |
| **`border: "2px solid ${border}"` missing** | Shorthand border variable parsing trap. Use `"borderWidth": "2px", "borderStyle": "solid", "borderColor": "${border}"`. |
| **Spot-check PNG is blank at `@word:x`** | Sampled at `t = trigger_start` (animation progress 0.0). Sample at `vo@word:x~end + 0.5s` or `scene@75%`. |
| **Punchline sliced by scene transition** | Transition overlaps the last `0.5×D_trans` of the outgoing scene. Extend scene hold by `+ 0.5s`. |
