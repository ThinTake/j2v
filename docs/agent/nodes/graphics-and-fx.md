# Graphics & Bespoke Vector Illustrations (`svg`, `shape`, `qrcode`, `lottie`, `particles`)

When an explainer, STEM lecture, news map, or architecture breakdown needs an attentive visual centerpiece, **do NOT draw empty CSS `div` boxes** — build a **multi-layered inline `svg` schematic or illustration** (10–25 vector primitives: `<defs><linearGradient>`, `<rect>`, `<circle>`, `<path>`, `<polygon>`, `<line stroke-dasharray='8 6'>`, and SVG text elements) and layer word-synced `callout` pointers or `svg` overlay layers on top!

## 1. Rich Multi-Element Inline `svg` Centerpiece Recipe

```json
{
  "tag": "svg",
  "id": "mechanism-diagram",
  "start": "0s",
  "duration": "until:voice@end + 0.5s",
  "style": {"width": "100%", "height": "520px", "objectFit": "contain"},
  "content": "<svg viewBox='0 0 900 500' xmlns='http://www.w3.org/2000/svg'><defs><linearGradient id='warmFlow' x1='0' y1='0' x2='1' y2='0'><stop offset='0%' stop-color='#D94E28'/><stop offset='100%' stop-color='#F59E0B'/></linearGradient><linearGradient id='coolReturn' x1='1' y1='0' x2='0' y2='0'><stop offset='0%' stop-color='#1E56A0'/><stop offset='100%' stop-color='#0EA5E9'/></linearGradient></defs><rect x='20' y='20' width='860' height='460' rx='20' fill='#FFFDF9' stroke='#D8CEBE' stroke-width='3'/><circle cx='190' cy='250' r='95' fill='#FEF3C7' stroke='#D94E28' stroke-width='5'/><circle cx='190' cy='250' r='52' fill='#D94E28'/><text x='190' y='257' text-anchor='middle' fill='#FFFFFF' font-family='Inter' font-size='22' font-weight='800'>SOLAR CORE</text><path d='M 285 200 C 390 120, 510 120, 615 200' fill='none' stroke='url(#warmFlow)' stroke-width='8' stroke-dasharray='14 8'/><polygon points='615,200 592,184 598,212' fill='#F59E0B'/><text x='450' y='130' text-anchor='middle' fill='#D94E28' font-family='Inter' font-size='20' font-weight='800'>565°C MOLTEN SALT INFLOW</text><rect x='615' y='155' width='190' height='190' rx='22' fill='#EFF6FF' stroke='#1E56A0' stroke-width='5'/><path d='M 660 270 Q 685 210 710 270 T 760 270' fill='none' stroke='#1E56A0' stroke-width='5'/><text x='710' y='225' text-anchor='middle' fill='#1E56A0' font-family='Inter' font-size='22' font-weight='800'>STEAM TURBINE</text><text x='710' y='318' text-anchor='middle' fill='#475569' font-family='Inter' font-size='18' font-weight='700'>24/7 GRID OUTPUT</text><path d='M 615 305 C 510 385, 390 385, 285 305' fill='none' stroke='url(#coolReturn)' stroke-width='6' stroke-dasharray='10 8'/><text x='450' y='405' text-anchor='middle' fill='#1E56A0' font-family='Inter' font-size='19' font-weight='700'>290°C COLD SALT RETURN</text></svg>"
}
```

**Preview before embedding:** call `preview_svg({ svg: "<svg…>", time: 1.5 })` (or `preview_svg({ svgPath: ".j2v/diagram.svg", time: 1.5 })`) to get a PNG Image block in one MCP turn at any SMIL timestamp (default `0.0`). CLI parity: `j2v svg-to-png .j2v/diagram.svg --time 1.5 -o .j2v/diagram.png --width 1200`. The preview uses the same native SVG vector painter and SMIL evaluator as the `<svg>` node, preserves transparency by default, and needs no project JSON or FFmpeg. Embed assets as data URIs; standalone previews ignore external file/URL image references.

## 2. Choosing SVG Animation: Declarative SMIL vs `SvgAnim` (`onFrame`) vs Rhai Rewrites

Pick the simplest mechanism that fits the motion:

