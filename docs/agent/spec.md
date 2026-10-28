# Director SPEC: Adjectives to Numbers & Anti-Slop Contract

Turn every aesthetic adjective into an explicit number and layout architecture before writing JSON. No SPEC = no JSON.

## SPEC Template (copy, fill, get approval)

```
ARCHETYPE: promo-launch | explainer | coding-tutorial | business-data | vertical-short | stem-lecture | news-brief | recap-digest
PALETTE (70-25-5):
  Primary Scenes (70% ground / 25% surface / 5% accent):
    bg #090d16, surface #131c2e (+5% L* step), surfaceAlt #1b263b, text #f8fafc, muted #94a3b8, accent #38bdf8 (<5% area)
  Contrast Chapter / Payoff Scene (breaks visual monotony):
    bg #0f172a with radial spotlight rgba(56,189,248,0.14) OR inverted editorial chapter bg #f8fafc, surface #ffffff, text #0f172a, accent #0284c7
TYPE:
  Display: Inter / Cabinet Grotesk 800 at 72–96px (lineHeight 0.96, letterSpacing -0.03em, max 2 lines / ≤36 chars)
  Section Head: Inter 700 at 48–60px (lineHeight 1.08, letterSpacing -0.02em)
  Body: Inter 400/500 at 28–34px (lineHeight 1.45, max width 720px)
  Code / Data / Table: JetBrains Mono / tabular-nums at 22–26px (never <20px)
SPACE & DENSITY CONTRACT:
  Canvas: 1920x1080 (outer safe padding: 80px top/bottom, 120px left/right; boxSizing: border-box)
  Occupancy: 68%–82% of safe area filled; max unclosed empty void ≤28% of screen
  Scene Layout Map:
    Scene 1: 60/40 Split Stage (left narrative + right comparison stack)
    Scene 2: 3-Tier Command Center (top header 15% + center DAG/diagram 60% + bottom telemetry dock 20%)
    Scene 3: High-Contrast Chapter Poster / Monument Payoff (centered hero + 3-column metric strip + CTA bar)
MOTION & TIMING:
  Skeletons mount at 0s / voice@start+0.15s; @word: anchors drive focal reveals (counters, highlights, typing)
  Entrances: cubic-bezier(0.16, 1, 0.3, 1) 0.6s; Exits: easeIn 0.35s; Stagger: 80ms; Static reading hold ≥65% of scene
SOUND:
  voice 1.0, music bed 0.14–0.18 loop, subtle SFX 0.8 on focal impacts
BANNED CHECK:
  no >28% dead bottom/right voids, no identical bg across all scenes, no wrapping pill badges, no late-word card pop-ins, no orphaned arrows, no drift-while-read
```

## 1. The Canvas Density & Occupancy Contract

A video frame is an instantaneous poster, not a scrollable webpage. Viewers cannot scroll past awkward wraps or empty halves.

1. **The 68%–82% Screen Occupancy Rule**:
   - Intentional content (typography, surfaces, diagrams, media, and bottom docks) must occupy **68% to 82%** of the safe frame height (`y = 80px` to `y = 1000px` in 1080p).
   - **Maximum Unclosed Void ≤ 28%**: Never strand a header and two short cards in the top 450px leaving the lower 500px (`y = 580..1080`) or right half (`x = 960..1920`) as an empty desert.
2. **Three Roles Per Scene (The 1 + 2 + Chrome Formula)**:
   - **1 Dominant Focal Element**: Hero headline monument, 60% width code/UI stage, primary chart, or flow diagram.
   - **2 Supporting Elements**: Counter callout card, context rail, comparison column, or bottom 3-metric telemetry bar that closes the vertical frame.
   - **1 Atmospheric Ground Layer**: Tonal surface step, off-center radial spotlight (`cx: 65%, cy: 45%`), chapter color shift, or subtle structural grid (`opacity: 0.18–0.30`).
3. **Disciplined Asymmetry Inside Symmetric Margins**:
   - Keep outer scene padding symmetric (`padding: "80px 120px"` on 16:9; `"160px 64px 280px 64px"` on 9:16) with `boxSizing: "border-box"`.
   - Inside the safe box, use asymmetric 60/40 or 40/60 splits or a 3-tier vertical distribution (`justifyContent: "spaceBetween"`).
   - Establish **at most 2 horizontal left-alignment axes** per scene.

## 2. The 70-25-5 Surface Budget & Chapter Progression

