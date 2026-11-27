# Design, Genre Palettes, Attentive Visuals & Image Sourcing

## 1. Typography Scale, Genre Pairings & The 2-Line Invariant

Every headline must fit on **at most 2 lines**. Viewers cannot pause to decipher 4-line wrapped titles.

| Level | 1920×1080 (16:9) | 1080×1920 (9:16) | Line Height | Letter Spacing | Character / Word Budget |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Monument / Stat Hero** | `110px – 168px` | `84px – 128px` | `0.88 – 0.94` | `-3px` to `-6px` | 1–3 words or KPI (`240 FPS`, `13.2×`) |
| **Display Hero Title** | `68px – 96px` | `72px – 110px` (use `100px+` for 1 monument hook per short) | `0.96 – 1.05` | `-1.5px` to `-3px` | Max 6 words/line, **≤ 36 chars total** (≤24 @9:16) |
| **Section Header** | `48px – 60px` | `40px – 48px` | `1.08 – 1.15` | `-1px` to `-1.5px` | Max 8 words, single clear thought |
| **Narrative Lead / Subhead** | `28px – 34px` | `26px – 30px` | `1.35 – 1.45` | `0px` | Max measure `680px–820px` (45–60 chars/line) |
| **Card Body / Table Cell** | `22px – 26px` | `22px – 24px` | `1.45` | `0px` | Floor for data rows, bullets, descriptions |
| **Code / Terminal Mono** | `20px – 24px` | `18px – 22px` | `1.50` | `0px` | Never leave at 14–15px default |
| **Kicker / Chyron Tag** | `15px – 18px` | `15px – 16px` | `1.20` | `+1.5px` to `+2.5px` | Uppercase, `fontWeight: 700`, max 3–4 words |

- **Max 3 distinct font sizes per scene**: Extreme scale contrast (`80px` title + `28px` lead + `16px` kicker) looks authoritative.
- **Tabular Numbers**: Always set `"fontVariantNumeric": "tabular-nums"` on `'counter'`, KPI numbers, timers, and table columns.
- **Genre-Specific Font Pairings (Never use plain Inter for every genre!)**:
  - *Explainer / Editorial / History (`explainer`, `recap-digest`)*: `"fonts": ["Playfair Display", "Inter"]` or `["Fraunces", "DM Sans"]` — Serif 700/800 for headlines, Sans 500/700 for labels & numbers.
  - *Broadcast News & Financial Press (`news-brief`, `business-data`)*: `"fonts": ["Merriweather", "Inter"]` or `["Playfair Display", "Inter"]` — authoritative editorial headline + condensed/bold sans chyrons.
  - *STEM & University Lecture (`stem-lecture`)*: `"fonts": ["Playfair Display", "Inter", "JetBrains Mono"]` + native `'math'` (RaTeX/LaTeX with KaTeX fonts).
  - *Product Launch & Vertical Shorts (`promo-launch`, `vertical-short`)*: `"fonts": ["Outfit", "Inter"]` or `["Plus Jakarta Sans", "JetBrains Mono"]` (800/900 geometric display).
  - *Coding & DevTools (`coding-tutorial`)*: `"fonts": ["Inter", "JetBrains Mono"]`.

---

## 2. Safe Zones & Viewport Envelopes

- **Landscape `1920x1080` (16:9)**:
  - Outer root container padding: `"padding": "72px 112px"` (`boxSizing: "border-box"`).
  - Usable stage: `1696px × 936px`. Fill **68%–82%** of this height (`~640px–780px` of active structure).
- **Vertical Short `1080x1920` (9:16 Platform-Safe Cage)**:
  - Outer root container padding: `"padding": "180px 64px 340px 64px"` (`boxSizing: "border-box"`).
  - Zones: **Top Hook** (`y = 180..420px`) → **Center Visual Centerpiece** (`y = 440..1260px`) → **Bottom Karaoke `'captions'`** (`y = 1280..1480px`). Keep `y > 1500px` 100% empty.

---

## 3. Genre-Locked Palette Library (Ban the Default Dark-Blue/Purple Slop!)

