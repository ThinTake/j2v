# Cinematic Cover-Reveal Animations

Four runnable demos for effects beyond basic slides and fades: a paint drop that
falls and expands to fullscreen, and a heading bar that breaks out to cover the
scene (plus both effects as one-line scene transitions).

| Demo | Effect | How it works |
| :--- | :--- | :--- |
| `01-ink-drop-cover.json` | In-scene ink-drop cover | Circle mounts with `animationIn: dropIn` (gravity fall + squash), then an `animations[]` keyframe scales it `1 → 16` to fullscreen; cover title mounts on top with `popIn`. |
| `02-heading-block-expand.json` | In-scene block expand | Overlay seeded at the heading bar's box animates `width: 0 → 1920px` (sweep), then `top/height → 0/1080px` (expand); chapter title mounts on the cover. |
| `03-ink-drop-transition.json` | `inkDrop` cut | `{"preset": "inkDrop", "duration": "0.9s", "color": "#C8102E"}` — drop falls, lands, expands revealing the next scene. Omit `color` for a clean incoming-scene bubble. |
| `04-block-reveal-transition.json` | `blockReveal` cut | `{"preset": "blockReveal", "duration": "0.9s", "color": "#FF4F00"}` — band sweeps in, expands to a fullscreen hold, slides off. Defaults to `#111111`. |
| `05-text-wipe-reveal.json` | `clipPath` headline wipe | `inset()` edge wipe keyed by word/speech beats; `circle()` card bloom. Paint-only, no layout reflow. |
| `06-bar-reveals-text.json` | Bar-reveals-text combo | Band sweeps while the headline wipes in behind it (`inset` keyframe), then expands to fullscreen; cover title mounts with `wipeInUp`. |
| `07-wipe-preset-showcase.json` | Wipe/circle presets | One-line `wipeInLeft`, `wipeInUp` + `circleOut` exit, `circleIn` mounts. No keyframes. |

## When to use which

- **Transition cuts** (`03`, `04`): fast chapter changes. One line, no extra nodes.
  Both are choreographed on raw cut progress (fixed beats), so `easing` is
  ignored — keep the duration `0.7s–1.0s`.
- **In-scene recipes** (`01`, `02`): the cover must hold a title, brand color, or
  sync to `@word:` narration beats. Swap the fixed `start` times for
  `"triggerBy": "vo@word:<token>"` to lock the fall/sweep to speech.

## Run

```powershell
$j2v = "C:\rust\target\debug\j2v.exe"
& $j2v validate examples/animations/01-ink-drop-cover.json --json
& $j2v strip examples/animations/01-ink-drop-cover.json -n 6 -c 3 -o .j2v/anim-01-strip.png
& $j2v frame examples/animations/01-ink-drop-cover.json -t "ink-cover@75%" -o .j2v/anim-01-settled.png
```

## Tips

- Growing in-scene discs/bands leave the viewport mid-animation: set
  `"allowOverflow": true` so `validate` stays warning-free.
- Center overlay titles with an explicit flex column
  (`display: flex, flexDirection: column, alignItems: center`) — `textAlign`
  alone only centers text inside a full-width text box.
- Keep file content ASCII in JSON examples; write `·` as `\u00b7` if needed.
