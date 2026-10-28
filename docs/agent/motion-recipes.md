# Motion Recipes, Word-Synced Choreography & The 7 Motion Laws

A J2V video is **NOT a static PowerPoint slide deck** with a voiceover track. If all boxes appear at `0s` and sit frozen for 10 seconds while the narrator talks, the viewer disengages immediately. Conversely, if half the screen is left blank for 7 seconds waiting for a late word trigger, the composition looks broken.

Solve both with **Word-Synced Keyframe Choreography (`animations: [...]`)** and **Active Kinetic Nodes**.

---

## 1. The Dormant-to-Spotlight Pattern (Zero Empty Holes + High-Impact Word Sync)

Instead of leaving half the canvas empty OR showing everything static at `t=0`, mount secondary/upcoming cards at scene start in a **dormant, receded state** (`opacity: 0.28`, `transform: "scale(0.95)"`) and **ignite** them on the exact spoken word using `animations: [...]` while dimming the previous card:

```json
{
  "tag": "div",
  "id": "card-traditional",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "style": {
    "backgroundColor": "#131c2e", "borderRadius": "24px", "padding": "44px",
    "borderLeft": "6px solid #ef4444", "opacity": 1.0, "transform": "scale(1.0)"
  },
  "animationIn": {"preset": "slideInLeft", "duration": "0.55s", "easing": "cubic-bezier(0.16, 1, 0.3, 1)", "distance": 48},
  "animations": [
    {
      "triggerBy": "voice1@word:Meet",
      "duration": "0.6s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "opacity": {"from": 1.0, "to": 0.42},
        "transform": {"from": "scale(1.0)", "to": "scale(0.96)"}
      }
    }
  ]
}
```

```json
{
  "tag": "div",
  "id": "card-j2v",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "style": {
    "backgroundColor": "#111a2e", "borderRadius": "24px", "padding": "44px",
    "borderLeft": "6px solid #334155"
  },
  "animations": [
    {
      "triggerBy": "voice1@word:Meet",
      "duration": "0.65s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "opacity": {"from": 0.28, "to": 1.0},
        "transform": {"from": "scale(0.94) translateY(16px)", "to": "scale(1.02) translateY(0px)"},
        "backgroundColor": {"from": "#111a2e", "to": "#162642"},
        "boxShadow": {"from": "0 0px 0px rgba(56,189,248,0.0)", "to": "0 28px 64px rgba(56,189,248,0.25)"}
      }
    }
  ]
}
```

> **How `animations[]` seeding works**: When the first keyframe on a property specifies `"from": 0.28`, the engine automatically holds that property at `0.28` from `t = 0s` until `"triggerBy": "voice1@word:Meet"` fires, then interpolates smoothly to `"to": 1.0` in Oklab / matrix space!

---

## 2. Word-Synced `<camera>` Focus Choreography

Wrap your scene shell inside `<camera>` and pan/zoom between the active regions of the layout as the narrator speaks:

```json
{
  "tag": "camera",
  "id": "scene-cam",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "attrs": {"zoom": 1.0, "panX": "0px", "panY": "0px"},
  "animations": [
    {
      "triggerBy": "voice1@word:browsers",
      "duration": "0.8s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "zoom": {"from": 1.0, "to": 1.07},
        "panX": {"from": "0px", "to": "110px"},
        "panY": {"from": "0px", "to": "-24px"}
      }
    },
    {
      "triggerBy": "voice1@word:Meet",
      "duration": "0.85s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "zoom": {"from": 1.07, "to": 1.08},
        "panX": {"from": "110px", "to": "-110px"},
        "panY": {"from": "-24px", "to": "-24px"}
      }
    },
    {
      "triggerBy": "voice1@word:broadcast",
      "duration": "0.75s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "zoom": {"from": 1.08, "to": 1.0},
        "panX": {"from": "-110px", "to": "0px"},
        "panY": {"from": "-24px", "to": "0px"}
      }
    }
  ]
}
```

---

## 3. Mandatory Kinetic Verbs (Minimum 3 `@word:` Motion Beats Per Scene)

Never render a scene where all metrics are static `<p>` tags and all rows sit motionless. Every narrated scene MUST include **at least 3 word-synchronized motion beats** distributed across ~20%, ~50%, and ~75% of the narration:

| Spoken Content | Banned Static Slide Pattern | Required J2V Kinetic Verb |
| :--- | :--- | :--- |
| **A Metric or Number** (*"159 FPS"*, *"68 MB"*, *"96% less"*) | Static `<p>159 FPS</p>` | `<counter>` rolling `from: 0, to: 159` + `<progress>` bar/ring sweeping on `vo@word:<number>` |
| **A Comparison (`A vs B`)** | Two static cards sitting at 100% opacity | Card A active at `0s`, Card B dormant (`opacity: 0.28`); at `vo@word:<pivot>`, Card A dims (`0.45`) and Card B ignites (`scale(1.02)`, glow) |
| **A Benchmark Table** | Static `<table>` with motionless rows | Table rows highlight sequentially via `animations[]` (`backgroundColor`, `transform: "scale(1.01)"`) as the narrator names each row, while bottom KPI counters roll on the verdict words |
| **Code & Terminal** | Static code screenshot or pre-filled text | `<rich-code typing: true>` + `<terminal>` executing commands on `@word:` + callout cards lighting up as each flag/concept is spoken |
| **Step / Flow Diagram** | All steps static or orphaned `→` arrows | All steps mounted in dormant outline (`opacity: 0.3`), lighting up (`opacity: 1.0`, `borderColor: accent`, `scale(1.03)`) step-by-step on `vo@word:first`, `vo@word:second`, `vo@word:third` |
| **Voiceover Presence** | Dead silent visual background | Live `<waveform audioId="voiceX" />` pulsing in the header/dock + `<audio>` pop/whoosh SFX on the key pivot word |

---

## 4. The 7 Invariant Motion Laws

1. **Every Spoken Beat Drives a Visual Verb**: Distribute 3–4 `@word:` triggers across the sentence (early ~20%, middle ~50%, payoff ~75%) so the viewer's eye is continuously guided to what the narrator is talking about right now.
2. **Move Only What Is Actively Referenced**: Once a card or headline completes its entrance or spotlight transition, hold it steady while the viewer reads it. Never add continuous wobble or drift to body text.
3. **Frame 0 Must Be Composed**: The scene backdrop, header, and initial focal stage must be present at `t = 0s` (never open on a blank black frame).
4. **Overlap, Don't Queue**: Stagger sibling entrances by **`60ms – 100ms`** (30–50% overlap).
5. **One Idea Per Move**: Combine at most two unified properties (`translateY + opacity` or `scale + opacity`).
6. **Weight & Overshoot for Physical Objects Only**: Use `popIn` / `easeOutBack` on badges and cards; **never** apply spring overshoot to `<counter>` numbers, `<text>`, or `opacity`.
7. **Asymmetric Entrance vs. Exit + 0.5s Transition Handles**:
   - Entrances: `0.5s – 0.7s` with `cubic-bezier(0.16, 1, 0.3, 1)`.
   - Exits: `0.25s – 0.35s` with `easeIn`.
   - Always hold scenes `until:voice@end + 0.5s` so scene transitions (`slideLeft`, `diagonalWipe`, `fade`) never slice through a freshly revealed punchline.
