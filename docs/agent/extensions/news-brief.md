# Extension: News Package, Breaking Brief & Sourced Report (`news-brief`)

Use for breaking news briefs, policy/market updates, investigative fact packages, and anchor reports (`1920x1080` or `1080x1350`, 30–60s).

## 1. Narrative Arc & Journalistic Cadence

- **Inverted Pyramid**:
  1. **Cold Open (0–6s)**: Dateline + `BREAKING` / `REPORT` kicker + 6-word headline (composed at `t = 0s`).
  2. **Key Sourced Facts (6–40s)**: Staged fact & figure cards (Who / What / When / Official Numbers) with mandatory source attribution on every card.
  3. **Context & Outlook (Final 10s)**: Forward-looking timeline or implication takeaway.
- **Narration**: Neutral, declarative anchor tone, ~135 WPM (`pace: 1.00`). Attribute every claim (*"According to Treasury data…"*, *"Officials confirmed…"*). Zero hype adjectives.
- **Audio Mix**: Barely audible broadcast bed (`volume: 0.06–0.08`) or silence; zero playful SFX. Transitions: crisp `cut` or `0.3s` `fade` only.

## 2. Broadcast Palette & Semantic Red Rule

- **Clean Broadcast Slate**:
  `bg: "#F1F5F9"`, `surface: "#FFFFFF"`, `surfaceAlt: "#E2E8F0"`, `text: "#0F172A"`, `muted: "#64748B"`, `accent: "#B91C1C"`, `accent2: "#1D4ED8"`, `border: "#CBD5E1"`.
- **Evening Broadcast Dark**:
  `bg: "#090D16"`, `surface: "#131C2E"`, `surfaceAlt: "#1B263B"`, `text: "#F8FAFC"`, `muted: "#94A3B8"`, `accent: "#EF4444"`, `accent2: "#38BDF8"`, `border: "#23304A"`.
- **Urgent Red Invariant**: Crimson red (`#B91C1C` / `#EF4444`) is strictly reserved for the top dateline chip, live indicator bar, and focal figure — never fill entire cards with red.

## 3. Broadcast Fact Stage + Lower-Third Attribution Blueprint

Fill the 1080p frame with a 3-Tier Broadcast Grid: Tier 1 Dateline Header + Tier 2 2-Column Fact & Metric Stage (`height: "520px"`) + Tier 3 Lower-Third Source & Quote Banner (`height: "150px"`):

```json
{
  "tag": "div",
  "id": "lower-third-banner",
  "style": {
    "width": "100%", "backgroundColor": "${surface}", "borderRadius": "16px",
    "padding": "24px 36px", "boxSizing": "border-box",
    "borderLeft": "8px solid ${accent}",
    "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "center"
  },
  "children": [
    {
      "tag": "div",
      "style": {"display": "flex", "flexDirection": "column", "gap": "6px"},
      "children": [
        {"tag": "p", "style": {"fontSize": "24px", "fontWeight": 800, "color": "${text}"}, "content": "\"The 6–3 transit vote unlocks $1.4B in regional rail modernization.\""},
        {"tag": "p", "style": {"fontSize": "18px", "fontWeight": 600, "color": "${muted}"}, "content": "SOURCE: METROPOLITAN TRANSIT AUTHORITY · OFFICIAL FILING"}
      ]
    },
    {
      "tag": "div",
      "style": {"alignSelf": "center", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "10px 20px", "backgroundColor": "${surfaceAlt}", "borderRadius": "8px", "fontSize": "16px", "fontWeight": 700, "color": "${text}"},
      "content": "OCT 28 · VERIFIED"
    }
  ]
}
```

## 4. News Brief Rules & Engine Traps

1. **FRAME 0 COLD OPEN**: The opening headline and dateline frame must be present at `t = 0s` (no fade-from-black on the cold open).
2. **LONGHAND BORDER VARIABLES**: Never write `"border": "2px solid ${border}"` (variable shorthand parsing trap). Always write `"borderWidth": "2px", "borderStyle": "solid", "borderColor": "${border}"`.
3. **MANDATORY SOURCE LINE**: Every chart, counter, or fact card must include a `SOURCE: …` footer line (`18–20px`, `${muted}`).
