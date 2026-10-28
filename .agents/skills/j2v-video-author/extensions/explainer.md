# Extension: Conceptual Explainer & Faceless Deep-Dive (`explainer`)

Use for "How X Works", system architecture breakdowns, concept explainers, and educational essays (`1920x1080`, 40–90s).

## 1. Narrative Arc & Pacing

- **Act Structure**: Problem Hook (everyday friction in first 4s) → Mechanism Stage ($A \to B \to C$ progressive topology) → Concrete Payoff (metric or before/after comparison).
- **Narration**: Warm, clear teacher persona, ~130 WPM (`pace: 1.00`), 10–18 words per sentence. Captions **OFF** on 16:9 (diagrams, step cards, and callouts carry comprehension).

## 2. Curated Explainer Palettes (Don't Default to Dark Void!)

- **Default — Warm Editorial Paper**:
  `bg: "#F6F1E7"`, `surface: "#FFFFFF"`, `surfaceAlt: "#EDE5D5"`, `text: "#1C1917"`, `muted: "#78716C"`, `accent: "#C2410C"`, `accent2: "#1D4ED8"`, `border: "#E2D9C5"`.
- **Technical / Systems — Engineering Blueprint**:
  `bg: "#152C6B"`, `surface: "#1E3A8A"`, `surfaceAlt: "#2746A5"`, `text: "#FFFFFF"`, `muted: "#BFDBFE"`, `accent: "#7DD3FC"`, `accent2: "#FDE68A"`, `border: "#3B82F6"`.

## 3. Progressive Flow Diagram Blueprint (Zero Orphaned Arrows!)

When staging a 3-step mechanism ($Step\ 1 \to Step\ 2 \to Step\ 3$), **never** leave `→` arrows untimed between delayed step cards, and **never** leave the lower 450px empty. Use **Blueprint 2 (3-Tier Command Center)**: Tier 1 Header + Tier 2 3-Step Row (`height: "420px"`) + Tier 3 Bottom Summary/Callout Bar (`height: "140px"`):

```json
{
  "tag": "div",
  "id": "tier-2-flow-row",
  "style": {
    "width": "100%", "flex": "1 1 0%",
    "display": "flex", "flexDirection": "row", "alignItems": "stretch", "justifyContent": "spaceBetween", "gap": "24px"
  },
  "children": [
    {
      "tag": "div",
      "id": "step-1-card",
      "triggerBy": "voice@start + 0.15s",
      "duration": "until:voice@end",
      "style": {"flex": "1 1 0%", "backgroundColor": "${surface}", "borderRadius": "20px", "padding": "36px", "boxSizing": "border-box", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"},
      "animationIn": {"preset": "fadeInUp", "duration": "0.5s", "distance": 24}
    },
    {
      "tag": "div",
      "id": "step-2-with-arrow",
      "triggerBy": "voice@word:second",
      "duration": "until:voice@end",
      "style": {"flex": "1.15 1 0%", "display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "24px"},
      "animationIn": {"preset": "fadeInLeft", "duration": "0.5s", "distance": 24},
      "children": [
        {"tag": "p", "style": {"fontSize": "36px", "fontWeight": 800, "color": "${accent}", "flexShrink": 0}, "content": "→"},
        {
          "tag": "div",
          "style": {"flex": "1 1 0%", "height": "100%", "backgroundColor": "${surface}", "borderRadius": "20px", "padding": "36px", "boxSizing": "border-box", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"}
        }
      ]
    }
  ]
}
```

## 4. Explainer Rules & Gotchas

1. **Group Arrow + Card Together**: Always wrap the incoming `→` connector inside the same timed container as the step card it points to (or mount all 3 cards at `voice@start + 0.15s` and highlight each card's border/badge on its `@word:`).
2. **Close the Bottom Tier**: Always include a Tier-3 bottom takeaway banner, timeline bar, or 3-metric strip below a horizontal flow diagram so the screen achieves 70–80% vertical occupancy.
3. **Waveform Containment**: If using `<waveform>`, wrap it inside a sized relative card with an explicit `gradient` array (`["#C2410C", "#1D4ED8"]`) — never mount a bare `<waveform>` at scene root.