**NEVER silently default to `#090d16` / `#0b0f19` dark blue-purple with `#38bdf8` cyan and `pattern:grid`!** Select the palette locked to the video's genre, and include at least one contrasting **Color-Chapter Scene** in multi-scene videos.

### Palette 1: Warm Editorial Paper (Default for `explainer` & general topics)
```json
"variables": {
  "bg": "#F5EFE6", "surface": "#FFFDF9", "surfaceAlt": "#EAE0D0",
  "text": "#1C1917", "muted": "#6B635B", "accent": "#D94E28",
  "accent2": "#1E56A0", "border": "#D8CEBE"
}
```

### Palette 2: Broadcast Daylight & Urgent Crimson (`news-brief`)
```json
"variables": {
  "bg": "#F4F5F7", "surface": "#FFFFFF", "surfaceAlt": "#E4E7EC",
  "ink": "#0F141C", "text": "#0F141C", "muted": "#525866",
  "accent": "#C8102E", "accent2": "#005A9C", "border": "#CBD5E1"
}
```

### Palette 3: Financial Times Salmon & Claret (`business-data`)
```json
"variables": {
  "bg": "#FFF1E5", "surface": "#FFFFFF", "surfaceAlt": "#F2DFCE",
  "text": "#111827", "muted": "#57534E", "accent": "#990F3D",
  "accent2": "#0F766E", "border": "#E0C9B6"
}
```
*(Alternative Executive Crisp White: `bg: "#F8FAFC"`, `surface: "#FFFFFF"`, `text: "#0C0C0C"`, `accent: "#E3120B"` Economist Red, `accent2: "#006BA2"`, `border: "#E2E8F0"`).*

### Palette 4: University Forest Chalkboard (`stem-lecture`)
```json
"variables": {
  "bg": "#122620", "surface": "#1B372F", "surfaceAlt": "#23473D",
  "text": "#FAF6EE", "muted": "#A3C2B8", "accent": "#F59E0B",
  "accent2": "#38BDF8", "accent3": "#FB7185", "border": "#2E5A4E"
}
```
*(Alternative Oxford Textbook Ivory: `bg: "#FAF7F0"`, `surface: "#FFFFFF"`, `text: "#18181B"`, `muted: "#52525B"`, `accent: "#B91C1C"`, `accent2: "#1D4ED8"`, `border: "#E4E0D5"`).*

### Palette 5: Daylight Alabaster & International Orange (`promo-launch`)
```json
"variables": {
  "bg": "#F7F7F5", "surface": "#FFFFFF", "surfaceAlt": "#ECECE8",
  "ink": "#111113", "text": "#0F0F12", "muted": "#686870",
  "accent": "#FF4F00", "accent2": "#10B981", "border": "#DDDDD8"
}
```
*(Alternative Carbon Matte Bento: `bg: "#0A0A0C"`, `surface: "#141418"`, `surfaceAlt: "#1F1F26"`, `text: "#FAFAFA"`, `muted: "#A1A1AA"`, `accent: "#10B981"`, `accent2: "#F59E0B"`, `border: "#27272A"`).*

### Palette 6: Warm Espresso / Catppuccin Mocha (`coding-tutorial`)
```json
"variables": {
  "bg": "#181825", "surface": "#1E1E2E", "surfaceAlt": "#313244",
  "text": "#CDD6F4", "muted": "#A6ADC8", "accent": "#FAB387",
  "accent2": "#A6E3A1", "accent3": "#89B4FA", "border": "#45475A"
}
```

### Palette 7: High-Contrast Kinetic Poster (`vertical-short`)
```json
"variables": {
  "bg": "#111113", "surface": "#1C1C20", "surfaceAlt": "#27272C",
  "text": "#FAFAFA", "muted": "#A1A1AA", "accent": "#BEF264",
  "accent2": "#FF5A36", "border": "#3F3F46"
}
```
*(Alternative Warm Coral Poster: `bg: "#FAF6F0"`, `surface: "#FFFFFF"`, `text: "#141413"`, `accent: "#FF4D2D"`, `accent2: "#111113"`, `border: "#E5DEC9"`).*

