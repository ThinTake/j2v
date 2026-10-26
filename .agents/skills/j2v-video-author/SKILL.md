---
name: j2v-video-author
description: Author broadcast-quality videos with the native J2V JSON-to-Video engine. Use this skill whenever the user mentions video, launch video, explainer, promo, social clip, vertical short, ad, narration, voiceover, timeline, J2V, project.json, scenes, animation, captions, charts, code walkthrough, or needs to validate, strip, frame, or render a video — even if they don't say J2V explicitly.
---

# J2V Video Author

Build native 1080p/4K videos with J2V (Rust + Skia, no browser). Narration drives the clock via a topological DAG — visuals anchor to speech, never hardcoded timestamps.

CLI: `C:\rust\target\release\j2v.exe` (fallback `C:\rust\target\debug\j2v.exe`). Alias below as `j2v`.

## The 7-Step Loop (follow in order)

1. **The One Thing.** One headline, one viewer doing one real task, one concrete datum traveling hook → payoff. Pick format: `1920x1080` landscape or `1080x1920` vertical, duration budget.
2. **Three Storylines (words only, no JSON yet for >15s videos).** Propose A (direct), B (metaphor/medium-driven), C (bold). Each: first 2s + beat chain + look + voice in 1 line each. Wait for pick.
3. **Director SPEC.** Convert adjectives to numbers — see `references/spec.md`. Write hexes, px + % of H, easings, damping ratios. Enforce BANNED defaults.
4. **Speech & DAG skeleton.** Write narration script first. Anchor visuals: `start: "voice@start + 0.3s"`, `duration: "until:voice@end"`. See `references/project-schema.md` + `references/sound-and-voice.md`.
5. **Layout & composition.** Taffy Flexbox + specialized nodes. Persistent branding in root `overlays: []`. Read only the `references/nodes/*.md` files the scene needs.
6. **Motion & mix.** Asymmetric easings (exits 40–50% shorter), overlap 30–50%, stagger, reading holds. Music `0.14–0.2` under voice `1.0`. See `references/motion-recipes.md`.
7. **Verification gate (mandatory).** `validate` → `strip` → `frame` → `render`. See `references/review-and-qa.md`. Never deliver unvalidated JSON.

For clips <10s or single-fix tasks, steps 2–3 collapse to a 5-line mini-SPEC. All other steps stay.

## Contract Rules

- camelCase JSON only. `tag`, `id` (no whitespace), `start`/`triggerBy`, `duration`/`until:`/`end`.
- Visual nodes default to scene end if no end given. Overlay nodes with no timing span the whole video.
- Never use CSS `@keyframes`, `transition:`, web-only properties. Never animate opacity with springs.
- Typography floors: hero 4–9% of H, body ≥2.6% (28px @1080p), max 6 words/hero line, 90% action-safe / 80% title-safe. Details in `references/design-and-typography.md`.
- BANNED by default: dark void + floating neon orbs, text drifting while read, 3 generic rounded cards in a row, identical slide-ups everywhere, docked corner logo. Full list in `references/spec.md`.

## CLI Dispatch

```powershell
j2v validate project.json --json          # must be 0 errors, 0 warnings
j2v duration project.json --json          # pace estimate 150 WPM when offline
j2v inspect project.json --json           # DAG intervals
j2v strip project.json -n 8 -c 4 -o out/strip.png
j2v frame project.json -t "scene_id@50%" -o out/spot.png
j2v render project.json -o out/final.mp4  # --alpha needs .webm + transparent bg
j2v patch project.json -p '[{"op":"replace","path":"/meta/title","value":"X"}]' --dry-run
```

MCP (`j2v mcp`): `validate_project`, `inspect_timeline`, `capture_strip`, `capture_frame`, `patch_project`, `render_video`.

## Reference Map (progressive disclosure)

- `references/spec.md` — numbers + BANNED list. Read every video.
- `references/story-and-pacing.md` — 3-storyline templates, beats, reading holds.
- `references/design-and-typography.md` — scale, palettes, safe zones, H.264 banding.
- `references/motion-recipes.md` — easings, stagger, springs, transition picker.
- `references/project-schema.md` — Project/Scene/overlays + Nom grammar + DAG.
- `references/animation-and-transitions.md` — full preset/easing catalog.
- `references/css-styles.md` — Flexbox/Grid/borders/text properties.
- `references/sound-and-voice.md` — narrator schema, mix levels, captions.
- `references/review-and-qa.md` — checklist, strip inspection, defect triage.
- `references/nodes/*.md` — load per-scene only: typography, containers, code-and-terminal, data-display, tables, media, graphics-and-fx, interactive-cues, math-and-3d.
