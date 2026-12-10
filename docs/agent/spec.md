# Director SPEC: Genre Defaults, Visual Centerpieces & Quality Guardrails

Turn every aesthetic choice into an explicit palette, typography pairing, and **visual centerpiece** before writing JSON. No SPEC = no JSON.

> **Authority Split:** Palettes, corner radii, and framing recipes below are **Creative Defaults (Soft — remix freely)** to avoid monotonous dark-blue grid clones. Only the items marked **Hard Invariant** (real photos in news/factual videos, no empty voids, no pre-mounted faded spoilers, valid pill sizing) are strict gates.

## SPEC Template (copy, fill per archetype, get approval)

```
ARCHETYPE: news-brief | explainer | stem-lecture | business-data | promo-launch | coding-tutorial | vertical-short | recap-digest | saas-reel
GENRE PALETTE (70-25-5 starting point — remix 1+ token, avoid defaulting to #090d16 blue/purple grid):
  Primary Ground (70%): bg <hex>, surface <hex>, surfaceAlt <hex>, text <hex>, muted <hex>, accent <hex>, border <hex>
  Contrast Chapter Scene: bg <hex>, surface <hex>, text <hex>, accent <hex>
  Corner & Border Language: [0–4px sharp broadcast | 8px crisp editorial | 20px tactile card]
TYPE PAIRING:
  Display: <Fraunces / Playfair Display / Cabinet Grotesk / Satoshi / Inter> 800 at 68–96px (lineHeight 0.96, letterSpacing -2px, ≤2 lines)
  Body & Labels: <Inter / DM Sans> 500/700 at 26–32px; Code/Numbers: JetBrains Mono / tabular-nums at 22–26px
VISUAL CENTERPIECE & ASSET PLAN (see `agent/storyboard` S2-S3 — avoid static presentation slides):
  Image Policy: [REAL verified Wikimedia/Wikipedia photos ONLY (news/real-world) | Generated/searched image (if tools available) | Bespoke multi-layer svg + chart + compare image wipe]
  Asset Abundance: gather 15-20 candidates into `.j2v/assets/`, use strongest 70% (select, don't scrounge)
  Chapter Map: 3-7 chapters x 2-3 beats (3-4s each); name visual proof per beat
  Scene 1: Framing <Split / Broadcast / 3-Tier> · Visual Centerpiece: exact 'img' photo / 12-element 'svg' schematic / 'compare' image wipe · @word: beats: <w1, w2, w3>
  Scene 2: Framing <...> · Visual Centerpiece: exact 'chart' / 'svg' locator map / 'rich-code'+'terminal' · @word: beats: <w1, w2, w3>
  Scene 3: Framing <Color-Chapter Payoff> · Visual Centerpiece: exact '3d' / 'svg' / 'qrcode' / 'chart' · @word: beats: <w1, w2, w3>
MOTION & SOUND:
  Entrances: cubic-bezier(0.16, 1, 0.3, 1) 0.55s; Word-synced animations[] on ≥3 @word: anchors per scene; Hold ≥0.5s after voice@end
GUARDRAIL CHECK:
  0 default blue/purple neon grids without genre reason, 0 static presentation slides (give cards badges/icons/motion), 0 text in <compare> (use 2-up cards), 0 AI-generated images in news/real-world videos (Hard), 0 >28% dead voids, 0 wrapping pills
```

---

## 1. Genre Starting Points (Creative Defaults — Soft)

The #1 AI video failure is rendering news, explainers, STEM lectures, and finance reports with the exact same dark-blue `#090d16` background, cyan/purple glows, `pattern:grid` lines, and rounded SaaS cards. **Start from the visual language of the archetype and remix freely:**

