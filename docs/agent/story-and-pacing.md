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
3. **Verbatim `@word:` Token Verification**:
   - Every `vo@word:<token>` reference **must exist verbatim** in that narrator's `attrs.text`. If you edit narration copy, immediately audit every `@word:` selector in that scene.

## 4. The Skeleton-First vs. Word-Reveal Law (Eliminating Half-Empty Screens)

The #1 cause of broken, empty video frames is attaching the `triggerBy` of an **entire structural card or layout column** to a word spoken 5–8 seconds into a scene.

1. **Mount Structural Containers at Scene Start (`0s` or `voice@start + 0.15s`)**:
   - The scene shell, header, split-screen panes, comparison columns, and bottom telemetry dock must be present from the opening beat so the 1920×1080 canvas is visually balanced immediately.
2. **Use `@word:` Anchors for Focal Activations**:
   - Bind `vo@word:<keyword>` to:
     - Rolling a `'counter'` or `'kpi'` value,
     - Highlighting or popping a badge, callout, or table row,
     - Advancing `codeSteps` or starting terminal command output,
     - Revealing tightly grouped `[Connector Arrow + Step Card]` pairs in a flow diagram.
3. **Never Leave Orphaned Flex Dividers**:
   - In a step flow (`[Step 1] → [Step 2] → [Step 3]`), **never** leave the `→` arrow untimed while delaying `[Step 2]`. Either mount all 3 step boxes at `voice@start + 0.2s` and highlight each step on its spoken word, OR wrap `[→ + Step 2]` inside one flex wrapper that triggers together on `vo@word:second`.
4. **Closing CTA & Takeaway Dwell Rule**:
   - Never anchor a closing CTA banner or summary dock to the final word of the voiceover (which leaves it visible for <0.5s). Anchor closing CTAs no later than `voice@start + 0.4s` or the first sentence (`vo@word:<early_word>`) so the viewer has **≥ 3.0s** to read the CTA.

## 5. The 5-Slot Micro-Beat Grammar

Before writing JSON for a scene, specify each focal beat with 5 concrete slots:
- **`[element]`**: What is on screen (`"13.2× Faster" KPI card`, `Rust vs Node benchmark table`)
- **`[motion]`**: How it activates (`counter rolls 0 → 13.2`, `fadeInUp 32px over 0.55s`)
- **`[layout]`**: Exact slot in the scene blueprint (`right 60% stage`, `tier-3 bottom dock col 2`)
- **`[style]`**: Concrete tokens (`bg #131c2e`, `accent #38bdf8`, `64px tabular-nums`)
- **`[timing]`**: Speech anchor + hold (`triggerBy: "vo@word:faster"`, `duration: "until:vo@end + 0.5s"`)
