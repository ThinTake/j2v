# Story & Pacing: 3-Storyline Rule

Never jump to JSON for videos >15s. Propose 3 storylines in words, get a pick, then build.

## Storyline Template

Each storyline: first-2s hook + beat chain (3–5 beats) + look + voice, 1 line each.

- **A — Direct & Fast.** Product UI in context. Hook opens on pain point. Best for launches.
- **B — Metaphor / Medium-driven.** Kinetic type, editorial grid, terminal, blueprint, physical metaphor. Best for explainers.
- **C — Bold choice.** Result-first, reverse timeline, journey. Best for memorable promos.

Example beats (25s launch): Hook (0–3s) → Pain (3–8s) → Demo proof (8–18s) → Metric payoff (18–23s) → CTA hold (23–27s).

## Speech Hooks

Write narration script first — speech drives the clock. Keep lines 8–14 words. One idea per scene. Front-load the verb.

One narrator node per idea — a full sentence or two with natural punctuation doing the dramatic work. Small breaks and suspense pauses come from commas, ellipses, and pacing — never from splitting a sentence across narrator nodes to fake timing. If a scene needs two beats, write two sentences in ONE narrator and anchor each visual to its words.

Good: "ApexKV serves ninety percent of reads in half a millisecond."
Bad: "In today's fast-paced world of modern distributed systems..."

## Reading Holds & Pacing Math

- Hold text `0.5s + 0.3s × word_count`. 10-word line = 3.5s minimum on screen.
- Final title holds ≥2.0s. CTA QR holds ≥3.0s.
- Narration pace: ~150 words/min (2.5 words/s). `duration ≈ words / 2.5 / pace`, min 0.6s.
- Anchor visuals to voice, never absolute seconds:
  `start: "voice@start + 0.2s"`, `duration: "until:voice@end"`, stagger via `voice@35%`, `voice@70%`.
- Long animation outliving its narration? Anchor the next beat to the animation (`triggerBy: "animNode@end + 0.3s"`), not to the voice end.
- Overlap entrances 30–50% (next starts while prev is half done). Never fully sequential (robotic) or all-at-once (chaos).
- Scene budget: 3–6s per idea. If a scene exceeds 8s, split it.