| Archetype | Suggested Palette (`bg` / `surface` / `accent`) | Surface & Corner Geometry | Typical Visual Centerpieces (≥45% of Stage) | Avoid in This Genre |
| :--- | :--- | :--- | :--- | :--- |
| **`news-brief`** | **Broadcast Daylight**: `#F4F5F7` / `#FFFFFF` / `#C8102E` (Crimson) + `#0F141C` ink chyrons | Sharp `0px–4px` corners, solid `8px` crimson bars, bottom 'ticker' crawl | Real verified 'img' photos (Ken Burns 'camera' push-in + `PHOTO:` credit), custom 'svg' locator maps, official document quote cards | **AI-generated images (Hard Invariant)**, dark blue/purple grids, `24px` bubbly cards, playful bounce/confetti |
| **`explainer`** | **Warm Editorial Paper**: `#F5EFE6` / `#FFFDF9` / `#D94E28` (Terracotta) & `#1E56A0` (Cobalt) | Tactile paper (`16px` radius, `2px solid #D8CEBE`), serif + sans (`Fraunces` + `Inter`) | Multi-layered bespoke 'svg' illustrations (cross-sections, mechanisms, node networks), `<diagram>`, 'compare' before/after image wipes, 'callout' pins | Dark `#090d16` cyber void, `pattern:grid`, fake browser chrome, 3 plain text boxes in a row |
| **`stem-lecture`** | **Forest Chalkboard**: `#122620` / `#1B372F` / `#F59E0B` (Amber) & `#FB7185` (Coral) OR **Textbook Ivory** `#FAF7F0` | Clean blackboard or ivory page (no full-screen grid!), color-coded math variables | **Geometry Before Algebra**: plotted 'svg' curves, vectors, unit circles, force diagrams, '3d' primitives + 'math' RaTeX/LaTeX derivations | Full-screen `pattern:grid`, SaaS KPI cards, plain-text fractions instead of 'math' |
| **`business-data`** | **FT Warm Salmon**: `#FFF1E5` / `#FFFFFF` / `#990F3D` (Claret) OR **Economist Light** `#F3F4F6` / `#E3120B` | Crisp `4px` top rules, `6px` corners, horizontal hairlines, `SOURCE:` footers | 'chart' (`area`, `line`, `bar`, `donut`), 'callout' peak/inflection pointers, 'table' with inline 'progress' bars | Neon cyan/purple gradients, dark cyberpunk grids, unattributed numbers |
| **`promo-launch`** | **Daylight Alabaster**: `#F7F7F5` / `#FFFFFF` / `#FF4F00` (Orange) OR **Carbon Matte** `#0A0A0C` / `#10B981` | Apple-style Bento cards (`20px` radius), OS/App window shell (`1px` crisp border) | Interactive UI stage with 'cursor' clicks, 'compare' before/after image slider, product 'img' with 'camera' 3D tilt/zoom | Generic `#090d16` + `pattern:grid` across all scenes, static bullet-point slides |
| **`coding-tutorial`** | **Warm Espresso (Catppuccin)**: `#181825` / `#1E1E2E` / `#FAB387` (Peach) & `#A6E3A1` (Green) | Split IDE workspace (`12px` radius, `#313244` borders), `JetBrains Mono` `22px` | Data-flow 'svg'/'<diagram>' architecture schematic + live 'rich-code' (`typing: true`, `codeSteps` diffs) + 'callout' line pointers + 'terminal' | White un-themed code blocks, un-pinned 'terminal' that vanishes early, `14px` tiny text |
| **`vertical-short`** | **Kinetic Poster**: `#111113` / `#1C1C20` / `#BEF264` (Acid Lime) OR **Warm Coral** `#FAF6F0` / `#FF4D2D` | Bold poster blocks inside 9:16 Safe Cage ($y \in [180..1480\text{px}]$) | Giant Zone-2 visual hook ('img' photo with Ken Burns, bold 'svg' graphic, 'compare' image wipe, or 'chart' + `120px` 'counter') + Zone-3 'captions' | Text below `y = 1500px`, duplicating spoken script as paragraph text, slow horizontal wipes |
| **`recap-digest`** | **Swiss Magazine**: `#F2EFE9` / `#FFFFFF` / `#E11D48` (Crimson) with `2px solid #111111` ink borders | Structured magazine grid, giant `108px` index numerals (`01`, `02`, `03`) | Top 'progress' (`mode: "segmented"`) rail + right-hand 'img' photo, 'svg' diagram, or 'chart' per story item | Random rainbow card colors per item, text-only list slides |
| **`saas-reel`** | **Warm Paper & Dot Grid**: `#FBFBFD` / `#FFFFFF` / `#EA580C` (Orange) & `#25D366` (Green) | `pattern:dots` background, `Caveat` + `Plus Jakarta Sans`, `<mark>` highlights | Tangible skeuomorphic artifacts: `<phone-frame>` mockups, lined paper registers, WhatsApp/notification toasts, analog clocks | Bare solid white backgrounds, dark cyber grids, floating unframed screenshots |

