# Containers & Genre-Authentic Scene Blueprints

Tags: `div, flex, row, grid, hr, ul/ol/li`. Never mix `content` + `children` on the same node. Always set `"boxSizing": "border-box"` on containers with `width: "100%"` or `height: "100%"` and `padding`.

Every scene must fill **68%–82%** of the safe frame. Give stages strong visual craft — pair text with visual media (`img`, `svg`, `chart`), or give cards distinct visual identity (surface contrast, pill badges, icons, and word-synced motion) rather than flat presentation bullet slides.

---

## Blueprint 1: The 40/60 Visual Centerpiece Stage (`explainer`, `stem-lecture`, `promo-launch`, `coding-tutorial`)

Left column (`40%`) carries the kicker, 2-line display headline, concise narrative lead, and word-triggered callouts; right column (`60%`, `height: "680px"`) carries the **Visual Centerpiece** (bespoke multi-element `svg` diagram/illustration, `compare` before/after image wipe, `math` + geometric plot, or `rich-code` + `terminal`).

```json
{
  "tag": "div",
  "id": "visual-split-stage",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "72px 112px", "display": "flex", "flexDirection": "row",
    "justifyContent": "spaceBetween", "alignItems": "center", "gap": "56px"
  },
  "children": [
    {
      "tag": "div",
      "id": "left-narrative-col",
      "style": {"flex": "0 0 600px", "height": "720px", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "18px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "${accent}"}, "content": "MECHANISM BREAKDOWN"},
            {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "68px", "fontWeight": 800, "lineHeight": 1.0, "letterSpacing": "-1.5px", "color": "${text}", "textWrap": "balance"}, "content": "How Thermal Storage Locks In Heat"},
            {"tag": "p", "style": {"fontSize": "26px", "lineHeight": 1.45, "color": "${muted}"}, "content": "Molten salt loops capture peak solar radiation and dispatch carbon-free steam overnight."}
          ]
        },
        {
          "tag": "div",
          "id": "key-takeaway-card",
          "style": {"padding": "28px 32px", "backgroundColor": "${surface}", "borderRadius": "16px", "borderLeft": "6px solid ${accent}", "display": "flex", "flexDirection": "column", "gap": "8px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "1.5px", "color": "${accent}"}, "content": "ROUND-TRIP EFFICIENCY"},
            {"tag": "counter", "duration": "until:voice@end + 0.5s", "style": {"fontSize": "52px", "fontWeight": 900, "color": "${text}", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 93.4, "rollDuration": "1.3s", "decimals": 1, "suffix": "%"}}
          ]
        }
      ]
    },
    {
      "tag": "div",
      "id": "right-visual-centerpiece",
      "style": {"flex": "1 1 0%", "height": "720px", "backgroundColor": "${surface}", "borderRadius": "20px", "padding": "32px", "boxSizing": "border-box", "borderWidth": "2px", "borderStyle": "solid", "borderColor": "${border}", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"}
    }
  ]
}
```

---

## Blueprint 2: Broadcast News & Documentary Package (`news-brief`)

Uses **sharp `0px–4px` corners** (never bubbly 24px SaaS cards!), a top `BREAKING` / Dateline strap, a center **60% Real Documentary Photo (`img` with Ken Burns `camera` push-in + `PHOTO:` credit) or `svg` Locator Map** paired with a 40% Sourced Fact Stack, and a bottom **Two-Tier Broadcast Chyron + Live `ticker`**.

