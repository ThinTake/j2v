# Sound, Voice & Word-Synchronized Audio

## 1. Narrator Node (Speech Drives the Clock)

```json
{
  "tag": "narrator",
  "id": "voice1",
  "start": "0.3s",
  "attrs": {
    "text": "ApexKV serves ninety percent of reads in half a millisecond.",
    "model": "supertonic-local:supertonic-3",
    "lang": "en",
    "voice": "M1",
    "pace": 1.05,
    "volume": 1.0
  }
}
```

- **Placement**: Must sit inside `scene.nodes[]` (never at project root).
- **One Narrator Per Idea**: Keep 1–3 full sentences in a single `'narrator'` node so TTS prosody and emotion flow naturally. Use punctuation (commas, em-dashes, periods) for dramatic pauses — never split a sentence across multiple narrator nodes.
- **Attrs**: `text|content` for TTS synthesis (**NEVER set `src` on TTS narrators** — `attrs.src` is strictly for pre-recorded external WAV/MP3 files and **disables TTS synthesis** even when `text` is also set). Also `model` (strict `"service:model"`, e.g. `"sarvam:bulbul:v4-flash"`; omit to use `tts.defaultModel`), `lang` (`en`, `hi-IN`, …), `voice` (omit to use model/global `defaultVoice`; discover via `j2v voices`), `pace` (`0.9–1.25` by genre), `pitch` (`-0.5–0.5`, sarvam only), `volume` (`1.0`).
- **TTS config**:
  ```json
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "F1",
    "services": {
      "sarvam": {"kind": "sarvam", "enabled": true, "apiKeyEnv": "SARVAM_API_KEY"}
    }
  }
  ```
  Omit `cacheDir` normally: synthesized WAVs (and `align/*.words.json` sidecars) persist inside `<project_dir>/assets/tts/<nodeId>-hash_<hash16>.wav` so projects are portable across machines and resilient if the TTS provider goes offline. Renaming `node.id` with unchanged text/settings reuses the existing hash file without re-synthesizing, and unused J2V-managed TTS files are pruned automatically after a successful full `render`. Set `tts.cacheDir` (relative paths resolve against the project dir) or `J2V_TTS_CACHE_DIR` only to override this directory.
- **Ask for the voice**: if the user has not named a voice — or the video needs several (one per language, or per character/role) — stop and ask before writing narrator nodes. Offer 3–5 real candidates from `j2v voices` / `list_voices` (`id`, `service:model`, gender, one line of character), recommend the tone-matched one, and wait. Pick for the user only when they delegate ("you pick", "any voice") or the run is headless — then report which voice you used.
- **Hear the persona first**: `j2v assets preview-voice --text "…" --lang en --model supertonic-local:supertonic-3 --voice M1` (MCP: `preview_voice`) exists **only to audition/preview a model's voice and language selection** — **NOT** for generating TTS audio files for the video. Never pass its returned WAV path into `narrator.attrs.src`; copy only `narratorAttrs` (without `src`) into the scene narrator node so J2V synthesizes full scene audio directly.
- **Warm Cache Rule**: Before running `j2v strip` or `j2v frame` to judge timing on TTS projects, ensure TTS audio is synthesized or cached so scene durations reflect real WAV lengths rather than offline heuristics.
- **Speech Audio Tags (`[laugh]`, `[whisper]`, …)**: Inline English tags in square brackets inside `attrs.text` change vocal delivery or add vocal sounds *only* on models that declare `audioTags` in config.
  - **Discover first**: call `list_audio_tags` (`j2v voices --audio-tags [--json]`) or inspect `models[].supportsAudioTags` / `audioTags` in `list_voices` before adding `[tag]` markers.
  - **Non-supporting models**: `j2v validate` warns and TTS synthesis automatically strips `[tag]` markers on models without `audioTags` so they are never read aloud. Escape literal brackets as `\[note\]`.
  - **Alignment & Subtitles**: All `[tag]` markers are automatically stripped from `@word:` tokens, `inspect_narrator_tokens`, and `<captions audioId="...">` subtitles so viewers never see stage directions on screen.
