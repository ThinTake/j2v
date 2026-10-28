# Design, Typography, Palettes & Backgrounds

## 1. Typography Scale & The 2-Line Invariant

Every headline must fit on **at most 2 lines**. Viewers cannot pause to decipher 4-line wrapped titles.

| Level | 1920×1080 (16:9) | 1080×1920 (9:16) | Line Height | Letter Spacing | Character / Word Budget |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Monument / Stat Hero** | `110px – 168px` | `84px – 128px` | `0.88 – 0.94` | `-3px` to `-6px` | 1–3 words or KPI (`240 FPS`, `13.2×`) |
| **Display Hero Title** | `68px – 96px` | `56px – 76px` | `0.96 – 1.05` | `-1.5px` to `-3px` | Max 6 words/line, **≤ 36 chars total** (≤24 @9:16) |
| **Section Header** | `48px – 60px` | `40px – 48px` | `1.08 – 1.15` | `-1px` to `-1.5px` | Max 8 words, single clear thought |
| **Narrative Lead / Subhead** | `28px – 34px` | `26px – 30px` | `1.35 – 1.45` | `0px` | Max measure `680px–820px` (45–60 chars/line) |
| **Card Body / Table Cell** | `22px – 26px` | `22px – 24px` | `1.45` | `0px` | Floor for data rows, bullets, descriptions |
| **Code / Terminal Mono** | `20px – 24px` | `18px – 22px` | `1.50` | `0px` | Never leave at 14–15px default |
| **Kicker / Micro Label** | `15px – 18px` | `15px – 16px` | `1.20` | `+1.5px` to `+2.5px` | Uppercase, `fontWeight: 700`, max 3–4 words |

- **Max 3 distinct font sizes per scene**: Extreme scale contrast (e.g., `76px` title + `28px` lead + `16px` kicker) looks authoritative; 6 intermediate sizes (`42, 36, 30, 26, 22, 18px`) looks like AI slop.
- **Tabular Numbers**: Always set `"fontVariantNumeric": "tabular-nums"` on `<counter>`, KPI numbers, timers, and benchmark columns so digits never jiggle horizontally.
- **Font Pairings**:
  - *Precision Tech / DevTools*: `Inter` or `Switzer` (800 display / 400 body) + `JetBrains Mono` (code/terminal only).
  - *Modern Product / Launch*: `Satoshi` or `Outfit` (900 display / 500 body).
  - *Editorial / Deep Explainer*: `Playfair Display` or `Fraunces` (700 display) + `Inter` (400 body).
  - *High-Energy Short / Poster*: `Cabinet Grotesk` or `Anton` + `Inter`.

## 2. Safe Zones & Viewport Envelopes

- **Landscape `1920x1080` (16:9)**:
  - Outer root container padding: `"padding": "80px 120px"` (`boxSizing: "border-box"`).
  - Usable stage: `1680px × 920px`. Fill **68%–82%** of this height (`~640px–780px` of active vertical structure).
- **Vertical Short `1080x1920` (9:16 Platform-Safe Cage)**:
  - TikTok, Reels, and Shorts cover the top `160px`, the bottom `320px`, and the bottom-right icon rail (`x > 960px, y > 1100px`).
  - Outer root container padding: `"padding": "180px 64px 340px 64px"` (`boxSizing: "border-box"`).
  - Vertical zones:
    1. **Top Hook / Progress Bar** (`y = 180..360px`): Segmented progress + bold hook header.
    2. **Center Hero Stage** (`y = 380..1280px`): Primary stat card, diagram, or visual proof (`45–55%` of total frame height).
    3. **Bottom Karaoke Captions** (`y = 1300..1480px`): High-contrast word-highlight captions.
    4. **Danger Zone** (`y > 1500px`): Keep 100% empty.

## 3. Curated Palette Library & Semantic Color Rules

Pick one primary palette family per video, plus an optional high-contrast **Chapter Accent Scene** for act breaks or the final payoff. Use root `"variables"` (`${bg}`, `${surface}`, `${text}`, `${muted}`, `${accent}`) for consistency.

### Palette 1: Obsidian & Electric Cyan (DevTools, Infra, AI Systems)
```json
"variables": {
  "bg": "#090D16", "surface": "#131C2E", "surfaceAlt": "#1B263B",
  "text": "#F8FAFC", "muted": "#94A3B8", "accent": "#38BDF8",
  "accent2": "#818CF8", "border": "#23304A"
}
```

### Palette 2: Clean Executive Slate (Business, SaaS, KPIs, News)
```json
"variables": {
  "bg": "#F1F5F9", "surface": "#FFFFFF", "surfaceAlt": "#E2E8F0",
  "text": "#0F172A", "muted": "#64748B", "accent": "#2563EB",
  "accent2": "#0EA5E9", "border": "#CBD5E1"
}
```

