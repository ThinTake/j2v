# Typography Nodes (`h1`–`h6`, `p`, `span`, `text`)

Tags: `h1–h6, p, span, text, strong/b, em/i`. Inline rich markup in `content`: `<b> <i> <u> <s> <mark> <span color="#38bdf8"> <code> <kbd> <br/> <sub> <sup> <small>`.

```json
{
  "tag": "h1",
  "id": "hero-title",
  "start": "0s",
  "content": "Native Rust Video.<br/><span color=\"#38bdf8\">Zero Browser Locks.</span>",
  "style": {
    "fontFamily": "Inter",
    "fontSize": "76px",
    "fontWeight": 800,
    "lineHeight": 1.02,
    "letterSpacing": "-2px",
    "color": "#f8fafc",
    "textWrap": "balance"
  },
  "animationIn": {"preset": "fadeInUp", "duration": "0.55s", "easing": "cubic-bezier(0.16, 1, 0.3, 1)", "distance": 28}
}
```

```json
{
  "tag": "p",
  "triggerBy": "hero-title@start + 0.12s",
  "duration": "until:voice@end",
  "content": "Stream planar YUV420p frames straight from Google Skia to FFmpeg at <b>159 FPS</b>.",
  "style": {"fontSize": "30px", "lineHeight": 1.45, "color": "#94a3b8", "maxWidth": "760px"}
}
```

## Critical Typography Rules

1. **THE 2-LINE HEADLINE LIMIT**: Keep `h1`/`h2` titles to **≤ 2 lines** (≤ 36 chars at 1080p, ≤ 24 chars at 9:16). Use `<br/>` for intentional phrase breaks and `"textWrap": "balance"`.
2. **TIGHT DISPLAY TRACKING**: Set `"letterSpacing": "-1.5px"` to `"-3px"` and `"lineHeight": 0.96` to `1.05` on display titles (`≥ 56px`). Loose default tracking looks weak at display scale.
3. **BODY FLOOR & MEASURE**: Body copy must be **≥ 28px** (`22–26px` inside cards/tables) with `maxWidth: "680px–820px"` so lines never stretch across the entire 1920px canvas.
4. **SPACING BETWEEN SPANS**: When placing multiple `<span>` or `<text>` children inside a flex row, always set `"gap": "10px"` or `"12px"` on the parent so adjacent words never collide.
