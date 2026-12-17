# Media

Tags: `img`, `video`, `audio`, `waveform`, `captions`, `narrator`.

## Minimal Examples

```json
{"tag": "img", "id": "photo", "attrs": {"src": "assets/tokyo.jpg"}, "style": {"width": "100%", "height": "100%", "objectFit": "cover"}}
{"tag": "video", "id": "clip", "attrs": {"src": "assets/timelapse.mp4", "speed": 1.5, "loop": true, "muted": true}, "style": {"width": "100%", "height": "100%", "objectFit": "cover"}}
{"tag": "audio", "triggerBy": "voice@start + 0.2s", "attrs": {"src": "assets/pop.wav", "volume": 0.9}}
{"tag": "waveform", "triggerBy": "voice@start", "duration": "until:voice@end", "attrs": {"audioId": "voice", "mode": "bars", "bars": 48, "mirror": true}, "style": {"width": "900px", "height": "160px"}}
{"tag": "captions", "triggerBy": "voice@start", "duration": "until:voice@end", "attrs": {"audioId": "voice", "wordHighlight": true}}
{"tag": "narrator", "id": "voice", "start": "0.5s", "attrs": {"text": "Half-millisecond reads, zero browser overhead.", "lang": "en", "model": "supertonic-local:supertonic-3", "voice": "M1", "pace": 1.0}}
```

## Key Attributes & Gotchas

- **`img` / `video`**:
  - Always set `src` plus explicit `width`/`height` and `style.objectFit` (`cover` for full-bleed photos, `contain` for logos/UI). Use `objectPosition` (e.g. `"center top"`) to protect faces in portraits.
  - Wrap Ken Burns (`camera` zoom) photos in an `overflow: "hidden"` container. For news/real-world topics, use verified real photos with a visible `PHOTO:` credit (0 AI images).
  - Mute decorative B-roll videos (`"muted": true`) so they don't fight narration.
- **`audio`**:
  - `src*`, `volume` (`0.0–1.0`), `pan` (`-1.0..1.0`), `offset`, `playbackRate`, `loop`, `muted`.
  - For project-wide background music with automatic ducking under speech, use top-level `audio[]` in `project.json` rather than per-scene `audio` nodes (`get_doc agent/sound-and-voice`).
- **`waveform`**:
  - Modes: `bars | wave | radial | glow-line`. Driver: `audioId` (preferred — binds to a `narrator`/`audio` node), `src`, or `synthetic: true`. Style with `bars`, `gap`, `radius`, `mirror`, `color`, `gradient[]`.
  - Pin lifetime with `"duration": "until:voice@end"`.
- **`captions`**:
  - **Must bind a source** — `attrs.audioId: "<narrator-id>"` (cue-less karaoke mode auto-builds from narrator word spans), `attrs.cues: [{start, end|duration, text}]`, or `attrs.src` (`.srt`/`.vtt`). Without a source, `captions` renders nothing.
  - Optional: `maxLines`, `wordHighlight`, `highlightColor`. Keep `16px–24px` clear of chyrons/tickers.
- **`narrator`**:
  - Must sit directly inside a scene (`nodes[]`). One node per idea (1–3 natural sentences; never split a sentence across narrator nodes).
  - **Omit `src` for TTS narration**: set `attrs.text` + `model`/`voice` and **NEVER set `attrs.src`** — setting `src` is only for pre-recorded external audio and disables TTS synthesis even when `text` is present. `preview_voice` is solely for auditioning a model's voice and language selection (never to generate TTS for the video or populate `attrs.src`). Generated TTS audio persists automatically in `assets/tts/`.
  - **Pin the voice**: discover via `list_languages` / `list_voices` / `preview_voice` and set `model: "<service:model>"` + `voice` (or `tts.defaultModel` + `tts.defaultVoice` in `project.json`). Never hardcode unverified voice IDs.
  - Full TTS, ducking, and `@word:` alignment rules: `get_doc agent/sound-and-voice`.
