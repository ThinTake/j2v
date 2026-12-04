# Extension: Promo, Launch Video & Product Demo (`promo-launch`)

Use for product launches, SaaS feature tours, developer tool promos, and interactive UI clickthroughs (`1920x1080`, 25–90s).

## 1. High-Craft Product Identity (Apple Bento & Daylight Alabaster — No Generic Blue Grid!)

1. **PALETTE & SURFACE PROGRESSION**:
   - **Example — avoid:** Making every promo a dark-blue `#090d16` + `#38bdf8` cyan grid!
   - **DEFAULT — Daylight Alabaster & International Orange (Linear / Stripe / Teenage Engineering Vibe)**:
     ```json
     "fonts": ["Outfit", "Inter", "JetBrains Mono"],
     "variables": {
       "bg": "#F7F7F5", "surface": "#FFFFFF", "surfaceAlt": "#ECECE8",
       "ink": "#111113", "text": "#0F0F12", "muted": "#686870",
       "accent": "#FF4F00", "accent2": "#10B981", "border": "#DDDDD8"
     }
     ```
   - **CONTRAST CHAPTER — Pure Carbon Matte (`#111113` ground, `#1C1C20` surface, `#FF4F00` or `#10B981` accent)**: Step to Carbon Matte on the UI demo or closing monument scene so the video has dramatic daylight-to-carbon contrast!
3. **CAPTIONS POLICY (OFF by Default — UI & Hero Typography Lead)**:
    - Promo captions are **OFF** per `agent/story-and-pacing` §2. Enable the standard `<captions>` recipe below only for testimonial or quote-driven beats, keeping the band `16px–24px` clear of CTA bars:
    ```json
    {
      "tag": "captions",
      "triggerBy": "voice1@start",
      "duration": "until:voice1@end",
      "attrs": {"audioId": "voice1", "wordHighlight": true, "highlightColor": "#FF4F00", "maxLines": 2},
      "style": {"width": "100%", "height": "110px"}
    }
    ```
2. **MANDATORY ATTENTIVE VISUALS**:
   - **Scene 1 (The Bottleneck vs. Breakthrough)**: Use a Split-Stage / 2-Up Comparative Bento build: Hero Title docks top-left on Beat 1 while 2 Bento cards mount incrementally (`triggerBy: "vo@word:..."` + `animationIn: popIn`) comparing the bottleneck vs breakthrough with icons and badges. (Reserve an animated `compare` split slider strictly if comparing two visual UI screenshots).
   - **Scene 2 (Interactive Product Demo)**: Full-stage OS/App Window (`height: "660px"`) with internal UI controls, a root-level `cursor` moving along curved waypoints to click a button (`action: "click"`), and `camera` zooming in (`1.0 → 1.12`) on the activated UI panel!
   - **Scene 3 (Monument Bento Grid + Early CTA)**: 4-cell Bento grid with custom `svg` icons, `counter` rolls (`attrs.rollDuration: "1.2s"`), and an early-anchored CTA command/URL bar (`voice@start + 0.4s`).

## 2. Interactive App Window + `cursor` + `camera` Blueprint

```json
{
  "tag": "div",
  "id": "app-window-frame",
  "style": {
    "width": "100%", "height": "640px", "backgroundColor": "#FFFFFF",
    "borderRadius": "20px", "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#DDDDD8",
    "boxShadow": "0 28px 60px rgba(15, 15, 18, 0.10)", "overflow": "hidden",
    "display": "flex", "flexDirection": "column"
  },
  "children": [
    {
      "tag": "div",
      "style": {
        "height": "52px", "backgroundColor": "#ECECE8", "padding": "0 24px",
        "display": "flex", "flexDirection": "row", "alignItems": "center", "justifyContent": "spaceBetween"
      },
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "gap": "10px"},
          "children": [
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#FF5F56"}},
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#FFBD2E"}},
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#27C93F"}}
          ]
        },
        {"tag": "div", "style": {"padding": "6px 28px", "backgroundColor": "#FFFFFF", "borderRadius": "8px", "fontSize": "16px", "fontWeight": 600, "color": "#686870", "whiteSpace": "nowrap"}, "content": "studio.pulse.dev/pipeline"},
        {
          "tag": "div",
          "id": "deploy-btn",
          "style": {"padding": "8px 20px", "backgroundColor": "#FF4F00", "borderRadius": "8px", "fontSize": "15px", "fontWeight": 800, "color": "#FFFFFF", "whiteSpace": "nowrap", "flexShrink": 0},
          "content": "DEPLOY RELEASE →"
        }
      ]
    },
    {
      "tag": "div",
      "style": {"flex": "1 1 0%", "padding": "32px", "display": "flex", "flexDirection": "row", "gap": "28px"}
    }
  ]
}
```
