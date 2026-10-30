# Motion Recipes, Word-Synced Choreography & The 7 Motion Laws

A J2V video is **NOT a static PowerPoint slide deck** with a voiceover track. Every scene must combine an **Attentive Visual Centerpiece** (`<img>`, multi-layer `<svg>`, `<chart>`, `<compare>`, `<math>`, or `<rich-code>`) with **Word-Synced Keyframe Choreography (`animations: [...]`)** triggered on `@word:` anchors.

---

## 1. Visual Centerpiece Choreography (Animating Photos, SVGs, Sliders & Charts on `@word:`)

1. **Documentary Photo Ken Burns + Spotlight `<callout>` (`news-brief`, `explainer`, `vertical-short`)**:
   - Wrap `<img src=".j2v/assets/real_photo.jpg" />` in `<camera>` with a smooth push-in (`zoom: 1.0 → 1.08`, `panX: "0px" → "-20px"`), and trigger `<callout>` pins (`triggerBy: "voice@word:..."`) to point out exact locations or details on the photograph!
2. **Animated `<compare>` Split Wipe (`explainer`, `promo-launch`, `business-data`)**:
   - Sweep the divider across two visual states (`[before, after]`) on the exact spoken pivot word:
   ```json
   {
     "tag": "compare",
     "id": "visual-wipe",
     "start": "0s",
     "duration": "until:voice@end + 0.5s",
     "style": {"width": "100%", "height": "580px", "borderRadius": "16px", "overflow": "hidden"},
     "attrs": {"position": 0.18, "direction": "horizontal", "beforeLabel": "COAL BASELINE", "afterLabel": "MOLTEN SALT STORAGE", "dividerColor": "#D94E28", "dividerWidth": 4},
     "animations": [
       {
         "triggerBy": "voice@word:storage",
         "duration": "1.2s",
         "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
         "properties": {
           "attrs.position": {"from": 0.18, "to": 0.82}
         }
       }
     ],
     "children": [
       {"tag": "svg", "content": "<svg viewBox='0 0 800 500'>...</svg>", "style": {"width": "100%", "height": "100%"}},
       {"tag": "svg", "content": "<svg viewBox='0 0 800 500'>...</svg>", "style": {"width": "100%", "height": "100%"}}
     ]
   }
   ```
3. **Progressive Multi-Layer `<svg>` Ignition (`explainer`, `stem-lecture`, `news-brief`)**:
   - Stack 2–3 `<svg>` layers with matching `viewBox` inside a `position: "relative"` stage. Keep Layer 1 (base map/axes/outline) at `opacity: 1.0` from `0s`, and ignite Layer 2 (active vectors, heat paths, locator rings) from `opacity: 0.15 → 1.0` via `animations[]` on `voice@word:<concept>`.

---

## 2. The Dormant-to-Spotlight Pattern (Zero Empty Holes + High-Impact Word Sync)

Instead of leaving half the canvas empty OR showing everything static at `t=0`, mount secondary/upcoming cards, steps, or table rows at scene start in a **dormant, receded state** (`opacity: 0.28`, `transform: "scale(0.95)"`) and **ignite** them on the exact spoken word using `animations: [...]` while dimming the previous element:

```json
{
  "tag": "div",
  "id": "step-card-2",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "style": {
    "backgroundColor": "${surface}", "borderRadius": "16px", "padding": "36px",
    "borderLeft": "6px solid ${accent}"
  },
  "animations": [
    {
      "triggerBy": "voice1@word:second",
      "duration": "0.6s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "opacity": {"from": 0.28, "to": 1.0},
        "transform": {"from": "scale(0.95) translateY(14px)", "to": "scale(1.02) translateY(0px)"}
      }
    }
  ]
}
```

> **How `animations[]` seeding works**: When the first keyframe on a property specifies `"from": 0.28`, the engine automatically holds that property at `0.28` from `t = 0s` until `"triggerBy": "voice1@word:second"` fires, then interpolates smoothly to `"to": 1.0` in Oklab / matrix space!

---

## 3. Word-Synced `<camera>` Focus Choreography

Wrap your scene shell or visual stage inside `<camera>` and pan/zoom between active regions of the layout as the narrator speaks:

```json
{
  "tag": "camera",
  "id": "scene-cam",
  "start": "0s",
  "duration": "until:voice1@end + 0.5s",
  "attrs": {"zoom": 1.0, "panX": "0px", "panY": "0px"},
  "animations": [
    {
      "triggerBy": "voice1@word:first",
      "duration": "0.8s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "zoom": {"from": 1.0, "to": 1.06},
        "panX": {"from": "0px", "to": "80px"},
        "panY": {"from": "0px", "to": "-16px"}
      }
    },
    {
      "triggerBy": "voice1@word:overall",
      "duration": "0.75s",
      "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
      "properties": {
        "zoom": {"from": 1.06, "to": 1.0},
        "panX": {"from": "80px", "to": "0px"},
        "panY": {"from": "-16px", "to": "0px"}
      }
    }
  ]
}
```

---

## 4. Mandatory Kinetic Verbs (Minimum 3 `@word:` Motion Beats Per Scene)

| Spoken Content | Banned Static Slide Pattern | Required J2V Kinetic Verb |
| :--- | :--- | :--- |
| **A Real-World Event / Place** | Plain text box describing a city/event | Real `<img/>` photo with `<camera>` Ken Burns zoom (`1.0 → 1.08`) OR multi-layer `<svg>` locator map with pulsing target ring + `<callout>` pin on `@word:<location>` |
| **A Physical / System Mechanism** | 3 plain text cards in a row | Rich 12+ element `<svg>` schematic where active pathways/vectors ignite on `@word:` + `<callout>` leader lines pointing to exact components |
| **A Before / After Transformation** | Two static text columns | `<compare>` split slider tweening `attrs.position` from `0.15 → 0.85` on `vo@word:<pivot>`, or Dormant-to-Spotlight `animations[]` ignition |
| **A Metric or Number** | Static `<p>93.4%</p>` | `<counter>` rolling `from: 0, to: 93.4` (`attrs.duration: "1.2s"`, node `duration: "until:vo@end + 0.5s"`) + `<chart>` or `<progress>` bar |
| **A Mathematical Law** | Plain text equation in a card | Plotted `<svg>` geometric curve/vector stage + native `<math>` derivation steps igniting sequentially on `@word:` |

---

## 5. The 7 Invariant Motion Laws

1. **Every Spoken Beat Drives a Visual Verb**: Distribute 3–4 `@word:` triggers across the sentence (early ~20%, middle ~50%, payoff ~75%).
2. **Move Only What Is Actively Referenced**: Hold landed text dead still while the viewer reads it.
3. **Frame 0 Must Be Composed**: The scene backdrop, header, and initial visual stage must be present at `t = 0s` (never open on a blank black frame).
4. **Overlap, Don't Queue**: Stagger sibling entrances by **`60ms – 100ms`**.
5. **One Idea Per Move**: Combine at most two unified properties (`translateY + opacity` or `scale + opacity`).
6. **No Spring Overshoot on Numbers**: Never apply spring bounce to `<counter>`, `<text>`, or `opacity`.
7. **0.5s Transition Handles**: Always hold scenes `until:voice@end + 0.5s` so transitions never clip the punchline.
