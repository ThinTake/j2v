# Media

```json
{"tag": "video", "attrs": {"src": "assets/timelapse.mp4", "speed": 1.5, "loop": true}, "style": {"width": "100%", "height": "100%", "objectFit": "cover"}}
{"tag": "img", "attrs": {"src": "assets/logo.png"}, "style": {"width": "480px", "height": "320px", "objectFit": "contain"}}
{"tag": "audio", "triggerBy": "voice@start + 0.2s", "attrs": {"src": "assets/pop.wav", "volume": 0.9}}
{"tag": "waveform", "triggerBy": "voice@start", "duration": "until:voice@end",
 "attrs": {"audioId": "voice", "mode": "bars", "bars": 48, "mirror": true}, "style": {"width": "900px", "height": "200px"}}
{"tag": "captions", "triggerBy": "voice@start", "duration": "until:voice@end",
 "attrs": {"wordHighlight": true, "cues": [{"start": "0.5s", "end": "3s", "text": "Half-millisecond reads"}]}}
{"tag": "narrator", "id": "voice", "start": "0.5s", "attrs": {"text": "Hello.", "lang": "en", "model": "supertonic-local:supertonic-3", "voice": "M1", "pace": 1.0}}
```

`video/img`: `src*` + `objectFit/Position`. `audio`: `src*, volume, pan, offset, playbackRate, loop, muted`. `waveform` modes `bars|wave|radial|glow-line`; driver `audioId|src|synthetic:true`; `bars/gap/radius/mirror/color/gradient[]`.
`captions`: `cues[{start,end|duration,text}]` (node-relative) or `src` (.srt/.vtt); `maxLines`, `wordHighlight/highlightColor`. Bind karaoke to narration with `audioId: "<narrator-id>"` — cue-less mode auto-builds pills from the narrator's measured word table; explicit cues keep boundaries while highlights snap to overlapping spans:
`{"tag": "captions", "triggerBy": "voice@start", "duration": "until:voice@end", "attrs": {"audioId": "voice", "wordHighlight": true}}`.
`narrator`: `text|src*`, must sit inside a scene. One node per idea; sync to words. Full TTS + word-timing detail: see `sound-and-voice.md`.