```json
{
  "tag": "div",
  "id": "broadcast-package",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "56px 96px 40px 96px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "24px"
  },
  "children": [
    {
      "tag": "div",
      "id": "broadcast-top-strap",
      "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center", "width": "100%", "borderBottom": "4px solid #C8102E", "paddingBottom": "16px"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "16px"},
          "children": [
            {"tag": "div", "style": {"backgroundColor": "#C8102E", "color": "#FFFFFF", "padding": "8px 18px", "fontSize": "17px", "fontWeight": 800, "letterSpacing": "2px", "whiteSpace": "nowrap", "flexShrink": 0}, "content": "LIVE REPORT"},
            {"tag": "p", "style": {"fontSize": "20px", "fontWeight": 700, "letterSpacing": "1.5px", "color": "#0F141C"}, "content": "FRANKFURT · EUROPEAN CENTRAL BANK"}
          ]
        },
        {"tag": "p", "style": {"fontSize": "18px", "fontWeight": 700, "color": "#525866", "fontVariantNumeric": "tabular-nums"}, "content": "OCT 29 · VERIFIED DISPATCH"}
      ]
    },
    {
      "tag": "div",
      "id": "broadcast-center-stage",
      "style": {"width": "100%", "height": "620px", "display": "flex", "flexDirection": "row", "gap": "32px"},
      "children": [
        {
          "tag": "div",
          "id": "photo-or-map-frame",
          "style": {"flex": "1.35 1 0%", "height": "100%", "backgroundColor": "#0F141C", "position": "relative", "overflow": "hidden", "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#0F141C"}
        },
        {
          "tag": "div",
          "id": "sourced-facts-column",
          "style": {"flex": "1 1 0%", "height": "100%", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "20px"}
        }
      ]
    },
    {
      "tag": "div",
      "id": "broadcast-lower-third-and-ticker",
      "style": {"width": "100%", "display": "flex", "flexDirection": "column"},
      "children": [
        {
          "tag": "div",
          "style": {"width": "100%", "backgroundColor": "#0F141C", "padding": "20px 32px", "boxSizing": "border-box", "borderLeft": "10px solid #C8102E", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"},
          "children": [
            {"tag": "h2", "style": {"fontSize": "34px", "fontWeight": 800, "color": "#FFFFFF", "letterSpacing": "-0.5px"}, "content": "Eurozone Industrial Output Rises 2.4% Above Forecast"},
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "color": "#94A3B8", "whiteSpace": "nowrap"}, "content": "SOURCE: EUROSTAT OFFICIAL RELEASE"}
          ]
        },
        {
          "tag": "div",
          "style": {"width": "100%", "height": "46px", "backgroundColor": "#C8102E", "padding": "0 24px", "boxSizing": "border-box", "display": "flex", "flexDirection": "row", "alignItems": "center"},
          "children": [
            {"tag": "ticker", "style": {"width": "100%", "height": "36px", "fontSize": "18px", "fontWeight": 700, "color": "#FFFFFF"}, "attrs": {"items": ["EUROSTAT Q3 FLASH ESTIMATE: +2.4%", "MANUFACTURING PMI CLIMBS TO 51.8", "ENERGY INPUT COSTS DOWN 14% YOY"], "speed": 110, "separator": "  ///  "}}
          ]
        }
      ]
    }
  ]
}
```

---

## Blueprint 3: The 3-Tier Editorial Data / Diagram Command Center (`business-data`, `explainer`, `recap-digest`)

Distributes height across **Tier 1: Verdict Header (~16%)**, **Tier 2: Primary Visual Stage (`chart`, `table`, or `svg` Flow Diagram, ~58%)**, and **Tier 3: Bottom 3-Column KPI / Source Dock (~22%)**.

```json
{
  "tag": "div",
  "id": "editorial-command-center",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "68px 112px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "id": "tier-1-header",
      "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "flex-end", "width": "100%", "borderTop": "6px solid ${accent}", "paddingTop": "20px"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "column", "gap": "8px"},
          "children": [
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "2px", "color": "${accent}"}, "content": "QUARTERLY PERFORMANCE BRIEF"},
            {"tag": "h1", "style": {"fontFamily": "Playfair Display", "fontSize": "56px", "fontWeight": 800, "lineHeight": 1.04, "color": "${text}"}, "content": "Operating Margin Expands Across All Regions"}
          ]
        },
        {"tag": "p", "style": {"fontSize": "18px", "fontWeight": 700, "color": "${muted}", "whiteSpace": "nowrap"}, "content": "SOURCE: AUDITED Q4 FILINGS · USD"}
      ]
    },
    {
      "tag": "div",
      "id": "tier-2-chart-and-callout",
      "style": {"width": "100%", "flex": "1 1 0%", "display": "flex", "flexDirection": "row", "alignItems": "stretch", "gap": "32px"}
    },
    {
      "tag": "grid",
      "id": "tier-3-bottom-dock",
      "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "28px", "width": "100%"}
    }
  ]
}
```

