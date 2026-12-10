# Story, Pacing & Speech-First Timing

Never jump straight to JSON for videos >15s. Propose 3 storylines in words, get a pick, then build.

## 1. Storyline Template (3 Options)

Each storyline: first-2s hook + beat chain (3–5 beats) + visual direction + voice persona, 1 line each.

- **A — Direct & Fast.** Product UI or benchmark proof in context. Opens on the concrete bottleneck. Best for launches & SaaS demos.
- **B — Metaphor / Medium-Driven.** Split-stage dialectic, architectural blueprint, chalkboard lecture, or editorial report. Best for explainers & deep dives.
- **C — Bold / Result-First.** Opens with the monument KPI (`159 FPS`, `2.1× Coverage`), then unpacks how. Best for promos, shorts, and executive briefs.

## 2. Genre Cadence & Narrator Persona Table

Match narration pace (`attrs.pace`) and sentence length to the cognitive load of the video type:

| Extension / Genre | Target WPM | `pace` | Phrase Length | Rhetorical Structure | Captions Policy |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `stem-lecture` | ~120 WPM | `0.90` | 10–16 words | Intuition → Formalism → Worked Example (name symbols on first mention) | **OFF** (formulas & labels carry clarity) |
| `coding-tutorial` | ~125 WPM | `0.95` | 10–15 words | Goal → Command/Code Step → Output Verification | **ON** for command syntax |
| `explainer` | ~130 WPM | `1.00` | 10–18 words | Problem → Mechanism ($A \to B \to C$) → Payoff | **OFF** on 16:9 (diagrams carry clarity) |
| `promo-launch` | ~135 WPM | `1.05` | 8–14 words | Bottleneck Hook → 3 Proof Beats → Monument CTA | **OFF** (UI & hero typography lead) |
| `business-data` | ~135 WPM | `1.00` | 10–15 words | Verdict-First (*"Pipeline covers Q3 2.1×"*) → Metrics → Action | **OFF** (numbers & delta pills lead) |
| `news-brief` | ~135 WPM | `1.00` | 10–15 words | Inverted Pyramid: Dateline Headline → Sourced Facts → Outlook | **ON** for verbatim quotes |
| `recap-digest` | ~140 WPM | `1.10` | 8–14 words | Menu Cold Open (*"4 stories in 60s"*) → Parallel Items → Takeaway | **ON** on 1:1 / 9:16 |
| `vertical-short` | ~150 WPM | `1.20` | 6–12 words | Provocative 1.5s Hook → Beat every 3–4s → Payoff Punchline | **ALWAYS ON** (`wordHighlight: true`) |

## 3. Speech-First Scripting Rules

1. **One Narrator Node Per Idea (Whole Takes)**:
   - Write one `'narrator'` node per scene (1–3 natural sentences). Let commas, periods, and em-dashes create dramatic pauses — **never** chop a sentence into multiple narrator nodes to fake timing (chopping ruins TTS prosody).
2. **Maximum On-Screen Word Budget**:
   - Never display more than **35 written words simultaneously** on a single screen (excluding code/table data). Paraphrase spoken sentences into crisp 3–6 word visual headlines and metric labels.
3. **Verbatim `@word:` Token Verification + Duplicate Pre-Flight Check**:
   - Every `vo@word:<token>` reference **must exist verbatim** in that narrator's `attrs.text`. If you edit narration copy, immediately audit every `@word:` selector in that scene.
   - Before writing triggers, scan `attrs.text` for repeated words: a bare `vo@word:<token>` with 2+ occurrences is a DAG validation error. If `<token>` repeats, use indexed notation immediately — `vo@word:<token>#1`, `vo@word:<token>#2`, `vo@word:<token>#last`, a quoted phrase (`vo@word:"half a millisecond"`), or a 0-based token index (`vo@word:7`). See `agent/sound-and-voice` §2 for the full selector table.

## 4. The Progressive Stage Law (Eliminating Both Empty Holes AND Static Slide Spoilers)

Two opposite mistakes ruin video retention:
1. **The Static Slide Spoiler Trap**: Mounting every card, bullet, and diagram at `t = 0s` (even at `opacity: 0.28`) turns the video into a PowerPoint slide. Viewers read ahead in 2 seconds and lose interest.
2. **The Off-Center Hole Trap**: Mounting a small top-left title in a corner at `t = 0s` while leaving 75% of the screen blank for 6 seconds looks broken.

