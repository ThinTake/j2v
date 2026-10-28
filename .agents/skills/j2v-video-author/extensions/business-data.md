# Extension: Business KPI Dashboard, Benchmarks & Data Viz (`business-data`)

Use for executive metric updates, Q3/Q4 pipeline reviews, engine benchmarks, charts, and comparative tables (`1920x1080`, 30–90s).

## 1. Narrative Arc & Pacing

- **Verdict-First Narration**: Open every scene with the executive takeaway (*"J2V renders 1080p video 13.2 times faster at one-tenth the memory"*), then unpack the supporting metrics.
- **Cadence**: ~135 WPM (`pace: 1.00`). Always speak AND display units (`$`, `%`, `ms`, `FPS`, `MB`). Captions **OFF** (numbers, labels, and delta pills carry comprehension).

## 2. Palette & Semantic Color Rules

- **Clean Executive Light**: `bg: "#F1F5F9"`, `surface: "#FFFFFF"`, `surfaceAlt: "#E2E8F0"`, `text: "#0F172A"`, `muted: "#64748B"`, `accent: "#2563EB"`, `accent2: "#0EA5E9"`, `border: "#CBD5E1"`.
- **Precision Instrument Dark**: `bg: "#090D16"`, `surface: "#131C2E"`, `surfaceAlt: "#1B263B"`, `text: "#F8FAFC"`, `muted: "#94A3B8"`, `accent: "#38BDF8"`, `accent2: "#10B981"`, `border: "#23304A"`.
- **Semantic Status Colors**: Good `#16A34A` (`#22C55E` on dark), Warning `#D97706` (`#F59E0B`), Bad `#DC2626` (`#EF4444`). Use **only** on delta badges, trend arrows, or cell text — never as full card backgrounds.
- **Chart Series Hierarchy**: Winner/Primary = `${accent}`, Secondary = `${accent2}`, Competitors/Baselines = muted slate (`#475569` or `#94A3B8`).

## 3. 3-Tier Benchmark / KPI Command Center Blueprint

Never place a `<table/>` or `<chart/>` alone in the middle of a 1080p screen with 500px of blank space underneath. Always pair it in a **3-Tier Command Center**:
- **Tier 1 (Header)**: Kicker + Verdict Title + Context Pill.
- **Tier 2 (Main Data Stage)**:
  - For `<chart>`: `65%` width chart (`height: "480px"`) on the left + `35%` width Hero KPI Callout Card on the right.
  - For `<table>`: Full-width table (`fontSize: "24px"`, cell padding `"22px 28px"`, winner row highlighted).
- **Tier 3 (Bottom 3-Metric Summary Dock)**: 3 equal cards (`gridTemplateColumns: "repeat(3, 1fr)"`) summarizing the key deltas so the full `80px..1000px` vertical frame is anchored.

```json
{
  "tag": "grid",
  "id": "kpi-summary-dock",
  "triggerBy": "voice@start + 0.2s",
  "duration": "until:voice@end",
  "style": {"display": "grid", "gridTemplateColumns": "repeat(3, 1fr)", "gap": "28px", "width": "100%"},
  "children": [
    {
      "tag": "div",
      "style": {"backgroundColor": "${surface}", "borderRadius": "18px", "padding": "28px 36px", "boxSizing": "border-box", "borderLeft": "6px solid #22c55e", "display": "flex", "flexDirection": "column", "gap": "8px"},
      "children": [
        {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "letterSpacing": "1.5px", "color": "${muted}"}, "content": "MEMORY FOOTPRINT"},
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "alignItems": "baseline", "justifyContent": "spaceBetween", "gap": "12px"},
          "children": [
            {"tag": "counter", "duration": "until:voice@end + 0.5s", "style": {"fontSize": "52px", "fontWeight": 800, "color": "${text}", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 68, "duration": "1.4s", "suffix": " MB", "easing": "easeOutCubic"}},
            {"tag": "span", "style": {"fontSize": "18px", "fontWeight": 700, "color": "#22c55e", "whiteSpace": "nowrap"}, "content": "↓ 96% vs Chrome"}
          ]
        }
      ]
    }
  ]
}
```

## 4. Business & Data Rules Checklist

1. **CARDS ENTER COMPLETE**: Never mount a KPI card at `t=0` while delaying its `<counter>` to `@60%` (leaves a blank box on screen). Mount the card and roll its counter together on the same trigger.
2. **MOUNT CHART WITH TITLE**: Trigger `<chart>` at `voice@start + 0.15s` with the scene header. Use `@word:` to pop the side callout or highlight badge.
3. **TABULAR NUMBERS**: Always set `"fontVariantNumeric": "tabular-nums"` on all counters and numeric table cells.
