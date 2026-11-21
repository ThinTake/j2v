# Step 2: Plan and Storyboard

Write `brag-plan.md` as a single focused page. This document is the creative north star for the J2V composition in Step 3.

## Structure of `brag-plan.md`

```markdown
# Brag Plan: [App Name]

## What is this app?
[One sentence. What it does, what makes it funny or impressive.]

## The angle
[The creative premise, hook, or claim that makes this video specific to this project.]

## Hook (first 2-3 seconds)
[Opening moment. What line, visual, or motion earns the next 20 seconds?]

## Key moments (the middle)
- [Specific product beat 1]
- [Specific product beat 2]
- [Specific product beat 3]

## Outro / punchline
[Final line, product name, and URL/command landing.]

## User flow worth showing
[2-3 beats of using the product: entry -> key action -> result, from Step 1 Question 9. If landing-page-only, write "none - landing-page only".]

## Tone
- Preset: [default / polished / yc-parody / chaotic / deadpan / cinematic / app-store]
- Creative direction: [freeform phrase, inferred or user-provided]
- Interpretation: [one sentence on pacing, writing, visual energy, and restraint]

## Format & Duration
- Format: [landscape / vertical / square] - [width]x[height] at 30fps
- J2V preset: [standard-1080p / vertical-9-16 / square]
- Duration: [15-25s target, or explicit --duration]

## Visual identity (from the project)
- Background: [exact hex]
- Surface: [exact hex]
- Accent: [exact hex]
- Text: [exact hex]
- Display font: [font name]
- Body font: [font name]
- Strongest visual element: [app window / CLI output / card UI / SVG diagram / logo]

## Share copy (draft)
[One to three sentences for X, LinkedIn, or Discord. Punchy, tone-matched, not corporate.]

## Audio direction
- Voiceover: [on by default: lang, provider/voice persona, pace; or off only with --no-voice]
- Music mood: [upbeat / clean / minimal / cinematic / chaotic / intentional silence]
- Music treatment: [volume posture, fade-in/out, ducking under narration]
- Audio-reactive treatment: [none / subtle / expressive; which glow or card property breathes]
- SFX posture: [sparse / moderate / dense; Brag CC0 SFX family picks, or J2V procedural fallback]
- Restraint rule: [what audio must not do]

## Voiceover script (include unless --no-voice)
- Total target: [40-60 spoken words for 15-25s; cut, don't rush]
- Scene 1: [Concise narration complementing visuals, not reading headlines verbatim]
- Scene 2: [...]
- Anchor words: [the 1-3 words per scene that visual reveals should lock to]

## Storyboard

### Scene 1 - [name] - [duration]s
- On screen: [Exact text, UI element, or flow beat]
- J2V centerpiece: [e.g. App window + cursor click, rich-code typing, compare slider, counter roll, bespoke SVG]
- Sequential/interaction: [yes - describe order and gesture; or none]
- Narration / anchor: [exact spoken line for this scene, plus the key word a reveal locks to, e.g. `vo@word:one`]
- Audio / SFX intent: [e.g. casino/card-slide on cards, impact/impactSoft_medium on reveal, keyboard/keypress or procedural typing syncTo]
- Transition mood: [clean / hard / dramatic / soft / chaotic] -> Scene 2
```

## Scene Count and Pacing by Tone

| Tone | Scenes | Pacing |
| :--- | :--- | :--- |
| `default` | 4-5 | Comfortable. Room for each moment to breathe. |
| `polished` | 3-4 | Fewer scenes, longer holds. Confidence through restraint. |
| `yc-parody` | 4-5 | Structured. The joke is how seriously it is delivered. |
| `chaotic` | 6-8 | Rapid. Some scenes under 2 seconds. |
| `deadpan` | 3-4 | Long holds. Big empty space. One thought at a time. |
| `cinematic` | 4-5 | Wide shots. Big type. Dramatic reveals. |
| `app-store` | 4-6 | Feature cards. Clean reveals. No mess. |

## Duration and Reading-Time Floor

Scene durations must sum to **15-25 seconds** (18-22s is the sweet spot), unless the user set an explicit `--duration`.

Keep pace high through snappy entrances (0.25-0.5s) and tight cuts, never by pulling readable text off screen early:

- **Short label (1-3 words)**: hold at least ~0.8s fully settled.
- **Headline or sentence**: hold ~0.3s per word, minimum ~1.2s settled. Give the hook line the most breathing room.
- **Too much text for the scene?** Cut copy or split the scene. Never rush readable text.
- **Sequential text reveals**: Do not pop readable sentences faster than 0.6s apart unless the full set stays held on screen afterward.
- **Narration**: budget **40-60 spoken words** for 15-25s (about 2.4-2.8 words/s including pauses). Let the narrator define scene length (`until:vo@end + 0.4s`); if the script overruns, cut words, never stretch the video. Details: `references/narration.md`.

## Choosing What to Show (Preferred Order)

Every brag video must show something real from the product:

1. **Recreate a working-app moment (best)**: An interactive app window (`div` chrome + real layout + `cursor` + `camera` zoom), terminal/CLI run (`rich-code` with `typing: true`, or `terminal` with a `commands` script), or upload -> result flow. The product doing its thing beats the product describing its thing.
2. **Recreate a signature UI element**: A swipe card, dashboard metric panel (`counter` / `chart` / `progress`), or `compare` before/after slider.
3. **Animate the core concept**: A bespoke `svg` illustration grounded in the product's literal premise.
4. **Text-forward sequence**: For copy-driven projects, let giant display typography carry the scene with minimal chrome.

Avoid marketing-only stat rows or abstract diagrams when a working user flow exists. Limit landing-page stat blocks to at most one framing scene.

## Sequential Reveals and Simulated Interactions

Commit explicitly in the storyboard when a scene uses:

- **Sequential reveals**: Cards, metrics, list rows, or badges arriving one by one so motion and SFX reinforce each beat.
- **Simulated interactions**: A `cursor` clicking a button, a `compare` slider wiping across, a `progress` bar filling 0-100%, or `rich-code` / `terminal` typing out a real command.

## Transition Vocabulary

| Tone | Preferred J2V Transitions |
| :--- | :--- |
| `default` | `fade`, clean `slideLeft` / `slideUp` |
| `polished` | Slow `fade` (0.6-0.8s), subtle `slideUp` |
| `yc-parody` | Hard `cut` (or omit the transition) or crisp `fade` (0.2s) |
| `chaotic` | Hard `cut`, `zoomIn`, or a fast `slideLeft` |
| `deadpan` | Slow `fade` (0.8-1.0s) or deliberate static hold |
| `cinematic` | Dramatic `wipeLeft` / `diagonalWipe` or slow `fade` with `camera` scale |
| `app-store` | Clean `slideLeft` / `slideUp` or smooth `wipeLeft` (0.35-0.45s) |

> **Valid transition presets only.** J2V rejects bare `slide` and `wipe`. Use a direction: `slideLeft`, `slideRight`, `slideUp`, `slideDown`, `wipeLeft`, `wipeRight`, `wipeUp`, `wipeDown`, `diagonalWipe`. Other valid presets include `cut`, `fade`, `crossfade`, `dissolve`, `fadeToBlack`, `zoomIn`, `zoomOut`, `blinds`, `pixelate`, `paintBrush`, `liquidStreaks`, `liquidDrops`, `inkDrop`, `blockReveal`, `glitch`, `pageTurn`.
