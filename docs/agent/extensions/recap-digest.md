# Extension: Roundup, Countdown & Weekly Digest (`recap-digest`)

Use for "Top 5" countdowns, week-in-review digests, changelog roundups, and multi-item briefings (`1920x1080` or `1080x1080`, 45–120s).

## 1. Narrative Arc & Parallel Briefing Cadence

- **Act Structure**:
  1. **Menu Cold Open (0–6s)**: *"4 launches in 60 seconds"* — shows the full numbered agenda grid at `t = 0s` with items staggering in at `+0.10s` intervals.
  2. **Sequential Numbered Items**: 1 scene per item with consistent spatial coordinates so the viewer's eye learns the grid immediately.
  3. **Synthesized Takeaway (Final 6s)**: Summary comparison + closing CTA anchored early (`voice@start + 0.3s`).
- **Narration**: Brisk briefing cadence, ~140 WPM (`pace: 1.10`). Use parallel transition signposts (*"First… Second… Third… Finally…"*).

## 2. Palette & Visual Consistency Rule

- **Single Palette Across All Items**: Choose either **Obsidian Midnight** (`#090D16` / `#131C2E` / `#38BDF8`) or **Clean Slate** (`#F1F5F9` / `#FFFFFF` / `#2563EB`) and keep it consistent across the entire roundup. Visual variety comes from the right-hand proof media/metrics, never from random rainbow card recoloring.

## 3. Locked Recap Item Stage Blueprint (Progress Rail + Item Card + Proof)

Every item scene uses a locked 3-tier structure so cuts (`0.3s` `fade`) feel like crisp chapter flips inside a single broadcast instrument:
- **Tier 1 (Top Segmented Rail)**: Item counter badge (`ITEM 02 / 04`) + `<progress mode="segmented" segments="4" />`.
- **Tier 2 (60/40 Item Split, `height: "560px"`)**: Left card holds large item number (`02`), 2-line headline, and "Why It Matters" callout; Right card holds the key metric counter, chart, or code diff.
- **Tier 3 (Bottom Context Strip)**: Next-up preview or source/tag metadata bar.

```json
{
  "tag": "div",
  "id": "recap-top-rail",
  "style": {"width": "100%", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center", "gap": "32px"},
  "children": [
    {
      "tag": "div",
      "style": {"alignSelf": "center", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "10px 22px", "backgroundColor": "#38bdf8", "borderRadius": "9999px", "fontSize": "18px", "fontWeight": 800, "color": "#090d16"},
      "content": "STORY 02 OF 04"
    },
    {
      "tag": "progress",
      "style": {"flex": "1 1 0%", "height": "14px"},
      "attrs": {"mode": "segmented", "segments": 4, "gap": 10, "from": 25, "to": 50, "duration": "0.6s", "color": "#38bdf8", "trackColor": "#1b263b", "showValue": false}
    }
  ]
}
```

## 4. Recap & Digest Rules Checklist

1. **COLD OPEN FRAME 0 COMPOSED**: In Scene 1, the agenda header must be visible at `t = 0s` (never fade in the main title late).
2. **CONTENT-DRIVEN CARD HEIGHT INSIDE FULL SHELL**: Use `flex: "1 1 0%"` inside the `height: "100%"` scene shell so item cards fill the stage cleanly without clipping multi-line descriptions.
3. **EARLY TAKEAWAY ANCHOR**: Anchor the final takeaway banner no later than `voice@start + 0.3s` (or `@25%`) so it holds for `≥ 3.5s`.
