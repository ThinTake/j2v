# Motion Recipes, Progressive Spatial Choreography & The 7 Motion Laws

Every animation must communicate information — not decorate. A J2V video is **NOT a static PowerPoint slide deck** where all boxes sit on screen at `t = 0s` waiting to be brightened. Every scene must evolve through **3 to 4 distinct spatial compositions** driven by spoken `@word:` anchors, combining **Center-to-Corner Hero Docking**, **Incremental Node Mounting (`animationIn`)**, **Stage-Slot Replacement (`animationOut` → `animationIn`)**, and **Continuous Camera / Rhai Micro-Motion**.

---

## 1. BANNED: The "Faded PowerPoint Slide" Anti-Pattern

- **NEVER mount upcoming cards, steps, or takeaways at `t = 0s` in a faded state (`opacity: 0.28`)!**
  If a viewer can read all 4 cards at `t = 0s`, their brain processes the entire scene in 1.5 seconds and tunes out for the remaining 12 seconds of voiceover.
- **When `opacity` dimming IS allowed**: You may only dim a card **after** it has already entered and been spoken about (`opacity: 1.0 → 0.42`, `scale(1.0) → scale(0.96)`) to push it into the background while a newly mounted card takes the spotlight.
- **Mechanically enforced**: `j2v validate` emits a warning on any node that is on screen at the scene start with a later-triggered opacity keyframe `from < 0.6` (`/scenes/<n>/nodes/<i>/animations/<j>/properties/opacity/from`). Treat it as a hard failure — clear every warning before rendering.
- **Scope of the Frame-0 rule**: the blank-Frame-0 invariant applies to **Scene 1 at `t = 0.0s`** (the video thumbnail and player start must never be blank). Scene transitions (`wipeLeft`, `fade`, `slideLeft`, …) already carry visual continuity across cuts, so **Scenes 2+ SHOULD open with energetic `animationIn` entrances** (`slideInUp`, `fadeInUp`, `popIn` from `start: "0.1s"`) — static cold opens in later scenes read as low-energy, not safe.

---

### Pattern 1b: Bold Alternative Openers (Monument / Full-Bleed)

When the hook is a number or image, cold-open on it: monument `counter` at `120px+` centered at `0s` (no `animationIn`), or full-bleed `img` with chyron overlay. Dock/shrink on Beat 1 the same way as Pattern 1. Use for promos, shorts, and data reveals — any opener is valid if Frame 0 is full-contrast and singular.

### Pattern 1c: Incremental Build with Reflow (No Empty Screen, No Single-Shot Dump)

Example approach for diagrams/DAGs/timelines/tables:

1. Hero starts big centered at 0s (no animationIn), docks to top on first pivot word with translate+scale.
2. First element mounts oversized to fill the void (flex:1 takes full row, or height 500px+). It is intentionally larger than final size.
3. Second element mounts on next @word: in shared flex row/container — existing element reflows/shrinks automatically (flex share, no per-frame width tween). Use popIn/slideInRight.
4. Third element mounts on third @word:, old ones recede (opacity 1.0->0.45, scale 0.96) or share space. Never show all 3 at 0s.
5. For node-edge architectures, OSI stacks, sequence timelines, waterfalls, or mindmaps, **use `<diagram>`/`<flow>` with `attrs.steps`** (`triggerBy: "vo@word:..."` / `highlight` / `#id:node` callout targets — see `get_node diagram`). For custom schematic `<svg>` illustrations, use **native declarative SVG SMIL** (`<animate>`, `<animateMotion>`, `<animateTransform>`, `<animateColor>`, `<set>`) for continuous intra-SVG motion/curves (`examples/svg-smil-showcase.json`), keep ONE `svg` with `<g id="step-N">` groups and drive paint-only attrs from `onFrame` (`step`, `progress`+`reveal: fade`, `draw`+`drawIds`, `visibleIds`, `highlightIds`) for speech-synced (`word.index`) or audio-reactive reveals (`examples/svg-animations-demo.json` scenes 01–09, 11), or split into triggered layers when beats need distinct `animationIn` entrances per layer.