- **Offline Preview Mode (`estimate`)**: Set `"tts": {"align": {"mode": "estimate"}}` (or pass `--align-mode estimate`) to synthesize deterministic word spans from transcript length with no TTS audio, aligner service, or cache. This lets you iterate on framing, `@word:` choreography, and `strip` contact sheets fully offline; switch back to `auto` for the final render so word sync matches the real voiceover.

## 2. Word-Level Timing (`@word:` Anchors)

Each `'narrator'` builds a word-timestamp table before the timeline DAG resolves.

- **Selectors**:
  - Unique word: `voice1@word:millisecond` (start of word) or `voice1@word:millisecond~end` (end of word) or `~50%`.
  - Duplicate word disambiguation (bare duplicates resolve to `#1` with an info notice): `voice1@word:the#2`, `voice1@word:the#last`, quoted phrase `voice1@word:"half a millisecond"`, or 1-based token index `voice1@word:7`.
- **Tokenization & Normalization Rule**: J2V splits narration text on whitespace (`split_whitespace()`) and normalizes each token by trimming only leading and trailing non-alphanumeric characters and lowercasing (`trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()`). Internal hyphens and apostrophes stay intact as a single token (`"sixty-seven,"` → `sixty-seven`, `"don't"` → `don't`); pure punctuation tokens have an empty core and are only addressable by 1-based index.
- **Pre-flight scripting tip**: before writing any `triggerBy`, scan the narrator's `attrs.text` for the tokens you plan to anchor on. If a token appears more than once, write the indexed form (`#1` / `#2` / `#last`) or quoted phrase from the start — a bare duplicate token fails DAG validation after you have authored the whole scene.
- **Inspect aligned tokens (`inspect_narrator_tokens`)**: If unsure how punctuation (em-dashes, hyphens) or Devanagari matras are tokenized by the aligner, call `inspect_narrator_tokens(projectPath, nodeId)` (or inspect `narratorSchedule` in `inspect_timeline`). It returns the exact token list (`word`, `clean`, `start`, `end`, and ready-to-use `anchorStart`/`anchorEnd` syntax) so you never guess anchor targets.
- **Mandatory Verbatim Check**: Every `@word:<token>` **must exist verbatim** in that narrator's `attrs.text`. Never reference a synonym that isn't in the script.
- **Shell vs. Content Rule**:
  - Mount non-readable **chrome** at `"0s"`: backdrop, rules/hairlines, header strap, chyron frame, ticker rail, decorative `svg` scaffolding. These fill the canvas without spoiling the story.
  - **Never** mount readable **text cards, bullets, diagram layers, or takeaways** at `0s` in a faded state — that is the PowerPoint-slide anti-pattern (see `agent/motion-recipes` §1). Mount them on `@word:` anchors with `animationIn`, or pre-seed only the Hero Title's position with `animations[]` `"from"`.
  - Use `@word:` to trigger **focal activations** (counter rolls, callout badges, code step morphs) on nodes that are already on screen, and node-level `triggerBy` to mount new content.
- **Long-Animation Rule**: If a typing block or chart animation outlasts the narrator, hold the scene with `duration: "until:animNode@end + 0.4s"` so the cut doesn't chop the visual.

## 3. Audio Mix Levels by Genre

- **Voiceover**: `1.0` (always dominant).
- **Background Music (`project.audio[]`)**:
  - `promo-launch` / `vertical-short`: `0.15 – 0.18`
  - `explainer` / `recap-digest`: `0.12 – 0.15`
  - `business-data` / `coding-tutorial` / `stem-lecture`: `0.08 – 0.10`
  - `news-brief`: `0.06 – 0.08` (or omit entirely)
