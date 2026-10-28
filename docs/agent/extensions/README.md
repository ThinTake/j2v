# Video-Type Extensions Catalog

In Step 1 of `j2v-video-author`, classify the video into one of these 8 archetypes and load its extension guide via `get_doc("agent/extensions/<name>")` (CLI: `j2v docs show agent/extensions/<name>`) or read `extensions/<name>.md` directly.

| Extension ID | Video Types Covered | Aspect Ratio & Cadence | Default Palette & Layout Architecture |
| :--- | :--- | :--- | :--- |
| `agent/extensions/promo-launch` | Product launch, SaaS tour, feature promo, UI clickthrough | `1920x1080` · ~135 WPM (`pace: 1.05`) | Brand-First or Obsidian + Color Chapter · 60/40 Split + OS Chrome Shell + Monument Payoff |
| `agent/extensions/explainer` | Conceptual explainer, how-it-works, architecture breakdown | `1920x1080` · ~130 WPM (`pace: 1.00`) | Warm Paper (`#F6F1E7`) or Blueprint (`#152C6B`) · 3-Tier Stage with progressive $A \to B \to C$ flow |
| `agent/extensions/coding-tutorial` | Code walkthrough, CLI/devtool guide, API tutorial | `1920x1080` · ~125 WPM (`pace: 0.95`) | Obsidian Midnight (`#090D16`) · Persistent 50/50 Code Split or Pinned Terminal + Output Dock |
| `agent/extensions/business-data` | KPI dashboard, benchmark report, sales funnel, board update | `1920x1080` · ~135 WPM (`pace: 1.00`) | Clean Executive (`#F1F5F9`) or Precision Slate · 3-Col KPI Grid + 3-Tier Chart/Table Command Center |
| `agent/extensions/vertical-short` | TikTok, YouTube Short, Instagram Reel, 9:16 social clip | `1080x1920` · ~150 WPM (`pace: 1.20`) | High-Contrast Midnight or Bold Poster · Platform-Safe Cage ($y \in [180..1480\text{px}]$) + Karaoke Captions |
| `agent/extensions/stem-lecture` | Math, physics, algorithms, engineering, worked formulas | `1920x1080` · ~120 WPM (`pace: 0.90`) | University Chalk (`#183029`) or Blueprint · 2/3 Vector Diagram Stage + `<math>` Formula Bar + Gloss |
| `agent/extensions/news-brief` | Breaking news, anchor brief, policy/market report | `1920x1080` / `1080x1350` · ~135 WPM | Clean Broadcast + Urgent Red (`#B91C1C`) · Inverted Pyramid + Sourced Fact Cards + Lower Thirds |
| `agent/extensions/recap-digest` | Top-N countdown, week-in-review, changelog roundup | `1920x1080` / `1080x1080` · ~140 WPM | Clean or Midnight (1 palette across all items) · Top Segmented Progress Rail + Locked Item Grid |