Example pitfall: a single SVG with the whole diagram fading in at once often reads static even with camera/float — try splitting into base + per-beat layers if it fits the story, or `step`/`draw` params when the geometry must stay one document.

Example pitfall: a single SVG with the whole diagram fading in at once often reads static even with camera/float — try splitting into base + per-beat layers if it fits the story.

## 2. The 5 Progressive Spatial Choreography Patterns (Use in Every Scene!)

### Pattern 1: Center-Stage Hero Anchor → Dock & Expand (Eliminates Empty Screens at `t = 0s`!)

Instead of showing an empty half-screen at `t = 0s` OR cluttering Frame 0 with every card, open the scene with **only the Kicker + Hero Title + Lead** positioned in its final top-left coordinates (`left: "104px", top: "64px"`), but seeded at the **center of the 1920×1080 stage at `1.38×` scale** using `animations[]` `"from"`. When the narrator speaks the first pivot word, smoothly glide the title into its top-left corner while the Visual Centerpiece slides in!

> **Do NOT put `animationIn` on the Scene-1 hero anchor.** Every `animationIn` preset starts at `opacity: 0` (and most start at `scale: 0`), so an `animationIn` on a node mounted at `0s` in Scene 1 renders an **empty Frame 0** — the exact defect this pattern exists to prevent. The hero is fully composed at `t = 0s` because of the pre-trigger `"from"` seeding; it needs no entrance animation. Use `animationIn` only on nodes that mount later. (In Scenes 2+, the incoming-scene transition covers the cut, so hero/title nodes there SHOULD use `animationIn` entrances from `start: "0.1s"`.)
>
> **Staggered child reveal (Scene 1 without blanking Frame 0)**: when the hero container mounts at `0s`, keep **at least one anchor child free of `animationIn`** (kicker badge or headline at full opacity) so Frame 0 stays composed, and stagger only the *remaining* children with short `delay`s:
> ```json
> {
>   "id": "hero-container",
>   "tag": "div",
>   "start": "0s",
>   "children": [
>     { "tag": "div", "content": "KICKER BADGE" },
>     { "tag": "h1", "animationIn": { "preset": "fadeInUp", "duration": "0.5s", "delay": "0.1s", "distance": 35 }, "content": "Hero Headline" },
>     { "tag": "p", "animationIn": { "preset": "fadeInUp", "duration": "0.5s", "delay": "0.25s", "distance": 25 }, "content": "Supporting lead description." }
>   ]
> }
> ```
> Every child carrying `animationIn` is transparent at `enter_progress: 0` — if *all* children animate, Frame 0 is blank despite the mounted container. One static anchor child guarantees a composed first frame while the siblings gain kinetic energy.

```json
{
  "tag": "div",
  "id": "hero-title-anchor",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "style": {
    "position": "absolute",
    "left": "104px",
    "top": "64px",
    "width": "600px",
    "display": "flex",
    "flexDirection": "column",
    "gap": "14px",
    "transformOrigin": "top left"
  },
  "animations": [
    {
      "triggerBy": "voice1@word:partial",
      "duration": "0.75s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "transform": {
          "from": "translate(420px, 280px) scale(1.38)",
          "to": "translate(0px, 0px) scale(1.0)"
        }
      }
    }
  ],
  "children": [
    {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 800, "letterSpacing": "2px", "color": "#FAB387"}, "content": "SHIPS NOVEMBER 19 · FEATURE #01"},
    {"tag": "h1", "style": {"fontSize": "68px", "fontWeight": 800, "lineHeight": 1.0, "letterSpacing": "-2px", "color": "#CDD6F4"}, "content": "Partial Function Application"},
    {"tag": "p", "style": {"fontSize": "26px", "lineHeight": 1.4, "color": "#A6ADC8"}, "content": "Prefill arguments with ? or ... and get back a typed Closure."}
  ]
}
```