---

## 1b. Creative Examples (Anti-Clone Ideas)

1. **Example — varied silhouettes:** try not to let two scenes share the same framing, card grid, or centerpiece type. Rotate Split / Full-Bleed / 3-Tier / Color-Chapter.
2. **Example — monument moment:** at least one scene opens on a giant numeral, word, or full-bleed image (120px+ or full-stage `img`).
3. **Example — full-bleed moment:** at least one 9:16 scene uses edge-to-edge `img` or bold color field, not inset cards.
4. **Example — remix 1 token:** change at least one palette token or corner language from the extension default so the video does not clone the example.

---

## 2. The Visual Centerpiece & Image Authenticity Contract

1. **Mandatory non-text visual centerpiece (no static presentation slides)**:
   - Dedicate **45%–65% of the stage** of every narrated scene (`>4s`) to an animated visual, graphical, or media proof (`img` with `camera` motion, `video`, `<diagram>`/`<flow>` with `attrs.steps`, multi-element `<svg>` driven by `onFrame`/Rhai, `<chart>`, `<math>`/`<3d>`, `<compare>` image wipe, `<rich-code>`+`<terminal>`, or `<icon>` choreography).
   - **Never ship narrated scenes made only of `div` boxes and text**, and never stamp 10+ scenes from a single `card()` helper loop. Adding a per-scene `<progress>` bar or a bouncing dot over static text cards does **not** satisfy this contract.
2. **Real vs. Generated Images (journalism rule + creative examples)**:
   - **News, Documentary, History, Geography, Real People & Organizations**:
     - **NEVER use AI-generated images.** Fabricated photos in news or factual videos are strictly prohibited.
     - **When web search / fetch / shell tools are available**: Download real, verifiable public-domain or Creative Commons photographs (e.g., via the Wikipedia REST API `https://en.wikipedia.org/api/rest_v1/page/summary/<Topic>` or Wikimedia Commons API) into `.j2v/assets/`. Verify the file decodes cleanly, apply a subtle Ken Burns `camera` push-in (`zoom: 1.0 → 1.08`), and display a visible `PHOTO / SOURCE:` credit.
     - **When offline or no real photo exists for a metric beat**: Use authentic data journalism graphics — custom `svg` locator maps, timelines, `chart` visualizations, and official filing quote cards.
   - **Conceptual Explainers, Product Promos & Creative Shorts**:
     - Use image generation or search tools **only if available in your toolset** (saving to `.j2v/assets/`).
     - Otherwise (or alongside images), use **`<diagram>` / `<flow>`** for node-edge topologies, architectural stacks (`stack`), HTTP/RPC timelines (`sequence`), timing charts (`waterfall`), and `mindmap`/`radial` trees, OR craft **attentive multi-element inline `svg` illustrations** (≥8 vector paths/shapes: cross-sections, isometric diagrams, force vectors, signal flows) paired with `callout` leader lines and `compare` image sliders.

---

## 2b. Generic Quality Principles (Every Genre, Every Video)

These are not style options — they are what separates video from slides:

1. **Every visual earns its sentence.** If the photo/diagram/chart does not
   prove the words spoken over it, swap the asset, split the beat, or cut
   the sentence. Decorative filler is always the first thing cut in the
   self-critique pass (`agent/storyboard` S3, `agent/review-and-qa` S7).
