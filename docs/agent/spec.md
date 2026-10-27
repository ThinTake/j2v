# Director SPEC: Adjectives to Numbers

Turn every aesthetic adjective into an explicit number before writing JSON. No SPEC = no JSON.

## SPEC Template (copy, fill, get approval)

```
LOOK: bg #0b0f19 solid (0% banding risk), surface #1e293b, text #f8fafc, accent #38bdf8 (1 hero word max), muted #94a3b8
TYPE: Display Inter 700 at 72px (6.6% H), Body Inter 400 at 28px (2.6% H), Mono JetBrains Mono 24px
LAYOUT: 96px action-safe margin, 192px title-safe margin, padding 32px, gap 20px, radius 16px
MOTION: in easeOutCubic 0.6s, out easeIn 0.35s, stagger 60ms words / 50ms grid, damping 0.78
SOUND: voice 1.0, music bed 0.18 loop, SFX pop 0.9 on impacts
BANNED CHECK: no orbs, no drift-while-read, no triple cards, no mono-fade, no corner logo
```

## Rules

- Say `LOOK: canvas #0b0f19, accent #38bdf8 on 1 word` — never "modern premium dark".
- One accent color per shot. Accent only on the payoff word, KPI value, or active UI state.
- Prefer solid dark backgrounds over gradients. Gradients band in compressed video — if used, keep subtle + add a `backdropFilter: blur` surface.
- Display font 4–9% of H (43–97px @1080p). Body floor 28px. Mono for code 22–26px.
- Exits 40–50% shorter than entrances. Damping `0.7–0.85` premium, `0.4–0.6` playful. Never spring opacity/color.
- Reading hold: `0.5s + 0.3s per word`. Final title holds ≥2.0s.
- Every scene needs a texture: `pattern:grid`, `pattern:blueprint`, 1px border card, or vignette. Never bare solid + centered text alone.
- Chart/demo scenes: title + visual must co-exist. Trigger visual ≤0.5s after title. No ≥2s empty beats.

## BANNED by Default

1. **Dark void + floating neon orbs.** No black canvas with random glow dots. Give the void a job: grid pattern, blueprint, vignette + grain, or editorial paper.
2. **Drift-while-reading.** Once text is legible, freeze it. No slow scale/translate under the reader.
3. **Triple rounded-card row.** Never 3 identical cards with identical slide-ups. Vary: 1 hero + 2 support, table, terminal, or editorial split.
4. **Monotonous motion.** Never `fadeInUp` on everything. Mix: `pop` for KPI, typing for code, slide for context, zoom for reveal.
5. **Docked corner logo.** No tiny static logo bug unless it is part of an `overlays:` HUD with progress bar or speaker badge.
6. **Web-only CSS.** No `@keyframes`, `transition: all`, `animation:`. J2V ignores them — use `animationIn`/`animationOut`/`animations[]`.

Fix: replace banned patterns with a medium — editorial grid, technical doc, terminal, blueprint, crisp dark-modern with 1px borders.
