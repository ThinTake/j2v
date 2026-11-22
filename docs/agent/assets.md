# Agent Assets: Photos, Voice Previews & Music Beds

Stop hand-downloading stock, guessing voice personas, and shipping silent
videos. Three commands cover the whole asset loop; all write into `.j2v/`
and return paste-ready JSON. MCP equivalents: `fetch_photo`,
`preview_voice`, `suggest_music`.

## 1. Real Photos (`assets fetch-photo` / `fetch_photo`)

```powershell
j2v assets fetch-photo "tokyo tower at night" --out .j2v/assets --json
```

- Searches **Wikimedia Commons** (freely-licensed only: public domain, CC0,
  CC BY, CC BY-SA) with a **Wikipedia summary-thumbnail fallback**.
- Every download is verified: `>5KB` **and** decodable by the render image
  pipeline. Failures name the cause; zero-result queries suggest a simpler
  topic or an inline `svg` map instead of fabricated imagery.
- `--limit 1–5` downloads that many candidates; `--force` overwrites.
- The JSON `snippet` is the finished wiring — paste `imgNode` into the
  scene and render `credit` verbatim as the `PHOTO:` chyron (mandatory for
  news/real-world videos, **never AI-generated images** there):

```json
"snippet": {
  "imgNode": {
    "tag": "img",
    "attrs": { "src": ".j2v/assets/tokyo-tower-minato-city-e71ae283.jpg", "alt": "Tokyo Tower, Minato City" },
    "style": { "width": "100%", "height": "100%", "objectFit": "cover" }
  },
  "credit": "PHOTO: Tokyo Tower, Minato City / Wikimedia Commons"
}
```

Pair `img` with a `camera` slow push-in (`zoom: 1.0 → 1.08`) per the genre
extension. Network is the only requirement; offline, fall back to `svg`
locator maps, `chart`, or document pull-quotes.

## 2. Voice Previews (`assets preview-voice` / `preview_voice`)

```powershell
j2v assets preview-voice --text "Pipeline covers Q3 two point one times." --lang en --model supertonic-local:supertonic-3 --voice M1 --json
```

- Synthesizes a **≤200-char** sample through the **exact render TTS
  routing** (project `tts` config + `.env` + `--project` file), so the
  preview voice IS the render voice — no persona surprises.
- Writes `.j2v/preview-<voice>-<hash>.wav` and **warms the shared TTS disk
  cache** (`compute_key`-identical to render): the next `strip`/`frame`/
  `render` reuses the bytes and agrees on durations.
- Returns `durationSecs`, `cacheHit`, and `narratorAttrs` — **copy
  `narratorAttrs` verbatim** into the scene `narrator` node.
- Second run with the same text/voice/pace/pitch is instant (`cacheHit`).
- Missing keys / unreachable daemon returns the same actionable TTS error
  the render path reports — fix creds, don't work around them.

## 3. Music Beds (`assets music` / `suggest_music`)

```powershell
j2v assets music --list
j2v assets music --mood news --out .j2v/assets --json
```

- Four **bundled, royalty-free, 8s seamless loops** (procedural, zero
  licensing risk): `promo`, `explainer`, `news`, `short`.
- `--list` prints the mood → genre → volume/ducking table. The copy output
  `audioSnippet` merges directly into `project.audio` with the genre mix
  level (`sound-and-voice.md` §3) and ducking preset pre-filled:

```json
"audioSnippet": {
  "src": ".j2v/assets/bed-news.wav",
  "volume": 0.07,
  "loop": true,
  "ducking": { "depth": 0.2, "attack": 0.3, "release": 0.8 }
}
```

- `validate` warns when ducking is configured with no narrator — keep at
  least one `narrator` node in the project.

## 4. Asset Abundance Workflow (Select, Don't Scrounge)

Weak videos reuse 2-3 visuals on loop. Strong videos gather 15-20
candidates and use the strongest 70%.

1. **Over-gather first:** `fetch-photo "<topic>" --limit 5` per chapter
   (or bespoke `svg` studies for abstract topics) into `.j2v/assets/`.
   Aim for 15-20 files before writing scene JSON.
2. **Circle the winners in the storyboard brief** (`agent/storyboard` S1):
   2-3 per chapter, each tied to a narration beat. The rest are spares
   for the self-critique swap pass.
3. **Treat, don't drop:** `camera` push-in on photos, `compare` on
   before/after, `callout` on diagram hotspots, `PHOTO:`/`SOURCE:` credit
   always. Untreated full-bleed images with text floating on top fail QA.
4. **Fallback chain (offline/no photo):** real photo -> custom `svg` locator
   map / `chart` / document pull-quote. Never AI-generate real people,
   places, or events; never leave a beat with text cards only.