2. **Evolution, not cuts.** Chapter breaks morph one idea into the next
   (cover reveal, camera zoom-through + incoming mount on the same `@word:`,
   `compare` wipe, `svg` draw/highlight). Plain `fade`/`cut` is for
   inside-beat continuity only. See `agent/animation-and-transitions` S8.
3. **Information density.** A new visual proof every 3–4s. One 9s monologue
   over one layout fails even with perfect tokens — split into 2–3 beats
   (photo -> map/chart/svg step -> payoff). See `agent/story-and-pacing` S6.
4. **Select, don't scrounge.** 15–20 asset candidates gathered, strongest
   70% used, spares kept for swaps. Two looping visuals across a whole
   video fail QA check 10/11 even at 0 errors/0 warnings.

## 2c. Genre-Agnostic Visual Choreography Archetypes (Show What the Narration Is Doing)

Instead of falling back to bordered text cards when a concept feels abstract, match the narration's **verb or structure** to one of these 5 universal archetypes (works across explainers, product launches, business briefings, STEM, documentaries, and shorts):

| When Narration Is... | Visual Archetype | J2V Execution Pattern | Examples Across Genres |
| :--- | :--- | :--- | :--- |
| **Contrasting two speeds, paths, or outcomes** | **Split-State Simulation** | Run synchronized dual lanes via `<diagram>` `attrs.steps` or Rhai-animated `<svg>` + live `<counter>` (fast lane resolves immediately while slow lane steps sequentially). | Best vs. worst case; manual vs. automated workflow; uncached vs. cached API; old vs. new checkout. |
| **Using a concrete real-world analogy** | **Physical Metaphor & Kinetic Props** | Draw recognizable vector props (`<svg>` + `onFrame`/Rhai + `<icon>`): sheets lifting/scanning from a shuffled stack beside labeled folders opening to pull one item; packets queuing at a bottleneck. | Shuffled exam pile vs. indexed folders; cluttered inbox; supply-chain hub; budget buckets. |
| **Listing active verbs** (*search, insert, update, filter, route, compress, sync*) | **Action-Verb Choreography** | Never list verbs as bullets. Render the target object (slots, pipeline, table, UI) and **perform each verb live** on `@word:` timestamps (scanner sweeps → slots shift & insert → cell pulses & mutates). | Memory operations; CRM lead routing; CI/CD stages; payment settlement; video encoding. |
| **Emphasizing scale, speed, volume, or concurrency** | **High-Frequency Micro-Motion** | Stylized vector hero (CPU die, network mesh, factory line) with Rhai path-following signal pulses + rapid task indicators + rolling `<counter>` odometer. | Billions of CPU instructions/sec; global edge traffic; transaction throughput; fleet telemetry. |
| **Presenting equations, inequalities, metrics, or entities** | **Semantic Math & Icon Anchors** | Always typeset formulas via `<math>` (`mathStates` morphs when deriving); pair `<icon>` glyphs with 2–4 word anchor labels instead of prose sentences. | Asymptotic inequalities `(log n)^{log n} < n / log n`; financial ratios; feature checklists. |

## 3. Quality Guardrails & Hard Invariants (Anti-AI-Slop)

