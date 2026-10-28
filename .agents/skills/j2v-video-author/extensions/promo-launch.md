# Extension: Promo, Launch Video & Product Demo (`promo-launch`)

Use for product launches, SaaS feature tours, developer tool promos, and UI clickthroughs (`1920x1080`, 25–90s).

## 1. Narrative Arc & Pacing

- **Act Structure**:
  1. **Pain / Bottleneck Hook (0–5s)**: Concrete problem stated in 1 sentence; Balanced 2-Up Comparison (`Before vs. After`) or bold monument hook.
  2. **3 Proof / Feature Beats (5–50s)**: Rotate layout blueprints across scenes (`60/40 Split Stage` → `Browser/OS UI Shell with Cursor` → `3-Tier Benchmark Command Center`). Never use the same layout twice in a row.
  3. **Monument Payoff & CTA (Final 5–8s)**: Shift background atmosphere (spotlight or contrasting color chapter), 4-column metric strip + prominent CTA command/URL bar held for `≥ 3.5s`.
- **Narration**: Confident PM/founder persona, ~135 WPM (`pace: 1.05`), 8–14 words per sentence. Pause `0.6s` after UI clicks so the viewer registers state changes. Captions **OFF** (hero typography and UI carry comprehension).

## 2. Palette & Surface Progression (Anti-Monotony Rule)

- **Brand-First Sampling**: Map the product's real canvas to `bg`, card/window to `surface`, primary CTA to `accent`.
- **Fallback Tech Launch**: Obsidian `#090D16`, Surface `#131C2E`, SurfaceAlt `#1B263B`, Text `#F8FAFC`, Muted `#94A3B8`, Accent `#38BDF8`.
- **Mandatory Scene Variety**:
  - Alternate between **System A (Off-Center Radial Spotlight + Grid)**, **System B (Dual-Tone 40/60 Split Stage)**, and **System C (High-Contrast Payoff Chapter)** so consecutive scenes never look like clones.

## 3. Browser / App Shell & Cursor Choreography Blueprint

When showing a UI flow, wrap the interface in an entrance-free OS/browser window frame (`height: "700px"`) and place `<cursor>` at the **scene root** targeting element IDs:

```json
{
  "tag": "div",
  "id": "browser-window",
  "style": {
    "width": "100%", "height": "680px", "backgroundColor": "#131c2e",
    "borderRadius": "20px", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#23304a",
    "boxShadow": "0 32px 64px rgba(0,0,0,0.45)", "overflow": "hidden",
    "display": "flex", "flexDirection": "column"
  },
  "children": [
    {
      "tag": "div",
      "id": "window-topbar",
      "style": {
        "height": "52px", "backgroundColor": "#0d1424", "padding": "0 24px",
        "display": "flex", "flexDirection": "row", "alignItems": "center", "justifyContent": "spaceBetween"
      },
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "gap": "10px"},
          "children": [
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#ff5f56"}},
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#ffbd2e"}},
            {"tag": "div", "style": {"width": "14px", "height": "14px", "borderRadius": "9999px", "backgroundColor": "#27c93f"}}
          ]
        },
        {
          "tag": "div",
          "style": {"padding": "6px 28px", "backgroundColor": "#131c2e", "borderRadius": "8px", "fontSize": "16px", "color": "#94a3b8", "whiteSpace": "nowrap"},
          "content": "app.acme.dev/deploy"
        },
        {"tag": "div", "style": {"width": "60px"}}
      ]
    },
    {
      "tag": "div",
      "id": "app-body",
      "style": {"flex": "1 1 0%", "display": "flex", "flexDirection": "row"}
    }
  ]
}
```

## 4. Promo & Demo Rules Checklist

1. **Both Comparison Cards Mount at Start**: In a `Before vs. After` hook scene, mount both cards at `voice@start + 0.15s`. Use `vo@word:<solution>` to trigger the right card's glow/counter — never leave the right half of the screen blank for 7 seconds.
2. **Root-Level Cursor**: Place `<cursor>` as a direct child of `scene.nodes[]` with `waypoints: [{"time": "1.0s", "target": {"id": "deploy-btn"}, "hold": "0.6s"}, {"time": "1.6s", "action": "click"}]`.
3. **Payoff CTA Early Anchor**: In the closing scene, anchor the CTA bar (`$ cargo install …` or URL) to the first sentence (`voice@start + 0.4s`), never the final word (`word:today`).