### Palette 3: Warm Editorial Paper (Explainers, Essays, Product Stories)
```json
"variables": {
  "bg": "#F6F1E7", "surface": "#FFFFFF", "surfaceAlt": "#EDE5D5",
  "text": "#1C1917", "muted": "#78716C", "accent": "#C2410C",
  "accent2": "#1D4ED8", "border": "#E2D9C5"
}
```

### Palette 4: Technical Blueprint (Architecture, Networking, Protocols)
```json
"variables": {
  "bg": "#152C6B", "surface": "#1E3A8A", "surfaceAlt": "#2746A5",
  "text": "#FFFFFF", "muted": "#BFDBFE", "accent": "#7DD3FC",
  "accent2": "#FDE68A", "border": "#3B82F6"
}
```

### Palette 5: University Chalkboard (STEM, Math, Physics, Algorithms)
```json
"variables": {
  "bg": "#183029", "surface": "#224239", "surfaceAlt": "#2C5449",
  "text": "#FBF7EC", "muted": "#A8C3B9", "accent": "#FBBF24",
  "accent2": "#7DD3FC", "border": "#3A6357"
}
```

### Palette 6: Cyber Emerald & Graphite (High-Speed Benchmarks, FinTech)
```json
"variables": {
  "bg": "#07120F", "surface": "#0F221C", "surfaceAlt": "#163028",
  "text": "#ECFDF5", "muted": "#86EFAC", "accent": "#10B981",
  "accent2": "#38BDF8", "border": "#1E3F35"
}
```

### Palette 7: Bold Poster Chapter (Act Breaks, Hook Opens, Final CTA)
```json
"variables": {
  "bg": "#C85228", "surface": "#1A0A02", "surfaceAlt": "#261005",
  "text": "#FFFFFF", "muted": "#F3EDE8", "accent": "#FDE047",
  "accent2": "#FFFFFF", "border": "#3D1908"
}
```

### Semantic Color Invariants
1. **Status Hues Are Never Card Backgrounds**: Good `#16A34A` (`#22C55E` on dark), Warning `#D97706` (`#F59E0B`), and Bad `#DC2626` (`#EF4444`) are strictly for delta pills, status dots, trend arrows, or a `2px` border tint on a pain-point card — never fill an entire card with bright red or green.
2. **Chart Series Hierarchy**: Series 1 (primary subject) = `${accent}`, Series 2 (comparison) = `${accent2}`, Series 3+ (baselines/competitors) = `${muted}` (`#475569` or `#64748B`). This makes the winning bar/line pop immediately without rainbow clutter.
3. **Banned Slop Combo**: Never combine yellow-cream ground (`#FDFBF7`) with generic purple/indigo neon glows or unstyled 1px grey wireframes.

## 4. Engaging Background Systems (Zero Dead Voids, Zero Banding)

Never leave a scene as a flat monochrome box, and never copy the exact same background layer across every scene. Use one of these 4 broadcast-safe background systems:

### System A: Layered Spotlight + Structural Grid (Hero & Tech Scenes)
Combine a solid base ground, an off-center radial luminance glow positioned behind the focal subject (`cx: 65%, cy: 50%`), and a subtle grid or dot overlay (`opacity: 0.22`). The pattern dithers the gradient so it never bands in H.264/YUV420p:

```json
[
  {
    "tag": "div",
    "id": "bg-spotlight",
    "style": {
      "position": "absolute", "left": "0px", "top": "0px", "width": "100%", "height": "100%",
      "backgroundImage": "radial-gradient(circle at 68% 52%, rgba(56, 189, 248, 0.16) 0%, rgba(9, 13, 22, 0.0) 65%)"
    }
  },
  {
    "tag": "div",
    "id": "bg-grid",
    "style": {
      "position": "absolute", "left": "0px", "top": "0px", "width": "100%", "height": "100%",
      "backgroundImage": "pattern:grid", "opacity": 0.24
    }
  }
]
```

### System B: Dual-Tone Split Stage (Dialectic, Before/After, Code + Explain)
Divide the 1920×1080 canvas into two full-bleed tonal zones (e.g., left `820px` on `#090D16` for the narrative claim; right `1100px` on `#131C2E` for the live code/chart/UI proof). The full-height color step creates instant architectural structure without needing card borders.

### System C: Color-Chapter Shift (Hook, Act Break, or Final Payoff)
Step the scene `background` to a bold contrasting field (e.g., from dark slate `#090D16` in middle scenes to deep blueprint `#152C6B`, warm bone `#F6F1E7`, or electric cobalt/ochre poster ground on the closing payoff).

### System D: Media Plate + Directional Neutral Scrim
When placing text over an `<img/>` or `<video/>` backdrop, layer a directional dark scrim (`linear-gradient(180deg, rgba(9,13,22,0.85) 0%, rgba(9,13,22,0.25) 50%, rgba(9,13,22,0.95) 100%)`) so typography maintains ≥7:1 contrast.