> **Tuning the seeding translate**: the `"from"` offset is what carries the group from its docked position to the visual centre, so it depends on the group's width/height. For a `600px`-wide group docked at `left: 104px` on a `1920×1080` stage, `translate(420px, 280px)` lands it roughly mid-stage; shrink the X offset for wider groups and grow it for narrower ones. Always keep `transformOrigin: "top left"` so the dock transform resolves into the corner instead of drifting.


### Pattern 2: Incremental Word-Synced Node Mounting (`triggerBy: "vo@word:..."` + `animationIn`)

Supporting cards, diagram layers, and terminal windows must **not** exist on screen before the narrator introduces them. Mount each node at its spoken keyword with an energetic `animationIn` preset (`popIn`, `slideInRight`, `fadeInUp` with `distance: 48`).

For **inside-one-diagram builds**, use `<diagram>`/`<flow>` `attrs.steps` for node-edge/stack/sequence/waterfall/mindmap diagrams, or param-driven `svg` attrs (`#{ attrs: #{ step: word.index + 1 } }` with `attrs.audioId` on the narrator) for custom vector `<g id>` reveals — no mount/unmount churn, layout cache stays hot. Reserve `triggerBy` mounts for elements needing distinct `animationIn` entrances.

> **Trigger placement rules**:
> - Content reveals must use `@word:` anchors (`"triggerBy": "vo@word:<token>"`), never time offsets (`vo@start + 4.5s`). Time offsets drift away from the spoken idea whenever TTS pacing differs from your estimate; only the hero dock move (Pattern 1) may use a `vo@start + Ns` offset since it is relative to scene start by design.
> - Pick a keyword early enough to leave **dwell time**: the mounted card should hold for **≥ 3.0s** before the scene ends. Never anchor a mount on one of the narrator's last 2–3 words (the card flashes with no time to read it) — if the idea is introduced late, anchor on the sentence that *leads into* it instead.
> - Keep one base child mounted with the parent container (schedule card, code pane, first topic card) so the stage frame never slides in visibly empty while all its children wait on later beats.

```json
{
  "tag": "div",
  "id": "step-card-1",
  "triggerBy": "voice1@word:question",
  "duration": "until:voice1@end + 0.5s",
  "animationIn": {
    "preset": "popIn",
    "duration": "0.5s"
  },
  "animations": [
    {
      "triggerBy": "voice1@word:pipe",
      "duration": "0.45s",
      "easing": "easeOutCubic",
      "properties": {
        "opacity": {"from": 1.0, "to": 0.48},
        "transform": {"from": "scale(1.0)", "to": "scale(0.96)"}
      }
    }
  ],
  "style": {
    "position": "absolute", "left": "104px", "top": "420px", "width": "600px",
    "boxSizing": "border-box", "backgroundColor": "#1E1E2E", "borderRadius": "14px",
    "padding": "22px 26px", "borderLeft": "6px solid #FAB387"
  }
}
```

> **Syntax Guardrail (`triggerBy` vs `start` / `trigger`)**:
> - On a **Node**: Use `"triggerBy": "vo1@word:question"` or `"duration": "until:vo1@end + 0.5s"` **only** when referencing a node ID. For raw numeric timestamps on a node, use `"start": "2.0s"` and `"end": "8.0s"` (never `"triggerBy": "2.0s"` or `"duration": "until:8s"`).
> - Inside **`animations[]`**: Use `"triggerBy": "vo1@word:question"` for node/word anchors, or `"trigger": "2.0s"` for numeric time offsets.

### Pattern 2b: Declarative SVG SMIL & Param-Driven `SvgAnim` Cookbook

