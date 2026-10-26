# Typography Nodes

Tags: `h1–h6, p, span, text, strong/b, em/i`. Inline in `content`: `<b> <i> <u> <s> <mark> <span color> <code> <kbd> <br/> <sub> <sup> <small>`.

```json
{"tag": "h1", "id": "hero", "start": "0.3s", "content": "Half-millisecond reads",
 "style": {"fontFamily": "Inter", "fontSize": "72px", "fontWeight": 800, "color": "#f8fafc", "textWrap": "balance"},
 "animationIn": {"preset": "fadeInUp", "duration": "0.6s"}}
{"tag": "p", "triggerBy": "hero@start + 0.2s", "duration": "until:voice@end",
 "content": "Press <kbd>GET</kbd> — <span color=\"#38bdf8\"><b>0.48ms</b></span> p99",
 "style": {"fontSize": "28px", "lineHeight": 1.5, "color": "#cbd5e1"}}
{"tag": "p", "attrs": {"typing": true, "caret": true}, "content": "Connecting..."}
```

Rules: hero 64–80px, body ≥28px, `fontVariantNumeric: tabular-nums` for numbers. Freeze text once readable (no drift).
