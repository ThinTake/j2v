# Motion Recipes

## Asymmetric Easings

- Entrances land soft: `easeOut` / `easeOutCubic` / `cubic-bezier(0.16,1,0.3,1)`, 0.5–0.8s.
- Exits leave fast: `easeIn`, 40–50% shorter (0.3–0.4s).
- Never spring opacity or color. Springs for scale/translate only: premium damping `0.7–0.85`, playful `0.4–0.6`.

```json
{"animationIn": {"preset": "fadeInUp", "duration": "0.6s", "easing": "easeOutCubic", "distance": 40}},
{"animationOut": {"preset": "fadeOut", "duration": "0.35s", "easing": "easeIn"}}
```

## Stagger Math

- Words: 60–120ms apart. Grid items: 40–80ms. Letters: 1 frame (~33ms).
- Sequence via `delay` or chained `triggerBy: "prev@end - 0.2s"` for 30–50% overlap.

## Preset Mix (don't repeat one)

- Hero: `fadeInUp` / `scaleIn` / `popIn`.
- Proof/KPI: `popIn`, animated `counter`.
- Code: `typing` with `speed: 30`, `caret: true`.
- Context: `slideInLeft` / `fadeIn`.
- Exit: `fadeOut` / `slideOutRight` / `scaleOut`.

## Transition Picker (0.5–0.8s)

- Forward momentum: `slideLeft`. Return: `slideRight`. Energy up: `slideUp`.
- Clean neutral: `fade` / `dissolve`. Act break/outro: `fadeToBlack`.
- Branded punch: `diagonalWipe` (`angle: 45`, `feather: 0.2`), `wipeRight`.
- Tech/hacker: `glitch` (`intensity: 0.7`, `count: 24`). Docs: `pageTurn`. Lists: `blinds` (`count: 8`).
- One transition family per video. Never a different preset per cut.

Full catalog: see `animation-and-transitions.md`.