---

## Blueprint 4: High-Contrast Color-Chapter & Interactive Comparison Stage

Use for act breaks, `compare` before/after image wipes, or closing payoff scenes. Step the scene `background` to a bold contrasting chapter color (`#D94E28`, `#990F3D`, `#122620`, or `#111113`) with a full-width visual centerpiece + early-anchored takeaway bar.

---

## Blueprint 5: Progressive Spatial Stage (Absolute Anchoring for Multi-Beat Scenes)

When a scene mounts cards incrementally on `@word:` beats, **never** use a `justifyContent: "spaceBetween"` flex column — Taffy snaps sibling positions on the single frame a new child mounts (1-frame layout jump). Use a `position: "relative"` stage with explicit absolute slots so each node enters without reflow:

```json
{
  "tag": "div",
  "id": "progressive-stage",
  "style": {
    "position": "relative", "width": "100%", "height": "100%",
    "boxSizing": "border-box", "overflow": "hidden"
  },
  "children": [
    {
      "tag": "div", "id": "hero-title-anchor",
      "start": "0s", "duration": "until:voice1@end + 0.5s",
      "animations": [
        {"triggerBy": "voice1@word:partial", "duration": "0.75s",
         "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
         "properties": {"transform": {"from": "translate(420px, 280px) scale(1.38)", "to": "translate(0px, 0px) scale(1.0)"}}}
      ],
      "style": {"position": "absolute", "left": "104px", "top": "64px", "width": "600px", "transformOrigin": "top left"}
    },
    {
      "tag": "div", "id": "visual-centerpiece",
      "triggerBy": "voice1@word:partial", "duration": "until:voice1@end + 0.5s",
      "animationIn": {"preset": "slideInRight", "duration": "0.55s", "distance": 80},
      "style": {"position": "absolute", "left": "760px", "top": "64px", "width": "1056px", "height": "640px"}
    },
    {
      "tag": "div", "id": "step-card-1",
      "triggerBy": "voice1@word:question", "duration": "until:voice1@end + 0.5s",
      "animationIn": {"preset": "popIn", "duration": "0.5s"},
      "style": {"position": "absolute", "left": "104px", "top": "440px", "width": "600px"}
    },
    {
      "tag": "div", "id": "step-card-2",
      "triggerBy": "voice1@word:pipe", "duration": "until:voice1@end + 0.5s",
      "animationIn": {"preset": "fadeInUp", "duration": "0.5s", "distance": 48},
      "style": {"position": "absolute", "left": "104px", "top": "700px", "width": "600px"}
    }
  ]
}
```

Rules: hero at `0s` seeded center-scale → dock on Beat 1 (**no `animationIn` on the hero** — it would blank Frame 0); centerpiece + cards mount via `triggerBy: "vo@word:..."` + `animationIn` (never `start: "0s"` + `opacity: 0.28`); for 2–3 sequential examples reuse one focal slot with `animationOut: {"preset": "slideOutUp"}` → next `animationIn`. Keep one base child (schedule card, code pane, first topic card) mounted with the parent so the container never slides in empty. Every mount trigger must leave **≥ 3.0s dwell** before `voice@end` — anchor late ideas on the sentence that leads into them, never on the final words. Keep landed centerpieces alive with paint-only `={{ sin(t) }}` float (never per-frame `width`/`top`). `j2v validate` warns on any faded node pre-mounted at `0s`, so treat a clean validate as the gate.

---

