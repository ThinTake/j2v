# Extension: News Package, Breaking Brief & Sourced Report (`news-brief`)

Use for breaking news briefs, policy/market updates, historical/geographical reports, and investigative journalism packages (`1920x1080` or `1080x1350`, 25–60s).

## 1. Strict Photojournalism & Anti-Slop Rules (Read First!)

1. **ZERO AI-GENERATED IMAGES**: In a news or factual report, **NEVER use AI image generation tools** to fabricate photos of events, people, buildings, or places.
2. **FETCH REAL DOCUMENTARY PHOTOS (`img`)**:
   - When web/fetch/shell tools are available, fetch real public-domain or Creative Commons photographs via the **Wikipedia REST Summary API** or **Wikimedia Commons API** into `.j2v/assets/` and verify the file before rendering:
     ```powershell
     New-Item -ItemType Directory -Force -Path .j2v/assets | Out-Null
     $s = Invoke-RestMethod -Uri "https://en.wikipedia.org/api/rest_v1/page/summary/High-speed_rail_in_Europe" -Headers @{"User-Agent"="J2V-Video-Agent/1.0"}
     curl.exe -s -L -A "J2V-Video-Agent/1.0" -o .j2v/assets/news_photo.jpg $s.originalimage.source
     Get-Item .j2v/assets/news_photo.jpg | Select-Object Name, Length # Must be > 5000 bytes!
     ```
   - Frame every real `img` with a slow **Ken Burns `camera` push-in (`zoom: 1.0 → 1.08`)**, a `PHOTO: WIKIMEDIA COMMONS` attribution tag, and word-synced `callout` pins.
   - If a scene covers pure statistical/regional data where no real photo applies, build a **custom multi-layer `svg` regional locator map** or `chart` — never a plain text box!
3. **SHARP BROADCAST GEOMETRY (Zero Blue/Purple SaaS Cards!)**:
   - **Avoid (example):** Dark blue/purple `#090d16` backgrounds, `pattern:grid`, and `20px–24px` bubbly rounded corners.
   - **REQUIRED**: Crisp `0px–4px` sharp corners, solid crimson (`#C8102E`) `BREAKING` / `LIVE REPORT` bugs, deep ink (`#0F141C`) lower-third chyrons, and a live scrolling `ticker` crawl at the bottom of the screen.

## 2. Locked Broadcast Palette & Typography

```json
"fonts": ["Merriweather", "Inter"],
"variables": {
  "bg": "#F4F5F7", "surface": "#FFFFFF", "surfaceAlt": "#E4E7EC",
  "ink": "#0F141C", "text": "#0F141C", "muted": "#525866",
  "accent": "#C8102E", "accent2": "#005A9C", "border": "#CBD5E1"
}
```
- **Narration**: Neutral, authoritative anchor cadence (~135 WPM, `pace: 1.05`). Attribute every claim (*"According to Eurostat filings…"*). Transitions: crisp `cut` or `0.3s` `fade` / `wipeLeft`.

## 3. Complete Broadcast News Scene Blueprint (Real Photo + Locator Map + Chyron + Ticker)