- **Declarative SVG SMIL (self-contained vector curves, orbits, colors, dashes):** embed `<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, or `<animateMotion>`/`<mpath>` directly in the SVG (`smil`, `speed`, `timeOffset`, `time`/`seek` control playback). Zero Rhai scripts needed; paint/transform SMIL runs on the single-parse Tier-1 fast path (`examples/svg-smil-showcase.json`).
- **Param-Driven `SvgAnim` (speech-synced / audio-reactive `onFrame`):** keep ONE `svg` with each step wrapped in `<g id="step-N">` and drive paint-only attrs from `onFrame` + `word.index`: `step` (visible-group count), `progress` 0..1 (+ `reveal: "fade"`), `draw`/`drawIds` (stroke trace), `visibleIds` allowlist, `highlightIds` + `dimOpacity` (focus tours). Rhai emits numbers only, e.g. `#{ attrs: #{ step: 1 + floor(progress * 2.99), draw: progress } }` — and composes directly with SMIL inside the same SVG. Use layered DAG mounts (Pattern 2) only when beats need distinct `animationIn` entrances per layer (`examples/svg-animations-demo.json` scenes 01–08, 11–12).

**4 Genre-Agnostic Motion Recipes (instead of static cards):**
1. **Split-State Simulation (best vs. worst / old vs. new)**: put two synchronized `<diagram>` or param-driven `<svg>` lanes side-by-side; bind fast lane to resolve in 1 step (`step: 1`) while slow lane increments (`step: 1 + floor(progress * 5.99)`) alongside rolling `<counter>` readouts.
2. **Physical Metaphor & Kinetic Props (stack / folders / inbox / packets)**: wrap each prop frame (`sheet-1`..`sheet-N`, `folder-open`, `picked-item`) in `<g id="...">` inside `<svg>`, and cycle `highlightIds` / `visibleIds` via `onFrame` synced to `word.index` (or animate individual `<svg>` layers with `translateY` + `rotate` via `animations[]`) so objects visibly lift, sort, or extract.
3. **Action-Verb Choreography (search / insert / update / route / sync)**: draw the target container (slots, array, pipeline, ledger) and trigger distinct visual states per spoken verb (`vo@word:searching` → scanner sweeps via `highlightIds`; `vo@word:inserting` → slot opens & new item drops in; `vo@word:updating` → target cell pulses & mutates).
4. **High-Frequency Micro-Motion (CPU / network / throughput scale)**: animate a stylized vector hero (`<svg>` traces/cores/nodes) with continuous `onFrame` phase pulses (`draw: (t * 1.4) % 1.0`, cycling `highlightIds` across cores/lanes) paired with a fast rolling `<counter>`. See `get_node graphics-and-fx` §2b for copy-pasteable JSON/Rhai templates.

### Pattern 3: Stage-Slot Replacement (`animationOut` → Next Node `animationIn`)

When a scene covers 2–3 sequential examples or steps, do **not** cram 3 tiny cards into a column. Dedicate one generous focal slot (`left: "104px", top: "440px", width: "600px", height: "320px"`) and cycle cards through it:
- **Card A**: `"triggerBy": "vo1@word:first"`, `"duration": "until:card-b@start"`, `"animationIn": {"preset": "popIn", "duration": "0.5s"}`, `"animationOut": {"preset": "slideOutUp", "duration": "0.35s", "distance": 40}`
- **Card B**: `"id": "card-b"`, `"triggerBy": "vo1@word:second"`, `"duration": "until:vo1@end + 0.5s"`, `"animationIn": {"preset": "popIn", "duration": "0.5s"}`

Both cards must share the **identical** `position: "absolute"`, `left`, `top`, `width`, `height` so the swap reads as one slot changing content. Because the outgoing card ends exactly at `card-b@start`, its `animationOut` and the next card's `animationIn` overlap into a single crossfade instead of a black gap. If a scene needs three items, add `Card C` with `"triggerBy": "vo1@word:third"` and give Card B `"duration": "until:card-c@start"`.

### Pattern 4: Camera Macro-to-Wide Pull-Back & Focus Travel (`<camera>`)

