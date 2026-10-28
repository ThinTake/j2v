# Containers & Full-Frame Scene Blueprints

Tags: `div, flex, row, grid, hr, ul/ol/li`. Never mix `content` + `children` on the same node. Always set `"boxSizing": "border-box"` on containers with `width: "100%"` or `height: "100%"` and `padding`.

Every scene in a 1920×1080 or 1080×1920 video must use one of these **4 Full-Viewport Scene Blueprints** so content fills **68%–82%** of the safe frame and never leaves a 500px bottom or right dead-space desert.

---

## Blueprint 1: The 60/40 Asymmetric Split Stage (Hero / Code / Demo / Proof)

Left column (`40%`) carries the kicker, 2-line display headline, narrative lead, and 2–3 key callouts; right column (`60%`) carries the dominant visual proof (code editor, terminal, chart, or UI mockup) spanning `620px–720px` in height.

```json
{
  "tag": "div",
  "id": "split-stage",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "80px 120px", "display": "flex", "flexDirection": "row",
    "justifyContent": "spaceBetween", "alignItems": "center", "gap": "64px"
  },
  "children": [
    {
      "tag": "div",
      "id": "left-narrative",
      "style": {"flex": "0 0 620px", "display": "flex", "flexDirection": "column", "gap": "24px"},
      "children": [
        {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "#38bdf8"}, "content": "DEVELOPER EXPERIENCE"},
        {"tag": "h1", "style": {"fontSize": "68px", "fontWeight": 800, "lineHeight": 1.02, "letterSpacing": "-2px", "color": "#f8fafc", "textWrap": "balance"}, "content": "Native Code & Terminal Typing"},
        {"tag": "p", "style": {"fontSize": "28px", "lineHeight": 1.45, "color": "#94a3b8"}, "content": "Crisp syntax highlighting and deterministic command sessions with zero browser overhead."},
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "16px", "marginTop": "16px", "padding": "28px 32px", "backgroundColor": "#131c2e", "borderRadius": "16px", "borderLeft": "6px solid #38bdf8"},
          "children": [
            {"tag": "p", "style": {"fontSize": "20px", "fontWeight": 700, "color": "#f8fafc"}, "content": "159 FPS Raster Throughput"},
            {"tag": "p", "style": {"fontSize": "22px", "color": "#94a3b8"}, "content": "Pre-baked Rhai frame tables with zero runtime VM locks."}
          ]
        }
      ]
    },
    {
      "tag": "div",
      "id": "right-stage",
      "style": {"flex": "1 1 0%", "height": "680px", "display": "flex", "flexDirection": "column", "gap": "24px"}
    }
  ]
}
```

---

## Blueprint 2: The 3-Tier Command Center (Tables, Charts, DAG Diagrams & Waveforms)

Prevents the classic "short table/diagram in the middle with 500px of blank space at the bottom" defect. Distributes height across **Tier 1: Header Bar (~15%)**, **Tier 2: Primary Visual Stage (~58%)**, and **Tier 3: Bottom 3-Column Telemetry / Verdict Dock (~22%)**.

```json
{
  "tag": "div",
  "id": "command-center",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "72px 120px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "32px"
  },
  "children": [
    {
      "tag": "div",
      "id": "tier-1-header",
      "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "flex-end", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "12px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "#38bdf8"}, "content": "PRODUCTION BENCHMARKS"},
            {"tag": "h1", "style": {"fontSize": "56px", "fontWeight": 800, "lineHeight": 1.05, "color": "#f8fafc"}, "content": "Resource & Latency Comparison"}
          ]
        },
        {
          "tag": "div",
          "style": {"alignSelf": "flex-end", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "10px 22px", "backgroundColor": "#131c2e", "borderRadius": "9999px", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#38bdf8", "fontSize": "18px", "fontWeight": 700, "color": "#38bdf8"},
          "content": "1080p60 · 16 WORKER THREADS"
        }
      ]
    },
    {
      "tag": "div",
      "id": "tier-2-main-stage",
      "style": {"width": "100%", "flex": "1 1 0%", "display": "flex", "flexDirection": "row", "alignItems": "stretch", "gap": "32px"}
    },
    {
      "tag": "grid",
      "id": "tier-3-bottom-dock",
      "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "28px", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "style": {"backgroundColor": "#131c2e", "borderRadius": "16px", "padding": "24px 32px", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
          "children": [
            {"tag": "p", "style": {"fontSize": "20px", "color": "#94a3b8", "fontWeight": 600}, "content": "PEAK MEMORY"},
            {"tag": "p", "style": {"fontSize": "36px", "color": "#38bdf8", "fontWeight": 800, "fontVariantNumeric": "tabular-nums"}, "content": "68 MB"}
          ]
        }
      ]
    }
  ]
}
```