- **Transient SFX (`'audio'` in scene)**: `0.75 – 0.85` on focal counter pops or UI clicks. Prefer procedural `"attrs": {"sfx": "pop"}` — no files, deterministic, offline. Catalog: `click pop tick typing whoosh chime success error thud shutter swoosh ding riser notification keypress soft_pop soft_click pen_scratch subtle_whoosh` (+ aliases `button-click keyboard camera positive negative rise notify key softpop softclick penscratch scratch subtlewhoosh`). Audition: `j2v sfx list` / `j2v sfx preview whoosh` (MCP: `list_sfx` / `preview_sfx`). Notice: top-level `project.audio[]` entries **must** include a valid `src` or be omitted entirely.

### 3b. Procedural SFX Recipes

```json
{ "tag": "audio", "start": "vo@word:launch", "attrs": { "sfx": "whoosh", "volume": 0.55 } }
{ "tag": "audio", "start": "feature-card@start + 0.15s", "attrs": { "sfx": "pop", "volume": 0.45 } }
{ "tag": "audio", "start": "code-1@start",
  "attrs": { "sfx": "typing", "syncTo": "code-1", "volume": 0.3 } }
```

- No `duration` = the clip's own length (`click` 0.06s, `whoosh` 0.40s, `chime` 1.0s, `swoosh` 0.28s, `riser` 1.2s…); with `duration` the clip plays into that window (`loop` repeats).
- `typing` targets code reveals: `"syncTo": "code-1"` gives sample-accurate ticks on each revealed character (requires `typing: true` on the target; needs no `duration` — the segment follows the reveal tail). Without `syncTo`, a `cps` metronome is used. `pitch` (0.25–4) shifts frequency only, never duration.
- Animation-event SFX: `{ "tag": "audio", "start": "card@in:end", "attrs": { "sfx": "pop" } }` lands exactly when the entrance finishes; `card@out:start` fires as the exit begins. The timing follows the target's `animationIn`/`animationOut` automatically (missing animation → `@start`/`@end` fallback + warning). Offsets compose (`card@in:end + 0.15s`).
- Transitions: `swoosh` for snappy cuts, `whoosh` for airy scene motion, `riser` into a reveal + `ding`/`notification` on landing.
- Full example: `examples/sfx-demo.json`.

### 3c. Auto-Foley (Zero-Boilerplate Micro-SFX)

One block replaces per-card `<audio>` nodes. The engine watches mounts, taps, ink strokes, camera moves, and cuts, then schedules the four soft presets (`soft_pop`, `soft_click`, `pen_scratch`, `subtle_whoosh`) at −18 dB with −6 dB voice ducking:

```json
"autoSfx": { "enabled": true, "style": "subtle-editorial", "gainDb": -18.0, "minGapMs": 180 }
```

- `popIn`/`scaleIn`/`fadeInUp` mounts (`t > 0.05s`) → `soft_pop`; cursor/presenter taps → `soft_click`; presenter `circle`/`underline`/`box`/`connect` or `<mark annotate>` → `pen_scratch` (`min(duration, 0.5s)`); camera zoom Δ>0.12 or non-`cut` transitions → `subtle_whoosh`.
- Same-type cues inside `minGapMs` collapse (5 staggered cards 60ms apart → 2 cues); survivors get deterministic ±4% pitch jitter so repeats never sound synthetic.
- Styles: `subtle-editorial` (default), `crisp-tech` (brighter), `minimal` (quieter). Absent/`enabled:false` = silence.
- Full example: `examples/auto-foley-demo.json` (render it and listen — it ships with a two-scene voiceover so you can hear the cues duck under speech).

### 3a. Sidechain Ducking (Music Dips Under Voice)

Set `"ducking": true` on a music track (or `"ducking": {"depth": 0.15, "attack": 0.3, "release": 0.8}`) and the bed eases down to 15% gain while any `'narrator'` node is active, then fades back up — no manual volume keyframes, no clicks (one-pole attack/release smoothing):

