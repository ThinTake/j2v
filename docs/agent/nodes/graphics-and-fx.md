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

**Preview before embedding:** call `preview_svg({ svg: "<svg…>" })` (or `preview_svg({ svgPath: ".j2v/diagram.svg" })`) to get a PNG Image block in one MCP turn. CLI parity: `j2v svg-to-png .j2v/diagram.svg -o .j2v/diagram.png --width 1200`. The preview uses the same native SVG vector painter as the node, preserves transparency by default, and needs no project JSON or FFmpeg. Embed assets as data URIs; standalone previews ignore external file/URL image references.

## 2. Param-Driven `svg` Builds (Preferred) + Layered Choreography (When Entrances Differ)

**Default — param-driven single node (no layer splitting):** keep ONE `svg` with each step wrapped in `<g id="step-N">` and drive paint-only attrs from `onFrame` — `step` (visible-group count), `progress` 0..1 (+ `reveal: "fade"`), `draw`/`drawIds` (stroke trace), `visibleIds` allowlist, `highlightIds` + `dimOpacity` (focus tours). Rhai emits numbers only, e.g. `#{ attrs: #{ step: 1 + floor(progress * 2.99), draw: progress } }` or `#{ attrs: #{ visibleIds: ids, draw: progress } }`. Single parse, zero re-layout, word-sync via `word.index` (`attrs.audioId` on the narrator). Full catalog: `examples/svg-animations-demo.json` scenes 01–08, 11–12 (steps, draw-on, highlight, narration-track sync, map route marker).

**Layered alternative — when beats need distinct entrances:** stack 2–3 `svg` nodes with identical `viewBox='0 0 900 500'` inside a `position: "relative"` container (`position: "absolute", left: "0px", top: "0px", width: "100%", height: "100%"`), and trigger or `animations[]`-ignite each `svg` layer (e.g., Layer 1 base geometry at `0s`, Layer 2 active force/flow vectors on `vo@word:flow`, Layer 3 highlight annotations on `vo@word:peak`). Use for per-layer `popIn`/`slideInRight`; use params for smooth draws/fades/highlights.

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