---

## Blueprint 3: Balanced 2-Up / 4-Cell Bento Comparison Grid

Both columns mount at `voice@start + 0.15s` so the frame is immediately balanced. Populate each comparison card with 3 internal zones (Header + 3-Item Feature/Bullet Stack + Bottom Metric Footer) so card interiors never look hollow.

```json
{
  "tag": "div",
  "id": "comparison-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "72px 120px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "36px"
  },
  "children": [
    {
      "tag": "div",
      "style": {"display": "flex", "flexDirection": "column", "gap": "12px"},
      "children": [
        {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "#38bdf8"}, "content": "ARCHITECTURE SHIFT"},
        {"tag": "h1", "style": {"fontSize": "60px", "fontWeight": 800, "color": "#f8fafc"}, "content": "Headless Browsers vs. Native Skia"}
      ]
    },
    {
      "tag": "grid",
      "style": {"display": "grid", "gridTemplateColumns": "1fr 1.15fr", "gap": "40px", "flex": "1 1 0%", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "id": "col-pain",
          "style": {"backgroundColor": "#131c2e", "borderRadius": "24px", "padding": "44px", "boxSizing": "border-box", "borderLeft": "6px solid #ef4444", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"}
        },
        {
          "tag": "div",
          "id": "col-solution",
          "style": {"backgroundColor": "#162238", "borderRadius": "24px", "padding": "44px", "boxSizing": "border-box", "borderLeft": "6px solid #38bdf8", "boxShadow": "0 24px 56px rgba(56,189,248,0.14)", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"}
        }
      ]
    }
  ]
}
```

---

## Blueprint 4: Monument Chapter / Closing Payoff Stage

Full-height impact layout for opening hooks, act breaks, and closing CTA scenes. Fills top, center, and bottom tiers so the final screen never looks like a floating title over a 600px empty grid.

```json
{
  "tag": "div",
  "id": "monument-payoff",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "80px 120px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "alignItems": "center", "textAlign": "center"
  },
  "children": [
    {
      "tag": "div",
      "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "gap": "20px"},
      "children": [
        {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2.5px", "color": "#38bdf8"}, "content": "AUTONOMOUS VIDEO ENGINE"},
        {"tag": "h1", "style": {"fontSize": "92px", "fontWeight": 900, "lineHeight": 0.96, "letterSpacing": "-3px", "color": "#f8fafc"}, "content": "Render Fast. Scale Infinitely."},
        {"tag": "p", "style": {"fontSize": "30px", "color": "#94a3b8"}, "content": "Native Rust · Google Skia · 48kHz Audio Bus · Zero Headless Browsers"}
      ]
    },
    {
      "tag": "grid",
      "style": {"display": "grid", "gridTemplateColumns": "repeat(4, 1fr)", "gap": "24px", "width": "100%"},
      "children": [
        {"tag": "div", "style": {"backgroundColor": "#131c2e", "borderRadius": "16px", "padding": "28px 24px", "display": "flex", "flexDirection": "column", "gap": "8px"}, "children": [
          {"tag": "p", "style": {"fontSize": "44px", "fontWeight": 800, "color": "#38bdf8", "fontVariantNumeric": "tabular-nums"}, "content": "159 FPS"},
          {"tag": "p", "style": {"fontSize": "20px", "color": "#cbd5e1", "fontWeight": 600}, "content": "Parallel Skia Workers"}
        ]}
      ]
    },
    {
      "tag": "div",
      "id": "cta-bar",
      "style": {"width": "100%", "backgroundColor": "#162238", "borderRadius": "20px", "padding": "28px 48px", "boxSizing": "border-box", "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#38bdf8", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
      "children": [
        {"tag": "p", "style": {"fontFamily": "JetBrains Mono", "fontSize": "28px", "fontWeight": 700, "color": "#f8fafc"}, "content": "$ cargo install j2v-cli"},
        {"tag": "p", "style": {"fontSize": "24px", "fontWeight": 700, "color": "#38bdf8"}, "content": "github.com/j2v-rs/j2v →"}
      ]
    }
  ]
}
```