### Palette 8: Swiss Editorial Magazine (`recap-digest`)
```json
"variables": {
  "bg": "#F2EFE9", "surface": "#FFFFFF", "surfaceAlt": "#E5E0D5",
  "text": "#111111", "muted": "#55524D", "accent": "#E11D48",
  "accent2": "#0D9488", "border": "#111111"
}
```

---

## 4. Genre-Authentic Background Systems (Zero Grid-Line Monotony!)

**HARD BAN**: Do **NOT** slap `pattern:grid` or `pattern:blueprint` onto news, explainers, business dashboards, STEM lectures, recaps, or vertical shorts! Use the background treatment that belongs to the genre:

1. **System A — Warm Tactile Paper / Editorial Field (`explainer`, `business-data`, `recap-digest`)**:
   - Solid warm ground (`#F5EFE6`, `#FFF1E5`, or `#F2EFE9`) + a crisp top/left editorial rule (`borderTop: "6px solid #D94E28"` or `borderTop: "8px solid #990F3D"`), optionally paired with a very subtle `pattern:dots` at `opacity: 0.10`. Zero grid lines, zero glowing orbs!
2. **System B — Documentary Photo Plate + Scrim (`news-brief`, photo-driven `explainer` / `vertical-short`)**:
   - A real `img` photograph (full-bleed `1920x1080` or 60%-width editorial frame) animated with a slow Ken Burns `camera` push-in (`zoom: 1.0 → 1.07`), overlaid with a directional scrim (`linear-gradient(90deg, rgba(15,20,28,0.92) 0%, rgba(15,20,28,0.68) 48%, rgba(15,20,28,0.15) 100%)`) when text sits over the photo, or framed cleanly beside a sharp broadcast chyron stack.
3. **System C — Dual-Tone Asymmetric Split Canvas (`coding-tutorial`, `promo-launch`, `stem-lecture`)**:
   - Divide the 1920×1080 stage into two full-height tonal fields using two absolute background divs: e.g., left `720px` in `#F5EFE6` (narrative & callouts) and right `1200px` in `#EAE0D0` (diagram/code/chart stage).
4. **System D — Bold Color-Chapter Break (Hooks, Act Breaks & Closing Payoffs)**:
   - Step the entire scene `background` to a bold contrasting color (`#D94E28` vermilion, `#C8102E` broadcast crimson, `#122620` forest, or `#111113` carbon) with inverted `#FFFFFF` typography so the viewer immediately feels a structural chapter shift.

---

## 5. Attentive Visuals, Real Image Sourcing & Bespoke SVG Recipes

A video made only of `div` rectangles and text is a slide deck, not a video. **Every scene must feature a Visual Centerpiece occupying 45%–65% of the canvas.**

### A. The Image Sourcing & Authenticity Decision Tree

1. **News, History, Geography, Public Figures, Real Companies & Factual Events (`news-brief`, documentary `explainer`, factual `recap-digest`)**:
   - **ABSOLUTE BAN ON AI-GENERATED IMAGES**: Never use image-generation tools to fabricate photos of real people, news events, cities, or historical moments.
   - **Fetch Real Verified Images When Web/Shell Tools Are Available**:
     Query the **Wikipedia REST Summary API** or **Wikimedia Commons API** to download real, public-domain / Creative Commons photographs into `.j2v/assets/` and verify the file before rendering:
     ```powershell
     New-Item -ItemType Directory -Force -Path .j2v/assets | Out-Null
     # 1. Fetch real lead image from Wikipedia REST API for any real-world topic/place/entity:
     $s = Invoke-RestMethod -Uri "https://en.wikipedia.org/api/rest_v1/page/summary/European_Central_Bank" -Headers @{"User-Agent"="J2V-Video-Agent/1.0"}
     curl.exe -s -L -A "J2V-Video-Agent/1.0" -o .j2v/assets/ecb.jpg $s.originalimage.source
     # 2. Verify file size > 5KB (never reference a missing or 0-byte file):
     Get-Item .j2v/assets/ecb.jpg | Select-Object Name, Length
     ```
     Or search Wikimedia Commons directly by keyword:
     ```powershell
     $q = [uri]::EscapeDataString("high speed train railway station")
     $res = Invoke-RestMethod -Uri "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrsearch=filetype:bitmap+$q&gsrnamespace=6&gsrlimit=3&prop=imageinfo&iiprop=url&iiurlwidth=1280&format=json" -Headers @{"User-Agent"="J2V-Video-Agent/1.0"}
     $url = ($res.query.pages.PSObject.Properties.Value | Select-Object -First 1).imageinfo[0].thumburl
     curl.exe -s -L -A "J2V-Video-Agent/1.0" -o .j2v/assets/train.jpg $url
     ```
   - **Mandatory Attribution**: Always pair real documentary photos with a visible credit line (`"PHOTO: WIKIMEDIA COMMONS"` or `"SOURCE: OFFICIAL ARCHIVE"`).
   - **Offline / Non-Photographic News Fallback**: When offline or depicting abstract policy/economic figures where no real photo applies, use a **custom multi-layer `svg` locator map**, `chart`, or official document pull-quote — never a generated image.

