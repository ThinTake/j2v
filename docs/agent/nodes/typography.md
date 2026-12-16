# Typography Nodes (`h1`–`h6`, `p`, `span`, `text`)

Tags: `h1–h6, p, span, text, strong/b, em/i`. Inline rich markup in `content`: `<b> <i> <u> <s> <mark> <span color="#D94E28"> <code> <kbd> <br/> <sub> <sup> <small>`.

Semantic inline **node tags** (UA defaults applied, flow in one shared IFC paragraph inside `p`/`div` children): `a` (link color + underline), `abbr` (dotted underline with `attrs.title`), `bdi`, `bdo` (`attrs.dir`), `br` (hard break; standalone = one empty line), `cite`/`dfn`/`var` (italic), `code`/`kbd`/`samp` (monospace), `data` (`attrs.value`), `del` (strikethrough), `ins` (underline), `mark` (yellow highlight), `q` (auto quotes), `s` (strikethrough), `small` (`0.833em`), `sub`/`sup` (shifted placeholders), `time` (`attrs.datetime`), `u` (underline), `wbr` (soft-break opportunity). Block text twins: `address` (italic block), `pre` (monospace, whitespace preserved). Prefer these tags over hand-set `fontWeight`/`textDecoration` styles; author styles still win.

```json
{
  "tag": "h1",
  "id": "hero-title",
  "start": "0s",
  "content": "Gravity Is the Grid's<br/><span color=\"#D94E28\">Biggest Battery.</span>",
  "style": {
    "fontFamily": "Playfair Display",
    "fontSize": "76px",
    "fontWeight": 800,
    "lineHeight": 1.02,
    "letterSpacing": "-2px",
    "color": "${text}",
    "textWrap": "balance"
  },
  "animationIn": {"preset": "fadeInUp", "duration": "0.55s", "easing": "cubic-bezier(0.16, 1, 0.3, 1)", "distance": 28}
}
```

```json
{
  "tag": "p",
  "triggerBy": "hero-title@start + 0.12s",
  "duration": "until:voice@end + 0.5s",
  "content": "Two alpine reservoirs store <b>90% of global grid energy</b> without a single gram of lithium.",
  "style": {"fontSize": "30px", "lineHeight": 1.45, "color": "${muted}", "maxWidth": "760px"}
}
```

## Critical Typography Rules

1. **THE 2-LINE HEADLINE LIMIT**: Keep `h1`/`h2` titles to **≤ 2 lines** (≤ 36 chars at 1080p, ≤ 24 chars at 9:16). Use `<br/>` for intentional phrase breaks and `"textWrap": "balance"`.
2. **GENRE-MATCHED DISPLAY FONTS**: Pair serif display (`Playfair Display`, `Merriweather`, `Fraunces`) with `Inter` for `explainer`, `news-brief`, `business-data`, `stem-lecture`, and `recap-digest`; pair geometric display (`Outfit`, `Plus Jakarta Sans`) with `Inter` for `promo-launch` and `vertical-short`.
3. **TIGHT DISPLAY TRACKING**: Set `"letterSpacing": "-1.5px"` to `"-3px"` and `"lineHeight": 0.96` to `1.05` on display titles (`≥ 56px`).
4. **BODY FLOOR & MEASURE**: Body copy must be **≥ 28px** (`22–26px` inside cards/tables) with `maxWidth: "680px–820px"`.
5. **SPACING BETWEEN SPANS**: When placing multiple `span` or `text` children inside a flex row, always set `"gap": "10px"` or `"12px"` on the parent so adjacent words never collide.