- **Native Declarative SVG SMIL (Preferred for continuous intra-SVG vector motion & curves):** embed standard W3C SVG 1.0 SMIL elements (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>` with `<mpath>`) directly inside `content` or external `.svg` files (`attrs.src`). Best for orbits, bezier motion paths, rotating gears, pulsing opacity/colors, `stroke-dashoffset` loops, spline easing (`keyTimes`/`keySplines`), syncbase chains (`id.end+0.2s`), gradient `<stop>` sweeps, `<path d>` morphs, and `viewBox` pans. Paint/transform SMIL executes on **Tier 1 (`FastAnimated`)** with zero per-frame re-parsing; `<presenter>` and sub-targets (`#mySvg:#elemId`) track moving SMIL elements automatically. Control playback via paint-only `attrs`: `smil` (`false` freezes base), `speed`, `timeOffset`, or `time`/`seek`. Full demo: `examples/svg-smil-showcase.json`.
- **Param-Driven `SvgAnim` + `onFrame` (Preferred for speech-synced / audio-reactive diagram reveals):** keep ONE `svg` with each step wrapped in `<g id="step-N">` and drive paint-only attrs from `onFrame` — `step` (visible-group count), `progress` 0..1 (+ `reveal: "fade"`), `draw`/`drawIds` (stroke trace), `visibleIds` allowlist, `highlightIds` + `dimOpacity` (focus tours). Rhai emits numbers only, e.g. `#{ attrs: #{ step: 1 + floor(progress * 2.99), draw: progress } }`. Ideal when timing comes from `word.index` (`attrs.audioId`) or `audio.*`; **composes cleanly with SMIL** in the same SVG! Full catalog: `examples/svg-animations-demo.json` scenes 01–08, 11–12.
- **Layered DAG (`triggerBy` + `animationIn`):** stack 2–3 `svg` nodes with identical `viewBox='0 0 900 500'` inside a `position: "relative"` container (`position: "absolute", left: "0px", top: "0px", width: "100%", height: "100%"`), and trigger each `svg` layer (`vo@word:...`) when layers need J2V entrance presets (`popIn`/`slideInRight`).
- **Per-frame `src`/`content` Rhai Rewrites (Escape hatch only):** rewriting `<svg>` XML per frame from `onFrame` re-parses `usvg::Tree` on every distinct frame — only use it for algorithmic curves/meshes that cannot be expressed in SMIL or `SvgAnim`.

**Copy-pasteable Inline SMIL Example (`<animateTransform>` + `<animateMotion>`/`<mpath>` + `speed`):**
```json
{
  "tag": "svg",
  "id": "signal-orbit",
  "attrs": { "speed": 1.0 },
  "style": { "width": "420px", "height": "260px", "objectFit": "contain" },
  "content": "<svg viewBox='0 0 420 260' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'><defs><path id='packet-route' d='M 0 0 C 90 -90, 210 -90, 300 0'/></defs><rect x='8' y='8' width='404' height='244' rx='18' fill='${surface}' stroke='${border}' stroke-width='3'/><path d='M 60 175 C 150 85, 270 85, 360 175' fill='none' stroke='${accent}' stroke-width='4' stroke-dasharray='12 8'><animate attributeName='stroke-dashoffset' from='0' to='-40' dur='1.5s' repeatCount='indefinite'/></path><g><animateTransform attributeName='transform' type='rotate' from='0 60 175' to='360 60 175' dur='4s' repeatCount='indefinite'/><circle cx='60' cy='175' r='22' fill='none' stroke='${accent}' stroke-width='4' stroke-dasharray='14 10'/></g><g transform='translate(60, 175)'><g id='packet'><animateMotion dur='2.5s' repeatCount='indefinite' rotate='auto'><mpath xlink:href='#packet-route'/></animateMotion><polygon points='12,0 -8,-7 -4,0 -8,7' fill='${accent}'/></g></g></svg>"
}
```
> **Nesting tip:** Wrap an `<animateMotion>` element inside an outer `<g transform="translate(x, y)">` when anchoring its starting point so both J2V and web browsers keep the anchor offset outside `rotate="auto"`. Target moving elements with `#signal-orbit:#packet`.

## 2b. Copy-Pasteable Rhai + SVG Motion Recipes (All Genres)

Use these patterns whenever narration describes a **process, physical metaphor, active verbs, or high-frequency scale** (instead of summarizing it inside text cards):

**1. Sequential Step / Scanner Sweep (`highlightIds` cycling via `onFrame`):**
```json
{
  "tag": "svg",
  "id": "ops-stage",
  "start": "0s",
  "duration": "until:vo@end + 0.6s",
  "attrs": { "audioId": "vo", "dimOpacity": 0.35 },
  "onFrame": "let ids = [\"slot-0\", \"slot-1\", \"slot-2\", \"slot-3\", \"slot-4\"]; let idx = to_int(floor(t * 2.0)) % ids.len(); #{ attrs: #{ highlightIds: [ids[idx]] } }",
  "style": { "width": "100%", "height": "460px", "objectFit": "contain" },
  "content": "<svg viewBox='0 0 900 320' xmlns='http://www.w3.org/2000/svg'><g id='slot-0'><rect x='40' y='90' width='140' height='140' rx='16' fill='${surface}' stroke='${accent}' stroke-width='4'/></g><g id='slot-1'><rect x='210' y='90' width='140' height='140' rx='16' fill='${surface}' stroke='${accent}' stroke-width='4'/></g><g id='slot-2'><rect x='380' y='90' width='140' height='140' rx='16' fill='${surface}' stroke='${accent}' stroke-width='4'/></g><g id='slot-3'><rect x='550' y='90' width='140' height='140' rx='16' fill='${surface}' stroke='${accent}' stroke-width='4'/></g><g id='slot-4'><rect x='720' y='90' width='140' height='140' rx='16' fill='${surface}' stroke='${accent}' stroke-width='4'/></g></svg>"
}
```

**2. Physical Prop Lift / Pick Loop (e.g., checking sheets off a pile vs. pulling from an indexed folder):**
- Keep the base stack/folders in a static `<svg>` layer and animate the active sheet/item `<svg>` layer with paint-only `={{ ... }}` transform:
```json
{
  "tag": "svg",
  "id": "picked-sheet",
  "triggerBy": "vo@word:one",
  "duration": "until:vo@word:sorted",
  "style": {
    "position": "absolute", "left": "180px", "top": "360px", "width": "260px", "height": "180px",
    "transform": "={{ let p = (t * 0.9) % 1.0; `translate(${round(p * 180.0, 1)}px, ${round(-sin(p * 3.14159) * 90.0, 1)}px) rotate(${round(p * 12.0, 1)}deg)` }}",
    "opacity": "={{ let p = (t * 0.9) % 1.0; round(clamp(1.0 - (p - 0.75) * 4.0, 0.0, 1.0), 2) }}"
  },
  "content": "<svg viewBox='0 0 260 180' xmlns='http://www.w3.org/2000/svg'><rect x='10' y='10' width='240' height='160' rx='10' fill='${surface}' stroke='${accent}' stroke-width='4'/><line x1='36' y1='56' x2='210' y2='56' stroke='${muted}' stroke-width='5'/><line x1='36' y1='96' x2='170' y2='96' stroke='${muted}' stroke-width='5'/></svg>"
}
```

**3. High-Frequency Pulse / Throughput Hero (CPU cores, network buses, pipelines):**
- Wrap bus traces in `<g id="bus-traces">` and cores/nodes in `<g id="core-0">`..`<g id="core-3">`, then drive continuous stroke tracing + rapid core cycling via `onFrame`:
```json
"onFrame": "let c = to_int(floor(t * 8.0)) % 4; #{ attrs: #{ draw: (t * 1.5) % 1.0, drawIds: [\"bus-traces\"], highlightIds: [`core-${c}`], dimOpacity: 0.45 } }"
```

## 3. Other Graphics Nodes (`shape`, `qrcode`, `lottie`, `particles`)

```json
{"tag": "qrcode", "attrs": {"text": "https://thintake.in", "dotsType": "rounded", "dotsColor": "#1C1917", "backgroundColor": "#FFFDF9"}, "style": {"width": "260px", "height": "260px"}}
{"tag": "shape", "attrs": {"kind": "path", "d": "M10 80 Q 95 10 180 80 T 350 80", "fill": "transparent", "stroke": "#D94E28", "strokeWidth": 5}, "style": {"width": "360px", "height": "120px"}}
{"tag": "lottie", "attrs": {"src": "assets/check.json", "loop": false}, "style": {"width": "280px", "height": "280px"}}
{"tag": "particles", "attrs": {"preset": "confetti", "count": 80, "origin": [0.5, 0.4], "loop": false}, "style": {"width": "1920px", "height": "1080px"}}
```

## Critical Rules & Engine Gotchas

1. **SVG COLOR RULE**: Variable substitution (`${accent}`) **does** run inside inline `svg` `content` strings, and `currentColor` follows `style.color`. Use palette variables; literal hex only when the color must not follow the theme. For single glyphs/logos prefer `<icon>` (see `agent/nodes/icons`).
2. **STROKE WIDTH FLOOR (`≥ 3px`)**: Keep all SVG and `shape` strokes **≥ 3px** (`4px–8px` for primary flow/curve lines) so vectors stay razor-sharp after H.264/YUV420p encoding.
3. **MINIMUM COMPLEXITY FOR CENTERPIECE SVGs**: When `svg` serves as the scene's primary visual centerpiece, include at least **8–15 distinct vector shapes/paths/labels** (background plate, primary geometry, directional paths/curves, color-coded nodes, and embedded SVG text elements).
4. **PARTICLES RESTRAINT**: Never use `particles` in `news-brief`, `business-data`, or `stem-lecture`. Reserve for a single celebratory beat (`loop: false`) in launches or shorts.
