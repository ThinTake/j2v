# Graphics & FX

```json
{"tag": "qrcode", "attrs": {"text": "https://apexkv.dev", "dotsType": "rounded", "dotsColor": "#38bdf8"}, "style": {"width": "320px", "height": "320px"}}
{"tag": "svg", "attrs": {"src": "assets/diagram.svg"}, "style": {"width": "600px", "height": "400px", "objectFit": "contain"}}
{"tag": "shape", "attrs": {"kind": "rect", "fill": "#1e293b", "stroke": "#38bdf8", "strokeWidth": 2}, "style": {"width": "240px", "height": "120px"}}
{"tag": "lottie", "attrs": {"src": "assets/check.json", "loop": false}, "style": {"width": "400px", "height": "400px"}}
{"tag": "particles", "attrs": {"preset": "confetti", "count": 120, "origin": [0.5, 0.4], "loop": false}, "style": {"width": "1920px", "height": "1080px"}}
```

- `qrcode`: `text/value/content*`, `errorCorrection(L|M|Q|H)` — auto-elevates to `"H"` when `logo` is set; `dotsType(square|rounded|dots|extra-rounded|classy|classy-rounded)`, `cornersSquareType/cornersDotType(square|rounded|dots|extra-rounded)`, `dotsColor/cornersColor/backgroundColor`, `margin`, `logo/logoSize/logoMargin`.
- `svg`: `src|content*` (inline `<svg…>`).
- `shape kind`: `rect|circle|ellipse|line|path` (+`d` for path).
- `lottie`: `src|content*`, `speed/loop`.
- `particles preset`: `confetti|sparkles|snow|embers|bubbles` — one payoff burst only, never ambient background orbs.
