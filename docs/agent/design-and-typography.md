# Design & Typography

## Type Scale (% of Frame Height @1080p)

- Hero title: 4–9% H = 43–97px. Use 64–80px for launch titles.
- Section header: 3–4% H = 32–43px.
- Body floor: ≥2.6% H = ≥28px. Nothing smaller survives mobile + compression.
- Code/mono: 22–26px with `lineHeight` 1.5.
- Max 6 words per hero line. Max 10–12 words per explainer line. Use `textWrap: balance` on headings.

## Safe Zones

- Action-safe 90%: keep all containers inside 96px margin @1080p.
- Title-safe 80%: keep all readable text inside 192px margin @1080p.
- Test at 360px wide: `j2v frame -w 360`. If body unreadable, bump 4px.

## Palettes (copy-paste)

- Dark slate: bg `#0b0f19`, surface `#1e293b`, text `#f8fafc`, muted `#94a3b8`, accent `#38bdf8`.
- Editorial paper: bg `#fafaf9`, text `#0c0a09`, accent `#dc2626`, muted `#78716c`.
- Terminal: bg `#090d16`, green `#4ade80`, amber `#facc15`, border `1px solid rgba(255,255,255,0.12)`.

One accent per shot. Accent on payoff word only.

## Banding Rules (compressed video)

- Prefer solid backgrounds over large gradients. Subtle gradients OK if feathered low + grain/pattern overlay.
- Thin 1px borders (`rgba(255,255,255,0.12)`) + `boxShadow: 0 24px 48px rgba(0,0,0,0.4)` read as premium without banding.
- Avoid pure `#000` + neon glow — compression crushes it. Use `#0b0f19` + `backdropFilter: blur(24px)`.
- Patterns (`pattern:grid`, `pattern:blueprint`, `pattern:dots`) break banding cheaply.