```json
{
  "tag": "div",
  "id": "news-package-shell",
  "style": {
    "width": "100%", "height": "100%", "boxSizing": "border-box",
    "padding": "48px 88px 36px 88px", "display": "flex", "flexDirection": "column",
    "justifyContent": "spaceBetween", "gap": "22px"
  },
  "children": [
    {
      "tag": "div",
      "id": "top-dateline-strap",
      "style": {
        "width": "100%", "display": "flex", "flexDirection": "row",
        "justifyContent": "spaceBetween", "alignItems": "center",
        "borderBottom": "4px solid #C8102E", "paddingBottom": "14px"
      },
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "16px"},
          "children": [
            {"tag": "div", "style": {"backgroundColor": "#C8102E", "color": "#FFFFFF", "padding": "8px 18px", "borderRadius": "2px", "fontSize": "16px", "fontWeight": 800, "letterSpacing": "2px", "whiteSpace": "nowrap", "flexShrink": 0}, "content": "BREAKING DISPATCH"},
            {"tag": "p", "style": {"fontSize": "19px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#0F141C"}, "content": "BRUSSELS · EUROPEAN RAIL CORRIDOR"}
          ]
        },
        {"tag": "p", "style": {"fontSize": "17px", "fontWeight": 700, "color": "#525866", "fontVariantNumeric": "tabular-nums"}, "content": "SOURCE: EU TRANSPORT COMMISSION"}
      ]
    },
    {
      "tag": "div",
      "id": "center-photojournalism-stage",
      "style": {"width": "100%", "height": "610px", "display": "flex", "flexDirection": "row", "gap": "28px"},
      "children": [
        {
          "tag": "div",
          "id": "photo-plate-left",
          "style": {
            "flex": "1.35 1 0%", "height": "100%", "position": "relative",
            "overflow": "hidden", "backgroundColor": "#0F141C",
            "borderWidth": "2px", "borderStyle": "solid", "borderColor": "#0F141C"
          },
          "children": [
            {
              "tag": "camera",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "attrs": {"zoom": 1.0, "panX": "0px", "panY": "0px"},
              "animations": [
                {
                  "trigger": "0s",
                  "duration": "7.5s",
                  "easing": "easeOutSine",
                  "properties": {
                    "zoom": {"from": 1.0, "to": 1.08},
                    "panX": {"from": "0px", "to": "-16px"}
                  }
                }
              ],
              "children": [
                {
                  "tag": "img",
                  "attrs": {"src": ".j2v/assets/news_photo.jpg"},
                  "style": {"width": "100%", "height": "100%", "objectFit": "cover"}
                }
              ]
            },
            {
              "tag": "div",
              "style": {
                "position": "absolute", "left": "16px", "top": "16px",
                "backgroundColor": "rgba(15, 20, 28, 0.88)", "padding": "8px 14px",
                "borderLeft": "4px solid #C8102E", "fontSize": "14px",
                "fontWeight": 700, "letterSpacing": "1.2px", "color": "#FFFFFF", "whiteSpace": "nowrap"
              },
              "content": "FILE PHOTO: WIKIMEDIA COMMONS · VERIFIED"
            }
          ]
        },
        {
          "tag": "div",
          "id": "right-fact-and-map-stack",
          "style": {"flex": "1 1 0%", "height": "100%", "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "20px"},
          "children": [
            {
              "tag": "div",
              "id": "fact-card-1",
              "start": "0s",
              "duration": "until:voice1@end + 0.5s",
              "style": {
                "backgroundColor": "#FFFFFF", "padding": "28px 32px", "boxSizing": "border-box",
                "borderLeft": "8px solid #C8102E", "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#CBD5E1",
                "display": "flex", "flexDirection": "column", "gap": "10px"
              },
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#C8102E"}, "content": "APPROVED CAPITAL ALLOCATION"},
                {"tag": "counter", "triggerBy": "voice1@start + 0.3s", "duration": "until:voice1@end + 0.5s", "style": {"fontSize": "56px", "fontWeight": 900, "color": "#0F141C", "fontVariantNumeric": "tabular-nums"}, "attrs": {"from": 0, "to": 14.8, "rollDuration": "1.3s", "decimals": 1, "prefix": "€", "suffix": "B"}},
                {"tag": "p", "style": {"fontSize": "21px", "lineHeight": 1.4, "color": "#525866"}, "content": "Cross-border high-speed signaling and freight electrification through 2030."}
              ]
            },
            {
              "tag": "div",
              "id": "corridor-map-card",
              "triggerBy": "voice1@word:corridor",
              "duration": "until:voice1@end + 0.5s",
              "animationIn": {"preset": "popIn", "duration": "0.55s"},
              "style": {
                "flex": "1 1 0%", "backgroundColor": "#FFFFFF", "padding": "20px", "boxSizing": "border-box",
                "borderWidth": "1px", "borderStyle": "solid", "borderColor": "#CBD5E1",
                "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween"
              },
              "children": [
                {"tag": "p", "style": {"fontSize": "15px", "fontWeight": 800, "letterSpacing": "1.5px", "color": "#005A9C"}, "content": "CORRIDOR LOCATOR MAP"},
                {
                  "tag": "svg",
                  "style": {"width": "100%", "height": "220px", "objectFit": "contain"},
                  "content": "<svg viewBox='0 0 560 220' xmlns='http://www.w3.org/2000/svg'><rect width='560' height='220' rx='4' fill='#E4E7EC'/><path d='M 40 170 Q 180 140 280 105 T 510 55' fill='none' stroke='#005A9C' stroke-width='6' stroke-dasharray='10 6'/><path d='M 40 170 Q 180 140 280 105' fill='none' stroke='#C8102E' stroke-width='7'/><circle cx='70' cy='162' r='10' fill='#C8102E'/><text x='70' y='195' text-anchor='middle' fill='#0F141C' font-family='Inter' font-size='16' font-weight='800'>PARIS</text><circle cx='280' cy='105' r='12' fill='#C8102E' stroke='#FFFFFF' stroke-width='3'/><circle cx='280' cy='105' r='22' fill='none' stroke='#C8102E' stroke-width='3'/><text x='280' y='72' text-anchor='middle' fill='#C8102E' font-family='Inter' font-size='17' font-weight='800'>FRANKFURT HUB</text><circle cx='490' cy='60' r='10' fill='#005A9C'/><text x='485' y='92' text-anchor='middle' fill='#0F141C' font-family='Inter' font-size='16' font-weight='800'>BERLIN</text></svg>"
                }
              ]
            }
          ]
        }
      ]
    },
    {
      "tag": "div",
      "id": "bottom-chyron-stack",
      "style": {"width": "100%", "display": "flex", "flexDirection": "column"},
      "children": [
        {
          "tag": "div",
          "style": {
            "width": "100%", "backgroundColor": "#0F141C", "padding": "18px 28px", "boxSizing": "border-box",
            "borderLeft": "10px solid #C8102E", "display": "flex", "flexDirection": "row",
            "justifyContent": "spaceBetween", "alignItems": "center"
          },
          "children": [
            {"tag": "h1", "style": {"fontFamily": "Merriweather", "fontSize": "34px", "fontWeight": 800, "color": "#FFFFFF"}, "content": "EU Approves €14.8B High-Speed Rail Overhaul Across Six Borders"},
            {"tag": "p", "style": {"fontSize": "16px", "fontWeight": 700, "color": "#CBD5E1", "whiteSpace": "nowrap"}, "content": "VERIFIED FILING · 14:00 CET"}
          ]
        },
        {
          "tag": "div",
          "style": {"width": "100%", "height": "44px", "backgroundColor": "#C8102E", "padding": "0 24px", "boxSizing": "border-box", "display": "flex", "flexDirection": "row", "alignItems": "center"},
          "children": [
            {"tag": "ticker", "style": {"width": "100%", "height": "34px", "fontSize": "18px", "fontWeight": 700, "color": "#FFFFFF"}, "attrs": {"items": ["EU RAIL PACKAGE: €14.8B APPROVED", "FREIGHT CAPACITY TO EXPAND 38% BY 2030", "PASSENGER TRANSIT TIMES CUT BY 45 MINUTES"], "speed": 110, "separator": "  ///  "}}
          ]
        }
      ]
    }
  ]
}
```

## 4. Karaoke Captions for Verbatim Quotes (Policy: ON)

News captions policy is **ON for verbatim quotes** (`agent/story-and-pacing` §2). Mount one `<captions>` node per scene bound to the narrator's word table — no `cues` needed:

```json
{
  "tag": "captions",
  "id": "quote-captions",
  "triggerBy": "voice1@start",
  "duration": "until:voice1@end",
  "attrs": {"audioId": "voice1", "wordHighlight": true, "highlightColor": "#C8102E", "maxLines": 2},
  "style": {"position": "absolute", "left": "360px", "top": "880px", "width": "1200px", "height": "75px", "fontSize": "26px", "fontWeight": 800, "color": "#0F141C"}
}
```

- **Clearance**: keep the captions band at least `16px–24px` above the bottom chyron/ticker stack so pills never overlap the lower third. If the scene has no chyron, dock the band to the lower safe area instead.
- **Base pattern**: the `fact-card-1` node above stays mounted at `0s` fully opaque (no faded `opacity` keyframe) as the always-legible base; the locator-map card mounts on its spoken keyword (`triggerBy` + `animationIn: popIn`) — never pre-mount readable cards at `0s` in a faded state (see `agent/motion-recipes` §1).