Wrap your scene stage in `<camera>` to create cinematic lens movement across beats:
- **Macro Opening → Wide Reveal**: Seed `<camera>` zoomed in on the opening hero element (`"attrs.zoom": {"from": 1.35, "to": 1.0}`, `"attrs.panX": {"from": "240px", "to": "0px"}` on `triggerBy: "vo@word:..."`).
- **Focal Push-In**: When a `<terminal>` or `<chart>` outlier activates late in the scene, pan and zoom `<camera>` (`1.0 → 1.12`) toward that quadrant.

### Pattern 5: Continuous Frame Alive-ness (Real Subject Motion — Never Fake Chrome!)

Never let a landed visual centerpiece sit 100% frozen like a static screenshot — this is the #1 shorts killer. Keep motion on the **actual subject** (`<diagram>` `steps`, `<svg>` `onFrame` pulses/highlights, `<presenter>` ink, `<camera>` drift, `<compare>` wipe, `<counter>` roll, `codeSteps`).

> **BANNED — Decorative Motion Gaming:** Do **NOT** stamp a per-scene linear `<progress>` bar across the top of every scene or attach `={{ sin(t) }}` to a tiny 10px header dot just to make 2s-apart frames differ while the rest of the stage sits as static text cards. `j2v validate` warns on per-scene progress bars (≥3 scenes) and text-card-only scenes. Video-wide progress chrome belongs ONCE in root `overlays[]`.

**Option A (Recommended — Zero Scripting Overhead)**: Apply built-in CSS animation utility classes or custom `@keyframes` to the visual centerpiece:
```json
"attrs": { "class": "animate-float" }
```
Built-in options: `.animate-float` (gentle levitation), `.animate-pulse` (breathing opacity), `.animate-glow` (pulsing shadow), `.animate-bounce` (bouncing card), `.animate-wiggle` (subtle rotation), `.animate-spin` (rotating gear/dial).

**Option B (Custom Dynamic Expressions)**: Add a paint-only Rhai expression on the centerpiece container or floating badge:
```json
"style": {
  "transform": "={{ `translateY(${round(sin(t * 2.4) * 5.0, 2)}px)` }}"
}
```

> Paint-only micro-motion (`transform`, `opacity`) never invalidates the Taffy layout cache. Never animate `width`, `height`, `top`, `left`, or `fontSize` per-frame.

### Pattern 6: Persistent Karaoke Captions Layer (`<captions>` + `audioId`)

Word-by-word highlighted captions are a retention multiplier on web, social, and broadcast. Bind a native zero-overhead `<captions>` node directly to the narrator's word table (`audioId: "vo"`, no `cues` needed — cues auto-generate from the narrator in ≤8-word groups):

```json
{
  "id": "live-captions",
  "tag": "captions",
  "triggerBy": "voice1@start",
  "duration": "until:voice1@end",
  "attrs": {
    "audioId": "voice1",
    "wordHighlight": true,
    "highlightColor": "#F97316",
    "maxLines": 2
  },
  "style": {
    "position": "absolute",
    "left": "360px",
    "top": "900px",
    "width": "1200px",
    "height": "75px",
    "fontSize": "26px",
    "fontWeight": 800,
    "color": "#F8FAFC"
  }
}
```

> **Layout clearance**: keep the captions band at least `16px–24px` above lower-third chyrons or bottom tickers so bounding boxes never overlap. Captions are paint-level pills — they never trigger layout reflow. See `agent/sound-and-voice` §4 for the full recipe and per-genre policy (`agent/story-and-pacing` §2: ALWAYS ON for `vertical-short`, ON for quotes in `news-brief`, OFF on 16:9 `explainer` diagrams).

---

## 3. The 7 Invariant Motion Laws