```json
"audio": {
  "src": "assets/duck-music.wav",
  "volume": 0.5,
  "loop": true,
  "ducking": { "depth": 0.15, "attack": 0.3, "release": 0.8 }
}
```

- Works identically on scene-level `'audio'` nodes (`"attrs": {"src": "…", "ducking": true}`).
- The key signal is the narrator **segment window** (TTS or `src`), so ducking is sample-deterministic and works in `estimate` mode too.
- **Get a bed**: `j2v assets music --mood news --out .j2v/assets` (MCP: `suggest_music`) copies a bundled royalty-free 8s loop and prints the `audioSnippet` with genre volume + ducking pre-filled — merge it into `project.audio`. `j2v assets music --list` shows all moods.
- `j2v validate` warns when ducking is configured but the project has no narrator. See `examples/ducking-demo.json` (runnable: a real TTS voiceover at 1–5.8s over a looped music bed that dips to 15%).

## 4. Safe `'waveform'` & `'captions'` Recipes

### Contained Waveform Visualizer (Avoids Full-Bleed Top-Pinning & Mashed Labels)
Always wrap `'waveform'` inside a sized card container, specify a 2-color `gradient` array (or 1-color array `["#38bdf8"]`), and separate footer track badges with `"gap": "16px"` and inner `"gap": "10px"` so label and value text never mash together:

```json
{
  "tag": "div",
  "id": "waveform-card",
  "style": {
    "width": "100%", "backgroundColor": "#131c2e", "borderRadius": "24px",
    "padding": "40px 48px", "boxSizing": "border-box",
    "display": "flex", "flexDirection": "column", "justifyContent": "spaceBetween", "gap": "28px"
  },
  "children": [
    {
      "tag": "waveform",
      "id": "master-wave",
      "triggerBy": "voice1@start",
      "duration": "until:voice1@end",
      "style": {"width": "100%", "height": "220px", "position": "relative"},
      "attrs": {
        "audioId": "voice1",
        "mode": "bars",
        "bars": 56,
        "gap": 6,
        "radius": 4,
        "mirror": true,
        "gradient": ["#38bdf8", "#818cf8"]
      }
    },
    {
      "tag": "div",
      "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "gap": "20px", "width": "100%"},
      "children": [
        {
          "tag": "div",
          "style": {"display": "flex", "flexDirection": "row", "alignItems": "center", "gap": "12px", "backgroundColor": "#1b263b", "padding": "12px 20px", "borderRadius": "12px"},
          "children": [
            {"tag": "span", "style": {"fontSize": "16px", "fontWeight": 700, "color": "#38bdf8", "whiteSpace": "nowrap"}, "content": "TRACK 1 · VOICE"},
            {"tag": "span", "style": {"fontSize": "18px", "color": "#f8fafc", "whiteSpace": "nowrap"}, "content": "Supertonic Neural TTS (1.0)"}
          ]
        }
      ]
    }
  ]
}
```

### Karaoke Word-Highlight Captions
Bind directly to `audioId: "<narrator-id>"` with `wordHighlight: true` (omit `cues` to auto-generate from the narrator's word table):

```json
{
  "tag": "captions",
  "triggerBy": "voice1@start",
  "duration": "until:voice1@end",
  "style": {"width": "100%", "height": "120px"},
  "attrs": {"audioId": "voice1", "wordHighlight": true, "highlightColor": "#38bdf8", "maxLines": 2}
}
```

- **Layout clearance**: reserve a dedicated captions band and keep it at least `16px–24px` above lower-third chyrons, bottom tickers, or CTA bars so pill bounding boxes never overlap. On 16:9 scenes with absolute positioning, pin the band explicitly (e.g. `left: "360px", top: "900px", width: "1200px", height: "75px"`).
- **Genre policy**: follow the Captions Policy in `agent/story-and-pacing` §2 (ALWAYS ON for `vertical-short`, ON for verbatim quotes in `news-brief`, OFF on 16:9 `explainer` diagrams where visuals carry clarity).
