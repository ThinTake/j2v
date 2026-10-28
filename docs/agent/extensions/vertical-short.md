# Extension: 9:16 Vertical Short, Reel & TikTok (`vertical-short`)

Use for YouTube Shorts, TikToks, Instagram Reels, and punchy mobile social clips (`1080x1920`, 30 FPS, 15–45s).

## 1. Narrative Arc & High-Retention Pacing

- **Single Thesis**: Exactly ONE core idea per short.
  - **0.0–1.5s (Immediate Hook)**: Frame 0 is 100% composed (never fade in from black). Opens with a provocative claim or shocking stat (*"Browser video engines waste 90% of your RAM."*).
  - **1.5–35s (Rapid Proof Beats)**: Trigger a distinct visual change or scene cut every **3–5 seconds** on sentence boundaries.
  - **Final 3s (Payoff & Follow CTA)**: Giant stat lockup + clear CTA held for `≥ 2.0s`.
- **Narration**: Punchy creator cadence, ~150 WPM (`pace: 1.20`), short 6–12 word sentences.

## 2. The 9:16 Platform-Safe Cage (Mandatory Coordinates)

TikTok, Reels, and Shorts cover the top status bar (`y < 160px`), the bottom caption/description drawer (`y > 1520px`), and the lower-right engagement rail (`x > 940px, y > 1050px`).

```
+---------------------------------------+ y = 0
|      TOP PLATFORM UI DANGER ZONE      | (0 .. 180px)
+---------------------------------------+ y = 180px
|  ZONE 1: Progress Bar + Hook Title    | (180 .. 440px)
+---------------------------------------+ y = 460px
|                                       |
|  ZONE 2: Dominant Hero Visual / Card  | (460 .. 1260px)
|          (45%–50% of screen height)   |
|                                       |
+---------------------------------------+ y = 1280px
|  ZONE 3: Karaoke Word Captions        | (1280 .. 1480px)
+---------------------------------------+ y = 1500px
|    BOTTOM PLATFORM UI DANGER ZONE     | (1500 .. 1920px — KEEP EMPTY!)
+---------------------------------------+ y = 1920px
```

## 3. 9:16 Vertical Scene Shell Blueprint

```json
{
  "tag": "div",
  "id": "short-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "180px 64px 360px 64px",
    "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "32px"
  },
  "children": [
    {
      "tag": "div",
      "id": "zone-1-top-hook",
      "style": {"display": "flex", "flexDirection": "column", "gap": "16px"},
      "children": [
        {"tag": "progress", "style": {"width": "100%", "height": "10px"}, "attrs": {"mode": "linear", "from": 0, "to": 100, "duration": "until:voice@end", "color": "#38bdf8", "showValue": false}},
        {"tag": "h1", "style": {"fontSize": "72px", "fontWeight": 900, "lineHeight": 0.96, "letterSpacing": "-2px", "color": "#f8fafc", "textWrap": "balance"}, "content": "Stop Rendering Video in Chrome."}
      ]
    },
    {
      "tag": "div",
      "id": "zone-2-hero-card",
      "style": {
        "width": "100%", "height": "680px", "backgroundColor": "#131c2e",
        "borderRadius": "28px", "padding": "48px", "boxSizing": "border-box",
        "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#38bdf8",
        "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center", "gap": "24px"
      }
    },
    {
      "tag": "captions",
      "id": "zone-3-karaoke",
      "triggerBy": "voice@start",
      "duration": "until:voice@end",
      "style": {"width": "100%", "height": "140px"},
      "attrs": {"audioId": "voice", "wordHighlight": true, "highlightColor": "#facc15", "maxLines": 2}
    }
  ]
}
```

## 4. Vertical Short Rules Checklist

1. **Captions ALWAYS ON, Never Duplicated**: Enable `wordHighlight: true` captions in Zone 3, and **never** repeat the spoken script as a paragraph block inside Zone 2 (Zone 2 is strictly for big numbers, diagrams, or visual proof).
2. **Typography Floor ≥ 36px**: Mobile viewers watch at arm's length. Hero titles `68–96px` (≤ 2 lines, ≤ 24 chars), card labels `≥ 28px`, numbers `96–140px`.
3. **Fast Cuts Only**: Use `cut` or `fade` (`0.25s`) or `slideUp` (`0.3s`). Never use slow horizontal wipes on 9:16 video.