## Blueprint 6: Side-by-Side Comparative Cards (Feature & Competitor Comparison)

To compare features, competitor tools, or old vs new workflows, **always use side-by-side comparative cards (flex row) or a `<table>`**. Never wrap text or feature lists inside `<compare>` — the sliding divider slices words in half.

```json
{
  "tag": "div",
  "id": "comparative-cards-stage",
  "style": {
    "display": "flex", "flexDirection": "row", "width": "100%", "height": "580px",
    "boxSizing": "border-box", "gap": "36px", "alignItems": "stretch"
  },
  "children": [
    {
      "tag": "div",
      "id": "card-competitor",
      "triggerBy": "voice1@word:legacy",
      "animationIn": { "preset": "fadeInUp", "duration": "0.55s" },
      "style": {
        "flex": 1, "backgroundColor": "${surface}", "borderRadius": "20px",
        "border": "1px solid ${border}", "padding": "36px",
        "display": "flex", "flexDirection": "column", "gap": "20px", "boxSizing": "border-box"
      },
      "children": [
        { "tag": "div", "style": { "color": "${muted}", "fontSize": "15px", "fontWeight": 700, "letterSpacing": "1.5px" }, "content": "THE TRADITIONAL WAY" },
        { "tag": "h3", "style": { "color": "${text}", "fontSize": "32px", "fontWeight": 800 }, "content": "Manual Assembly" },
        {
          "tag": "div",
          "style": { "display": "flex", "flexDirection": "column", "gap": "14px" },
          "children": [
            {
              "tag": "div", "style": { "display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "12px" },
              "children": [
                { "tag": "icon", "attrs": { "name": "lucide:x-circle", "color": "#EF4444", "size": 22 } },
                { "tag": "span", "style": { "color": "${muted}", "fontSize": "22px" }, "content": "4–8 hour render latency" }
              ]
            },
            {
              "tag": "div", "style": { "display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "12px" },
              "children": [
                { "tag": "icon", "attrs": { "name": "lucide:x-circle", "color": "#EF4444", "size": 22 } },
                { "tag": "span", "style": { "color": "${muted}", "fontSize": "22px" }, "content": "Fragile browser automation" }
              ]
            }
          ]
        }
      ]
    },
    {
      "tag": "div",
      "id": "card-hero",
      "triggerBy": "voice1@word:native",
      "animationIn": { "preset": "popIn", "duration": "0.65s" },
      "style": {
        "flex": 1, "backgroundColor": "${surfaceAlt}", "borderRadius": "20px",
        "border": "2px solid ${accent}", "padding": "36px",
        "display": "flex", "flexDirection": "column", "gap": "20px", "boxSizing": "border-box",
        "boxShadow": "0 16px 40px rgba(0, 0, 0, 0.25)"
      },
      "children": [
        { "tag": "div", "style": { "color": "${accent}", "fontSize": "15px", "fontWeight": 700, "letterSpacing": "1.5px" }, "content": "NEXT-GENERATION" },
        { "tag": "h3", "style": { "color": "${text}", "fontSize": "32px", "fontWeight": 800 }, "content": "Native J2V Pipeline" },
        {
          "tag": "div",
          "style": { "display": "flex", "flexDirection": "column", "gap": "14px" },
          "children": [
            {
              "tag": "div", "style": { "display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "12px" },
              "children": [
                { "tag": "icon", "attrs": { "name": "lucide:check-circle-2", "color": "#10B981", "size": 22 } },
                { "tag": "span", "style": { "color": "${text}", "fontSize": "22px", "fontWeight": 600 }, "content": "Sub-millisecond Skia frame passes" }
              ]
            },
            {
              "tag": "div", "style": { "display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "12px" },
              "children": [
                { "tag": "icon", "attrs": { "name": "lucide:check-circle-2", "color": "#10B981", "size": 22 } },
                { "tag": "span", "style": { "color": "${text}", "fontSize": "22px", "fontWeight": 600 }, "content": "Zero headless browser overhead" }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```
