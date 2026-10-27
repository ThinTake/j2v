# Sound & Voice

## Narrator Node (invisible anchor, lives inside a scene)

```json
{"tag": "narrator", "id": "voice", "start": "0.5s",
 "attrs": {"text": "ApexKV serves ninety percent of reads in half a millisecond.", "lang": "en", "voice": "M1", "pace": 1.0, "volume": 1.0}}
```

Attrs: `text|content` or `src` (pre-recorded bypasses synthesis), `lang(en, hi-IN…)`, `voice(M1–M5/F1–F5, Sarvam personas)`, `pace 0.1–5 (keep 0.5–2)`, `pitch -1–1`, `volume 1.0`, `pan`, `playbackRate`, `offset`. Discover: `j2v voices -l hi-IN` (MCP: `list_voices`, `list_languages`).

TTS routing: `"tts": {"defaultService":"supertonic","languages":{"hi-IN":"sarvam"},"sarvam":{"model":"bulbul:v4-flash"},"supertonic":{"endpoint":"http://127.0.0.1:7788/v1/tts"},"cacheDir":".j2v/cache/tts"}`. Auth via `SARVAM_API_KEY`. Timing: exact cached WAV length when the TTS cache is warm, else pace estimate `words/2.5/pace` (min 0.6s) — `duration`/`strip`/`frame` and `render` agree whenever cache is warm. Real speech often runs slower than 150 WPM, so re-run `duration` after first synthesis and re-check strip coverage.

Sync visuals: `triggerBy: "voice@start"`, `duration: "until:voice@end"`, milestones `voice@35%`, waveform same lifespan.

Long-animation rule: if an animation outlasts its narration, anchor the NEXT trigger to the animation's end (`triggerBy: "animNode@end + 0.3s"`), not to `voice@end` — otherwise the next voiceover piles onto an unfinished visual.

## Word-Level Timing (continuous TTS + exact sync)

Splitting narration into per-line nodes for timing destroys TTS emotion and tone. Instead narrate whole takes — one node per idea, punctuation carrying the pauses — and sync to WORDS: each `<narrator>` builds a word table (narrator-local seconds per token) BEFORE the timeline resolves, so `vo@word:engine#2~end` lands on the measured spoken instant. Nothing runs when the project has no `@word:` refs (auto-detect) — no HTTP, no model, no extra I/O.

Source priority per narrator: alignment sidecar cache (written by `render`, reused by `frame`/`strip`/`duration`/`inspect`) → HTTP forced-alignment service (your own container, cache misses only) → deterministic proportional estimator (always available, flagged `estimated: true`).

Configure only to override (`tts.align`, full shape in `project-schema.md`): `mode auto|off|required|estimate`, `provider auto|http|estimate`, `endpoint` (POST `{audioWavBase64, text, lang, model}` → `{words: [{text, start, end, score?}]}` in source-audio seconds), `apiKey` (`${ALIGN_API_KEY}` supported), `modelId`, `timeoutSecs`. Env/CLI overrides in SKILL.md dispatch. Debug with `j2v inspect --timings`.

Captions bind to the same tables: `"attrs": {"audioId": "vo", "wordHighlight": true}` with NO `cues` auto-builds cue pills from the narrator's words; explicit cues keep their boundaries but highlights snap to overlapping narrator spans.

Reactive nodes can read the active word per frame via the `word` scope (`word.index/text/start/end/progress/since/next/count`) when `audioId` points at a narrator — hand that part to the `j2v-rhai-templates` skill.

## Mix Levels

- Voice: `1.0`. SFX: `0.8–0.9`. Music under narration: `0.18–0.25` (quiet bed `0.14`). Solo swell: `0.75`.
- Project music: `"audio": [{"id":"bgm","src":"assets/music.mp3","volume":0.2,"loop":true}]`. SFX node: `{"tag":"audio","triggerBy":"voice@start + 0.2s","attrs":{"src":"assets/pop.wav","volume":0.9}}`.

## Captions & Waveform

```json
{"tag": "waveform", "triggerBy": "voice@start", "duration": "until:voice@end",
 "attrs": {"audioId": "voice", "mode": "bars", "bars": 48, "mirror": true, "gradient": ["#38bdf8","#818cf8"]}}
{"tag": "captions", "triggerBy": "voice@start", "duration": "until:voice@end",
 "attrs": {"wordHighlight": true, "highlightColor": "#facc15",
  "cues": [{"start":"0s","end":"2s","text":"Half-millisecond reads"}]}}
```

Cue `start/end` are node-relative (0s = captions node start) — start captions at `voice@start` and size cues to the pace estimate. `waveform` modes: `bars|wave|radial|glow-line`; driver `audioId|src|synthetic:true`.

Scriptwriting: 8–14 words/line, one idea/scene, front-load verbs. Partition caption cues to `words/2.5` per cue.

Texture layer pattern (full-frame, behind content):
`{"tag":"div","style":{"position":"absolute","left":"0px","top":"0px","width":"100%","height":"100%","backgroundImage":"pattern:grid","opacity":0.5}}` — variants `pattern:blueprint`, `pattern:dots`.
Typing rule: `rich-code`/`terminal` typing already animates reveal — pair with a simple `fadeIn` entrance, never `slide`/`pop` on the same node (double-animation).