1. **Progressive Spatial Evolution**: Every scene must pass through at least **3 visibly distinct spatial layouts** (`@15%` Hero Focus → `@50%` Split Stage + First Reveal → `@85%` Full Stage / Slot Swap).
2. **Zero `t = 0s` Faded Spoilers**: Never pre-mount unread text cards at low opacity at `t = 0s`. Mount nodes when spoken!
3. **Frame 0 Must Be Composed & Singular**: Scene-1 Frame 0 must feature one bold, high-contrast focal point (the centered Hero Title or full-bleed Visual Hook) — never a blank black frame, and never a cluttered 6-card grid.
4. **Spatial Absolute Anchoring for Multi-Beat Scenes**: Use `position: "absolute"` coordinates inside a `position: "relative"` stage when mounting nodes incrementally so existing elements never jump due to Flexbox reflow.
5. **Pair Entrance + Post-Landing Life**: Combine `animationIn` (`popIn`, `slideInRight`, `fadeInUp`) with continuous CSS animations (`.animate-float`, `.animate-pulse`, `.animate-glow`), `codeSteps` morphing, `compare` wipes, `counter` rolls, or `={{ sin(t) }}` micro-float. For kinetic card entrances use a parameterized spring: `{"preset": "popIn", "duration": "0.9s", "easing": "spring(220, 14)"}` (snappy), `"spring(220, 10)"` (bouncy), `"springSoft"` (gentle). Springs fill the `duration` and land exactly — see `examples/spring-demo.json`.
6. **Recede Only What Was Already Read**: Dimming (`opacity: 1.0 → 0.45`) is strictly for pushing *completed* steps into the background when a new step mounts.
7. **0.5s Transition Handles**: Hold scenes `until:voice@end + 0.5s` so transitions never clip the final spoken word.

---

## 4. Scene Choreography Checklist (run before writing JSON, and again at QA)

For every scene, write this 4-line beat plan in words first, then encode it:

```
FRAME 0        : <the one centred Hero Title / Visual Hook that owns the frame>   (Scene 1: no animationIn!)
@~20% voice    : <hero docks to table-left | right stage doors open>              trigger: vo@word:<w1>
@~50% voice    : <first card / chart / code window mounts>                        trigger: vo@word:<w2>
@~85% voice    : <second card mounts, or slot swaps card A -> card B>             trigger: vo@word:<w3>
POST-LANDING   : <slow camera drift / CSS .animate-float / ={{ sin(t) }} float on the centrepiece>
```

Self-checks:

- [ ] Strip frames at `@15%`, `@50%`, `@85%` show **three different node counts/positions** — not the same layout at three brightnesses.
- [ ] Scene-1 Frame 0 shows text at **full contrast** (never `opacity < 0.6`, never an `animationIn` on the Scene-1 hero at `0s`); Scenes 2+ open with `animationIn` entrances from `0.1s`.
- [ ] No node that the narrator has not reached yet is legible on screen.
- [ ] Every mount trigger leaves **≥ 3.0s of dwell**: no card mounts on the narrator's final words, and every `@word:` anchor sits well before `voice@end` (check settled frames, not trigger instants).
- [ ] Every incremental mount is `position: "absolute"` inside a `position: "relative"` stage (no Flexbox reflow jumps).
- [ ] At least one visual keeps moving after it lands (camera drift, CSS `.animate-float` / `.animate-pulse`, `={{ }}` float, `codeSteps`, `counter`, `compare`).
- [ ] `j2v validate` reports **0 errors, 0 warnings** (faded-spoiler lint included).
- [ ] For chapter breaks, prefer an evolution over a plain cut: cover reveal (`inkDrop` / `blockReveal`, or in-scene recipes in `examples/animations/`) or a shared-element push (camera zoom-through + incoming visual mounting on the same `@word:`). Reserve plain `fade`/`cut` for inside-beat continuity — see `agent/animation-and-transitions` §8.

> **Reference implementation**: [`examples/progressive-choreography-demo.json`](../../examples/progressive-choreography-demo.json) applies every rule above in one scene (hero dock → chart entrance → two word-synced cards → camera pull → `={{ }}` float). Run `j2v strip examples/progressive-choreography-demo.json -n 6 -c 3 -o .j2v/strip.png` and compare the frames before writing your own scene.
