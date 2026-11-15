# Extension: 9:16 Vertical Short, Reel & TikTok (`vertical-short`)

Use for YouTube Shorts, TikToks, Instagram Reels, and punchy mobile social clips (`1080x1920`, 30 FPS, 15–45s).

## 1. High-Contrast Kinetic Poster Identity (Zero Blue/Purple Grid!)

1. **POSTER PALETTES (No `#090d16` Blue Grid!)**:
   - **Palette A — Acid Lime & Carbon Poster**:
     `bg: "#111113"`, `surface: "#1C1C20"`, `surfaceAlt: "#27272C"`, `text: "#FAFAFA"`, `muted: "#A1A1AA"`, `accent: "#BEF264"`, `accent2: "#FF5A36"`, `border: "#3F3F46"`.
   - **Palette B — Electric Coral & Warm Cream Poster**:
     `bg: "#FAF6F0"`, `surface: "#FFFFFF"`, `surfaceAlt: "#EFE8D8"`, `text: "#141413"`, `muted: "#57534E"`, `accent: "#FF4D2D"`, `accent2: "#111113"`, `border: "#141413"`.
2. **MANDATORY ZONE-2 VISUAL CENTERPIECE (`y = 440..1260px`)**:
   - Never fill Zone 2 with a paragraph of text (Zone 3 karaoke `captions` already displays the spoken words!).
   - Zone 2 (`height: "700px"`) Example: hold a giant visual focal point (~650px+) — one big idea beats tiny grids:
     - A real verified `img` photograph with `camera` Ken Burns zoom (`1.0 → 1.08`) + bold overlay badge, OR
     - A bespoke multi-element `svg` visual illustration / diagram + `120px` `counter`, OR
     - An animated `compare` vertical/horizontal split wipe, OR
     - A bold `chart` (`donut`, `bar`) with `@word:` callouts.

## 2. The 9:16 Platform-Safe Cage Blueprint (`y = 180..1480px`)

```json
{
  "tag": "div",
  "id": "short-poster-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "180px 64px 360px 64px",
    "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "div",
      "id": "zone-1-top-hook",
      "style": {"display": "flex", "flexDirection": "column", "gap": "16px"},
      "children": [
        {
          "tag": "div",
          "style": {"alignSelf": "flex-start", "whiteSpace": "nowrap", "flexShrink": 0, "padding": "8px 20px", "backgroundColor": "#BEF264", "borderRadius": "6px", "fontSize": "18px", "fontWeight": 900, "letterSpacing": "1.5px", "color": "#111113"},
          "content": "SYSTEMS FACT #01"
        },
        {"tag": "h1", "style": {"fontFamily": "Outfit", "fontSize": "74px", "fontWeight": 900, "lineHeight": 0.96, "letterSpacing": "-2px", "color": "#FAFAFA", "textWrap": "balance"}, "content": "Why Browsers Choke on Video."}
      ]
    },
    {
      "tag": "div",
      "id": "zone-2-visual-centerpiece",
      "style": {
        "width": "100%", "height": "700px", "backgroundColor": "#1C1C20",
        "borderRadius": "28px", "padding": "40px", "boxSizing": "border-box",
        "borderWidth": "3px", "borderStyle": "solid", "borderColor": "#BEF264",
        "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "alignItems": "center"
      },
      "children": [
        {
          "tag": "svg",
          "style": {"width": "100%", "height": "380px", "objectFit": "contain"},
          "content": "<svg viewBox='0 0 800 380' xmlns='http://www.w3.org/2000/svg'><rect width='800' height='380' rx='18' fill='#141417'/><rect x='50' y='60' width='280' height='260' rx='16' fill='#27272C' stroke='#FF5A36' stroke-width='4'/><text x='190' y='130' text-anchor='middle' fill='#FF5A36' font-family='Inter' font-size='24' font-weight='800'>CHROME DOM</text><text x='190' y='215' text-anchor='middle' fill='#FAFAFA' font-family='Inter' font-size='56' font-weight='900'>1.8 GB</text><text x='190' y='270' text-anchor='middle' fill='#A1A1AA' font-family='Inter' font-size='20' font-weight='700'>8 FPS IPC Bottleneck</text><path d='M 355 190 L 445 190' stroke='#BEF264' stroke-width='8'/><polygon points='445,190 420,172 420,208' fill='#BEF264'/><rect x='470' y='60' width='280' height='260' rx='16' fill='#1F2918' stroke='#BEF264' stroke-width='5'/><text x='610' y='130' text-anchor='middle' fill='#BEF264' font-family='Inter' font-size='24' font-weight='800'>NATIVE SKIA</text><text x='610' y='215' text-anchor='middle' fill='#BEF264' font-family='Inter' font-size='56' font-weight='900'>68 MB</text><text x='610' y='270' text-anchor='middle' fill='#FAFAFA' font-family='Inter' font-size='20' font-weight='700'>159 FPS Direct Pipe</text></svg>"
        },
        {
          "tag": "div",
          "style": {"width": "100%", "display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "alignItems": "baseline", "paddingTop": "20px", "borderTop": "2px solid #3F3F46"},
          "children": [
            {"tag": "p", "style": {"fontSize": "26px", "fontWeight": 800, "color": "#A1A1AA"}, "content": "SPEEDUP FACTOR"},
            {"tag": "counter", "triggerBy": "voice1@start + 0.4s", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "92px", "fontWeight": 900, "color": "#BEF264", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 13.2, "rollDuration": "1.2s", "decimals": 1, "suffix": "×"}}
          ]
        }
      ]
    },
    {
      "tag": "captions",
      "id": "zone-3-karaoke",
      "triggerBy": "voice1@start",
      "duration": "until:voice1@end",
      "style": {"width": "100%", "height": "140px"},
      "attrs": {"audioId": "voice1", "wordHighlight": true, "highlightColor": "#BEF264", "maxLines": 2}
    }
  ]
}
```

## 3. Creativity Unlock (Anti-Clone Rules for Shorts)

1. **Remix 1 token:** change bg, accent, or corner radius from Palette A/B so you do not clone the example (e.g. cream + lime, carbon + coral, 6px sharp instead of 28px).
2. **1 monument + 1 full-bleed per video:** one scene cold-opens on `120px+` numeral/word, one scene uses edge-to-edge `img` or color field (no inset card).
3. **Zone-2 must be 1 big idea:** `height 650px+`, single `chart`/`compare`/`img`/`counter` — never 3 tiny cards side-by-side as the centerpiece.
4. **Vary camera:** alternate push-in (`1.0 → 1.08`) and pull-back (`1.25 → 1.0`) across scenes; keep `={{ sin(t) }}` float on only 1-2 scenes.
