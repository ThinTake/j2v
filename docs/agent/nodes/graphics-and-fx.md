# Graphics & FX (`qrcode`, `svg`, `shape`, `lottie`, `particles`)

```json
{"tag": "qrcode", "attrs": {"text": "https://j2v.dev", "dotsType": "rounded", "dotsColor": "#38bdf8", "backgroundColor": "#131c2e"}, "style": {"width": "280px", "height": "280px"}}
{"tag": "svg", "attrs": {"src": "assets/diagram.svg"}, "style": {"width": "640px", "height": "420px", "objectFit": "contain"}}
{"tag": "shape", "attrs": {"kind": "rect", "fill": "#131c2e", "stroke": "#38bdf8", "strokeWidth": 3}, "style": {"width": "280px", "height": "140px"}}
{"tag": "lottie", "attrs": {"src": "assets/check.json", "loop": false}, "style": {"width": "320px", "height": "320px"}}
{"tag": "particles", "attrs": {"preset": "confetti", "count": 90, "origin": [0.5, 0.4], "loop": false}, "style": {"width": "1920px", "height": "1080px"}}
```

## Critical Rules & Engine Gotchas

1. **INLINE `<svg>` LITERAL HEX RULE**: J2V variable substitution (`${accent}`) does **NOT** expand inside inline `<svg>` `content` strings! Writing `stroke="${accent}"` inside SVG markup fails color parsing and renders invisible lines. Always write literal hex codes (`stroke="#38bdf8"`, `fill="#131c2e"`) inside inline SVG strings.
2. **VECTOR STROKE FLOOR**: Keep SVG and `<shape>` stroke widths **≥ 3px** at 1080p so lines never shimmer or vanish under H.264/YUV420p video compression.
3. **QR CODE SCANNABILITY**: Keep `<qrcode>` at least `240px × 240px` with high contrast between `dotsColor` and `backgroundColor`, and hold on screen for `≥ 3.0s`.
4. **PARTICLES RESTRAINT**: Use `<particles>` at most once on a celebratory payoff beat (`loop: false`) — never as ambient floating neon orbs across scenes.