| Defect | Tier | Why It Fails in Video | Guardrail / Invariant in J2V | Approved Replacement |
| :--- | :--- | :--- | :--- | :--- |
| **Default Blue/Purple Grid Clone (`#090d16` + `pattern:grid`)** | Soft (Creative Default) | Makes news, explainers, and lectures look like identical vibe-coded SaaS dashboards. | Avoid `pattern:grid` / `pattern:blueprint` and unrequested cyan-purple neon glows unless the genre calls for them. | Use a Genre Starting Point palette (Warm Paper `#F5EFE6`, Broadcast `#F4F5F7`, FT Salmon `#FFF1E5`, Forest Chalkboard `#122620`) and remix 1+ token. |
| **Text-Box-Only Slide Deck** | **Quality Gate (Validator Lint)** | Viewers tune out within 2 seconds if a video is just text inside rounded rectangles. | **≥ 1 animated non-text Visual Centerpiece (`≥45%` stage area)** per narrated scene (`>4s`). `j2v validate` warns on text-card-only narrated scenes. | Include real `img` photo + `camera`, `<diagram>`/`<flow>` with `steps`, multi-element `<svg>` + `onFrame`/Rhai, `<chart>`, `<compare>` wipe, `<math>`+`<3d>`, `<icon>` choreography, or `<rich-code>`+`<terminal>`. |
| **Per-Scene Progress Bars / Decorative Motion Filler** | **Quality Gate (Validator Lint)** | Stamping a linear `<progress>` bar into every scene resets on every cut and fakes motion without illustrating the narration. | **0 per-scene linear `<progress>` bars** (flagged when repeated in ≥3 scenes). | Place ONE video-wide `<progress>` bar in root `overlays[]` (if desired) and animate the scene's actual visual centerpiece. |
| **Plain-Text Math Formulas (`h1`/`h2`/`p`)** | **Quality Gate (Validator Lint)** | Expressions like `(log n)^(log n) < n / log n` rendered in headings look amateurish and hard to scan. | Use `<math>` for equations, exponents, fractions, and inequalities. `j2v validate` warns on formulas in plain typography nodes. | Render with `{"tag": "math", "content": "(\\log n)^{\\log n} < \\frac{n}{\\log n}"}` and explicit `width`/`height`. |
| **Hardcoded Duration Cutting Off Narration** | **Quality Gate (Validator + Timeline Lint)** | Guessed scene durations (`"12s"`) or drifted TTS caches clip the final spoken words mid-sentence. | Narrated scenes MUST use `"duration": "until:<vo>@end + 0.6s"` (or omit `duration` to auto-fit). | Anchor scene duration to `<vo>@end + 0.6s` and keep a single `tts.cacheDir` across `inspect`, `strip`, and `render`. |
| **AI-Generated Photos in News / Real-World Videos** | **Hard Invariant** | Fake AI photos in news or factual reports destroy trust and journalistic integrity. | **0 AI-generated images** for news, real people, real places, or historical events. | Fetch real Wikimedia/Wikipedia photos into `.j2v/assets/` with `PHOTO:` attribution, or use `svg` locator maps & `chart` data. |
| **Bottom / Right Dead-Space Deserts** | Soft (Layout Guardrail) | Content pinned to `top: 90..480px` leaves 50% of 1080p blank. | Keep unclosed void **≤ 28%**; root shell uses `height: "100%"` + `boxSizing: "border-box"` + `justifyContent: "spaceBetween"`. | Use full-viewport Genre Blueprints (40/60 Visual Stage, Broadcast Chyron Package, 3-Tier Command Center). |
| **Faded-Node Slide Deck (`opacity: 0.28` at `t = 0s`)** | **Quality Gate (Validator Lint)** | Showing all cards faded at `t = 0s` spoils the entire scene in 1 second and feels like a PowerPoint deck. | **0 pre-mounted faded text cards at `t = 0s`**; `@15%`, `@50%`, and `@85%` frames should differ in node counts/positions. | Open with **Center-Stage Hero Anchor** (`translate(420px, 280px) scale(1.38)`), dock to top-left on Beat 1, and mount cards incrementally (`triggerBy: "vo@word:..."` + `animationIn`) or swap slots. |
| **Wrapping / Clipping Pill Badges** | **Hard Invariant** | Flex stretch wraps badge text onto 2 lines, spilling out of rounded borders. | All pills MUST set `whiteSpace: "nowrap"`, `flexShrink: 0`, `alignSelf: "flex-start"`, and **≤ 3 words**. | Prefer clean unboxed uppercase kickers (`letterSpacing: "2px"`, `color: "${accent}"`) or sharp broadcast tags. |
