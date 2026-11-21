# SFX Analysis Summary

Source: [Kenney](https://kenney.nl/) (CC0). Keyboard keypresses: Keyboard Soundpack #1 by unicae_games (CC0).

Use this as planning guidance for choosing tasteful SFX. Prefer low/medium high-frequency risk sounds for polished videos; reserve bright/high-risk files for tiny accents, chaotic tones, or deliberate glitches.

## Signal Guide

- `brightness`: warm / balanced / bright, based on spectral centroid and high-frequency energy.
- `highFrequencyRisk`: low / medium / high. High-risk SFX can feel sharp, hissy, clicky, or fatiguing if repeated.
- `brightBurden`: high-frequency energy weighted by level and duration. This separates sustained glassy ringing from short clicks.
- `highActiveDuration`: how long bright energy stays active above a useful level.
- `envelopeShape`: transient / textured / continuous. Continuous bright sounds are more fatiguing than sparse textured sounds.
- `transient.sharpness`: higher values feel clickier or more percussive.
- `duration`: short sounds work for UI and typing; longer sounds work for reveals and transitions.

## Safest General Picks

- `impact/impactSoft_medium_001.wav` — 0.18s, warm, low HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_medium_004.wav` — 0.15s, warm, low HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_medium_002.wav` — 0.14s, warm, low HF risk, transient; use for hard transition, major reveal
- `interface/bong_001.wav` — 0.12s, warm, low HF risk, textured; use for general accent
- `impact/impactSoft_medium_003.wav` — 0.14s, warm, low HF risk, textured; use for hard transition, major reveal
- `impact/impactSoft_medium_000.wav` — 0.12s, warm, low HF risk, textured; use for hard transition, major reveal
- `interface/click_003.wav` — 0.01s, balanced, low HF risk, continuous; use for button press, selection, simulated user action
- `interface/click_002.wav` — 0.01s, balanced, low HF risk, continuous; use for button press, selection, simulated user action
- `interface/click_005.wav` — 0.01s, balanced, low HF risk, continuous; use for button press, selection, simulated user action
- `ui/click2.wav` — 0.06s, balanced, low HF risk, continuous; use for button press, selection, simulated user action
- `ui/rollover2.wav` — 0.06s, balanced, low HF risk, continuous; use for general accent
- `interface/glitch_002.wav` — 0.03s, bright, low HF risk, continuous; use for chaotic accent, comedic interruption, tiny accent only
- `impact/impactSoft_heavy_003.wav` — 0.54s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_heavy_004.wav` — 0.50s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_heavy_002.wav` — 0.57s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_heavy_001.wav` — 0.57s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactSoft_heavy_000.wav` — 0.51s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/footstep_wood_004.wav` — 0.25s, warm, medium HF risk, transient; use for general accent
- `impact/footstep_wood_002.wav` — 0.25s, warm, medium HF risk, transient; use for general accent
- `impact/footstep_wood_000.wav` — 0.25s, warm, medium HF risk, transient; use for general accent
- `impact/footstep_wood_001.wav` — 0.25s, warm, medium HF risk, transient; use for general accent
- `impact/impactWood_medium_003.wav` — 0.33s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactWood_medium_001.wav` — 0.33s, warm, medium HF risk, transient; use for hard transition, major reveal
- `impact/impactWood_medium_000.wav` — 0.33s, warm, medium HF risk, transient; use for hard transition, major reveal

## Lower-Risk Picks By Use Case

- button press: `interface/click_003.wav` (low), `interface/click_002.wav` (low), `interface/click_005.wav` (low), `ui/click2.wav` (low), `interface/click_001.wav` (medium)
- selection: `interface/click_003.wav` (low), `interface/click_002.wav` (low), `interface/click_005.wav` (low), `ui/click2.wav` (low), `interface/click_001.wav` (medium)
- toggle: `interface/switch_007.wav` (medium), `interface/switch_002.wav` (medium), `interface/switch_006.wav` (medium), `interface/switch_005.wav` (medium), `ui/switch11.wav` (medium)
- card reveal: `casino/card-slide-1.wav` (medium), `casino/card-place-1.wav` (high), `casino/card-fan-2.wav` (high), `casino/card-slide-8.wav` (high), `casino/card-slide-3.wav` (high)
- swipe: `casino/card-slide-1.wav` (medium), `casino/card-place-1.wav` (high), `casino/card-fan-2.wav` (high), `casino/card-slide-8.wav` (high), `casino/card-slide-3.wav` (high)
- sequential item: `casino/card-slide-1.wav` (medium), `casino/card-place-1.wav` (high), `casino/card-fan-2.wav` (high), `casino/card-slide-8.wav` (high), `casino/card-slide-3.wav` (high)
- panel opening: `casino/cards-pack-open-1.wav` (high), `casino/cards-pack-open-2.wav` (high)
- soft reveal: `casino/cards-pack-open-1.wav` (high), `casino/cards-pack-open-2.wav` (high)
- success: `impact/impactBell_heavy_000.wav` (medium), `impact/impactBell_heavy_003.wav` (medium), `impact/impactBell_heavy_004.wav` (medium)
- logo payoff: `impact/impactBell_heavy_000.wav` (medium), `impact/impactBell_heavy_003.wav` (medium), `impact/impactBell_heavy_004.wav` (medium)
- reveal confirmation: `impact/impactBell_heavy_000.wav` (medium), `impact/impactBell_heavy_003.wav` (medium), `impact/impactBell_heavy_004.wav` (medium)
- major reveal: `impact/impactSoft_medium_001.wav` (low), `impact/impactSoft_medium_004.wav` (low), `impact/impactSoft_medium_002.wav` (low), `impact/impactSoft_medium_003.wav` (low), `impact/impactSoft_medium_000.wav` (low)
- hard transition: `impact/impactSoft_medium_001.wav` (low), `impact/impactSoft_medium_004.wav` (low), `impact/impactSoft_medium_002.wav` (low), `impact/impactSoft_medium_003.wav` (low), `impact/impactSoft_medium_000.wav` (low)
- chaotic accent: `interface/glitch_002.wav` (low), `interface/error_005.wav` (medium), `interface/error_006.wav` (medium), `interface/glitch_004.wav` (medium)

## Family Summary

- `casino/`: 51 files; HF risk low/medium/high = 0/10/41; avg high-frequency energy 0.59
- `impact/`: 90 files; HF risk low/medium/high = 5/85/0; avg high-frequency energy 0.08 (19 unapproved footstep variants stripped from the bundle)
- `interface/`: 20 files; HF risk low/medium/high = 5/14/1; avg high-frequency energy 0.25
- `ui/`: 48 files; HF risk low/medium/high = 2/14/32; avg high-frequency energy 0.57
- `keyboard/`: 32 files; 48kHz stereo keypresses for per-character typing sync (not included in the HF-risk analysis; treat as bright transient accents and keep them quiet)

## Selection Rules

- Prefer low-risk SFX for repeated UI actions, text ticks, and dense sequences.
- Use medium-risk SFX for isolated reveals or when the motion needs a crisp edge.
- Avoid high-risk SFX for repeated ticks, long sequences, or polished/deadpan tones.
- Treat continuous bright SFX as more fatiguing than sparse/textured bright SFX.
- If using a bright SFX, keep it short, quiet, and isolated.
- Match SFX timing to the visual landing or start depending on the gesture: clicks at press/start, reveals at resolution/payoff.