2. **Conceptual Explainers, Product Promos & Abstract Topics (`explainer`, `promo-launch`, `vertical-short`)**:
   - **If Image Generation or Image Search Tools Are Available**: You may generate bespoke conceptual illustrations or fetch product/lifestyle photography into `.j2v/assets/` and mount them via `img` (with `compare` before/after sliders or `camera` Ken Burns motion).
   - **Bespoke Multi-Layer `svg` Illustrations (Always Available & High-Impact)**:
     Never draw a lazy 1-rectangle SVG! A centerpiece `svg` must contain **10–25 vector primitives** (`<defs><linearGradient>`, layered `<rect>`/`<circle>`/`<path>` shapes, dashed signal lines `stroke-dasharray='8 6'`, vector icons, coordinate curves, and embedded labels) with palette `${var}` colors (variable substitution **does** expand inside `svg` `content`, and `currentColor` follows `style.color`) and `stroke-width >= 3`. For single glyphs/logos prefer `<icon>` (see `agent/nodes/icons`).
   - **Layer `callout` Pointers Over Your Visuals**: Place a full-bleed `callout` node (`attrs: {x, y, labelX, labelY, text, color}`) triggered on `vo@word:<keyword>` to spotlight exact parts of your `img`, `svg` schematic, `chart`, or `rich-code`!

## 6. Generic Composition Quality (Applies to Every Genre)

Genre palettes set the costume; these rules set the craft. Apply to all
videos regardless of archetype:

1. **Scale contrast, not same-size boxes.** Hero : body : kicker should read
   ~4:2:1 (e.g. 84px display / 28px lead / 16px kicker). Three same-size
   cards in a row always read as a slide — make one element dominant.
2. **One dominant anchor per frame.** Every frame has a single visual boss
   (photo, diagram, number, headline). If two elements compete at equal
   weight, shrink or recede one (`opacity 1.0 -> 0.45`, `scale 0.96`).
3. **Align to something.** Left edges, baselines, and gutters share 1-2
   vertical lines per scene. Centered hero openers dock to the grid on
   Beat 1 (see `agent/motion-recipes` Pattern 1) — never float half-aligned.
4. **Whitespace is a frame, not a desert.** 68-82% occupancy; regroup empty
   halves with a bottom dock, side proof rail, or full-bleed image — don't
   leave 400px+ voids. Voids under 28% that isolate the hero are intentional;
   voids that swallow half the canvas are broken shells (fix in Phase 1).
5. **Image treatment beats raw placement.** Full-bleed photos get a scrim or
   side dock for legibility; editorial photos get Ken Burns `camera`
   (`zoom 1.0 -> 1.07`); diagrams get paper/ink texture via subtle
   `pattern:dots` at `opacity 0.10` — never full-screen `pattern:grid`.
6. **Stagger headlines, don't fade paragraphs.** Headline words/lines enter
   with 60-100ms stagger (`animationIn` + `delay` per child, one static
   anchor child keeps Frame 0 composed); body copy is 3-6 word visual
   phrases, never duplicated narration paragraphs (35-word on-screen max).