### How to Solve Both: Center-Stage Anchor → Progressive Spatial Build

1. **Open Big & Centered at `0s` (then Reflow, Never Dump) (`0.0s – 2.5s`)**:
   - At `t = 0s`, display **only** the Hero Title group (or the primary Visual Hook) scaled up and centered in the viewport via `animations[]` pre-trigger seeding (`"from": "translate(420px, 280px) scale(1.38)"`, `transformOrigin: "top left"`). The screen feels 100% intentional, bold, and cinematic with zero spoilers!
   - **Give the Scene-1 hero no `animationIn`**: every entrance preset starts at `opacity: 0`, so animating the Scene-1 hero's entrance at `0s` produces a blank Frame 0. The seeded `"from"` is the entrance. (Scenes 2+ SHOULD use `animationIn` entrances — the incoming transition covers the cut; see `agent/motion-recipes` §1.)
   - Keep the hero inside a `position: "relative"` stage with `position: "absolute"` coordinates for every later node, so mounting Card 1 does not reflow the hero or the visual centerpiece.
2. **Dock Title & Reveal Visual Centerpiece on Beat 1 (`~20%` of voiceover)**:
   - On the first spoken pivot word (`"triggerBy": "vo@word:<pivot1>"`), animate the Hero Title to its top-left dock (`"to": "translate(0px, 0px) scale(1.0)"`) while the right-hand **Visual Centerpiece** (`rich-code`, `svg` schematic, `compare` slider, or `chart`) enters with `slideInRight` or `scaleIn`.
3. **Mount Supporting Cards Incrementally on Beats 2 & 3 (`~50%` and `~75%` of voiceover)**:
   - Mount Card 1 on `"triggerBy": "vo@word:<pivot2>"` (`animationIn: {"preset": "popIn"}`) and Card 2 / Terminal on `"triggerBy": "vo@word:<pivot3>"` (`animationIn: {"preset": "fadeInUp", "distance": 48}`), or swap Card 2 into Card 1's slot using `animationOut: {"preset": "slideOutUp"}`.
4. **Anchor Closing Takeaway Early in the Final Scene**:
   - In the closing scene, trigger the final CTA bar at least `3.0s` before `voice@end` so viewers have time to read and act on it.

## 5. The 5-Slot Micro-Beat Grammar

Before writing JSON for a scene, specify each focal beat with 5 concrete slots:
- **`[element]`**: What is on screen (`"13.2× Faster" KPI card`, `Rust vs Node benchmark table`)
- **`[motion]`**: How it activates (`counter rolls 0 → 13.2`, `fadeInUp 32px over 0.55s`)
- **`[layout]`**: Exact slot in the scene blueprint (`right 60% stage`, `tier-3 bottom dock col 2`)
- **`[style]`**: Concrete tokens (`bg #131c2e`, `accent #38bdf8`, `64px tabular-nums`)
- **`[timing]`**: Speech anchor + hold (`triggerBy: "vo@word:faster"`, `duration: "until:vo@end + 0.5s"`)

## 6. Chapter / Subscene Pacing (Information Density Wins)

One 9s monologue over one layout always loses to three 3s supporting
visuals. Structure every video as 3-7 chapters; each chapter holds 2-3
beats at ~3-4s each:

- Beat chain example: photo (context) -> map/chart/svg step (mechanism) ->
  number/pull-quote (payoff). Or: svg base -> draw-on/highlight -> payoff.
- Encode beats as slot swaps (`animationOut` -> `animationIn` on one focal
  slot), param-driven `svg` steps (`step`/`draw`/`highlightIds` from
  `word.index`), or `compare`/`counter` evolutions — not as 3 tiny cards
  crammed in one frame. See `agent/motion-recipes` Patterns 2-3.
- New visual proof every 2.5–4s of narration. If a beat has no meaningful
  subject motion or state change, split the sentence or animate the diagram/SVG
  directly — never game this check with a per-scene `<progress>` bar or a tiny
  floating header dot over static text cards.
- Narration script first (draft in `agent/storyboard` S1), then triggers.
  Never stretch one sentence across two narrators to fake timing, and never
  hardcode guessed seconds on narrated scenes (`"duration": "until:<vo>@end + 0.6s"`).
