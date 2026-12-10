# Storyboard Brief & 3-Phase Build (Foundation → Story → Polish)

Write this brief in words before any JSON. It is the success contract:
if a frame does not serve the brief, it gets cut or swapped — no matter
how polished it looks.

## 1. The Brief Template (copy, fill, get approval)

```
TITLE: <working title, 4–8 words>
VIEWER TASK: <what the viewer can do/decide after watching>
ONE DATUM: <single concrete fact/number traveling hook → payoff>
FORMAT: <1920x1080 16:9 | 1080x1920 9:16 | 1080x1080 1:1> · LENGTH: <~25s | ~60s | ~3min>
CHAPTERS (3–7, each 1 line: name + archetype + visual node tag + what physically moves):
  1. <Hook> — <Split-State / Metaphor / Monument> — <diagram / svg+onFrame / math / photo+camera> — <motion verb, NOT "cards fade in">
  2. <Build> — <Action-Verb / Physical Metaphor / Data Proof> — <svg+onFrame / chart / rich-code+terminal> — <motion verb>
  3. <Payoff/CTA> — <Payoff> — <visual> — <motion verb>
GLOBAL OVERLAYS: <optional single root overlays[] progress bar + watermark — NEVER per-scene progress bars>
NARRATION DRAFT: <1–2 sentences per chapter, natural speech, no jargon walls>
VOICE: <chosen voice id + service:model per language/role — or "ASK" until the user picks>
ASSET SHORTLIST: <15–20 candidates gathered, best 5–8 circled per chapter>
SUCCESS LOOKS LIKE: <strip thumbnails differ; @30% fewer cards than @75%; 2s-apart frames differ>
```

Rules for the brief:

- **Chapters, not scenes-that-drag.** Aim for 3–7 chapters; each chapter
  holds 2–3 beats (3–4s per beat). One 9s monologue over one static layout
  always loses to three 3s supporting visuals (photo → map → chart, or
  diagram step → highlight → payoff number).
- **One datum travels.** Pick the single number/fact/image the viewer must
  remember and repeat it visually (hook → evidence → payoff), not just verbally.
- **Visual proof & real motion per chapter.** Every chapter names its
  proof node (`img`+`camera`, `<diagram>`/`<flow>` with `steps`, param-driven
  `<svg>` + `onFrame`/Rhai, `<math>`, `<chart>`, `<icon>` choreography,
  `<compare>` wipe, `<rich-code>`+`<terminal>`, `<table>`) **and** what
  physically moves on `@word:` beats. A chapter whose proof is "2 text cards"
  or whose motion is "fadeInUp + top progress bar" is rejected — rewrite it
  using a Visual Choreography Archetype from `agent/spec` §2c.
- **No cookie-cutter card factories.** When scripting multi-scene projects
  (e.g. via `run_rhai` or Python), never stamp 10+ scenes from one `card()`
  layout helper. Each scene must author its own bespoke visual stage matching
  its spoken metaphor or process.

## 2. Phase 1 — Foundation (tokens + empty shells, no story yet)

1. Lock design tokens: `variables` (bg/surface/text/muted/accent/border),
   2–3 fonts, corner language (`0–4px` sharp / `8–16px` editorial / `20px+` bento).
   Include one contrast Color-Chapter (inverted bg) for act breaks.
2. Build empty shells for every chapter (header slot + visual stage slot +
   bottom dock slot) with real padding (`72px 112px` on 16:9,
   `180px 64px 340px 64px` on 9:16). `validate` + `strip` the shells:
   occupancy 68–82%, zero dead deserts, Frame 0 composed.
3. Do not write narration-synced nodes until the shells pass. A weak
   foundation guarantees N weak scenes — fix tokens/geometry here, cheap.

## 3. Phase 2 — Story (beats + asset selection + self-critique)

1. Gather **15–20 asset candidates** into `.j2v/assets/` (photos via
   `assets fetch-photo`, or bespoke `svg` studies). Chapters share the pool;
   each chapter uses only its strongest 2–3. Goal: select, not scrounge.
2. Write narration first (1 narrator per chapter, 1–3 natural sentences).
   **Confirm the voice before you write narrator nodes**: if the user has not
   named one (or the video needs several for different languages/roles), offer
   3–5 candidates and let them choose. Then encode beats: hero dock on pivot word 1,
   visual proof on word 2, supporting card/highlight on word 3. Prefer
   **param-driven `svg`** (`step`/`draw`/`highlightIds` from `word.index`) when the
   geometry must stay one document; prefer **layered mounts** when beats need
   distinct `animationIn` entrances. See `agent/motion-recipes` Pattern 2/2b.
3. Self-critique pass (mandatory before polish): list the 3 weakest strip
   frames — which visual fails to prove its sentence? Swap the asset, split
   the beat, or cut the sentence. Re-strip until every frame earns its place.

## 4. Phase 3 — Polish (sound + citations + motion continuity)

1. Music bed (`assets music --mood <genre>`) with ducking under narration;
   `captions` per genre policy; closing CTA holds ≥3s.
2. `PHOTO:`/`SOURCE:` credits on every real photo, quote, or dataset.
3. Continuity: chapter breaks use cover/evolution transitions (`inkDrop`,
   `blockReveal`, heading-block expand) instead of plain `fade`; in-scene
   beats evolve (camera push, `compare` wipe `0.15→0.85`, `counter` roll,
   `svg` draw-on) so 2s-apart settled frames differ outside captions.
4. Final gate: `agent/review-and-qa` — 0 errors/0 warnings, distinct
   thumbnails, `@30% < @75%` node growth, no overlap, CTA dwell.