1. **70–75% Ground**: Sets atmospheric temperature (`#090d16` obsidian, `#f6f1e7` warm paper, `#1e3a8a` blueprint, `#1e3a32` chalkboard).
2. **20–25% Elevated Surfaces**: Separated from ground by a **4%–8% lightness tone step** (`#131c2e` on `#090d16`, or `#ffffff` on `#f1f5f9`), optionally anchored by a crisp `2px` border or `4px–6px` solid accent bar (`borderLeft: "6px solid #38bdf8"`).
3. **< 5% Accent**: Exactly **one** primary accent hue per scene, reserved strictly for the payoff word, focal KPI number, or active UI state. If everything is highlighted, nothing is.
4. **Mandatory Scene-to-Scene Visual Variety (No Clone Scenes)**:
   - **NEVER** repeat the exact same flat background + grid pattern across every scene in a multi-scene video.
   - Alternate layout geometries between consecutive scenes (e.g., `60/40 Split` → `3-Tier Command Center` → `Full-Bleed Color Chapter` → `Asymmetric Diagram + Dock`).
   - Shift background energy on act breaks or payoff scenes (e.g., move from deep obsidian `#090d16` to a warm slate spotlight `#111c33`, or use an inverted high-contrast chapter scene).

## 3. Hard Numeric Bans (Anti-AI-Slop Rules)

| Slop Defect | Why It Fails in Video | Hard Numeric Rule in J2V | Approved Replacement |
| :--- | :--- | :--- | :--- |
| **Bottom / Right Dead-Space Deserts** | Content pinned to `top: 90px..480px` leaves 50% of 1080p blank and amateurish. | Unclosed void **≤ 28%** of viewport; root shell must use `height: "100%"` + `justifyContent: "spaceBetween"` or `"center"`. | Use 3-Tier Command Center (Header + Stage + Bottom Dock) or full-height 60/40 Split Stage. |
| **Late-Word Container Pop-In ("Word Trigger Trap")** | Tying a card's `triggerBy` to word #25 leaves the screen half-empty for 7 seconds. | Structural containers mount at **`0s` or `voice@start + 0.15s`**. | Mount both cards/panes early; use `@word:` to trigger counters, active borders, highlights, or typing. |
| **Orphaned Flex Arrows / Dividers** | Untimed `→` arrows sit in empty space before delayed step cards appear. | **0 untimed dividers** between timed siblings. | Group `[Arrow + Step Card]` inside one timed wrapper, or give the arrow `triggerBy: "stepCard@start"`. |
| **Wrapping / Clipping Pill Badges** | Flex stretch or missing `nowrap` wraps badge text onto 2 lines, spilling out of the capsule. | All pills MUST have `whiteSpace: "nowrap"`, `flexShrink: 0`, `alignSelf: "flex-start"`, and **≤ 3 words**. | Prefer clean unboxed uppercase kickers (`letterSpacing: "2px"`, `color: "${accent}"`) over pills on every scene. |
| **Monochromatic Scene Cloning** | Copy-pasting `#0b0f19` + `pattern:grid` across 9 scenes fatigues the viewer in 10 seconds. | Max **2 consecutive scenes** with identical background + layout structure. | Rotate across 60/40 split, 3-tier dock, spotlight hero, and color-chapter scenes. |
| **3-Line Headline Creep** | Long headlines take >3s to parse and crowd out visual proof. | Headlines **≤ 2 lines** (**≤ 36 chars** @1080p, **≤ 24 chars** @9:16); max 3 font sizes per scene. | 1 punchy 2-line display title + 1 concise lead sentence (`28–32px`). |
| **Miniature Text in Tables / Code / Charts** | 14–15px text inside a 480px box looks tiny and turns to mush on mobile. | Body **≥ 28px**, code/terminal/table cells **≥ 20–24px**, chart labels **≥ 18px**. | Size code/terminal containers to match line count and fill remaining vertical space with output/metric cards. |
| **Drift-While-Reading & Numeric Bounce** | Floating text hurts legibility; spring-bouncing a counter shows false numbers. | **0 post-entrance drift** on text; **0 spring overshoot** on `<counter>`, `<text>`, or `opacity`. | Land briskly (`cubic-bezier(0.16,1,0.3,1)`), then hold dead still for ≥65% of the scene. |
| **Web-Only CSS** | `@keyframes`, `transition:`, `animation:` are ignored by the Skia engine. | **0 CSS transitions/animations**. | Use J2V `animationIn`, `animationOut`, `animations[]`, or `onFrame` / `={{ }}`. |
