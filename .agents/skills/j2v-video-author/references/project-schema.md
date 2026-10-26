# Project Schema + Timeline DAG

## Minimal Valid Project (no $schema — validator warns on unknown root keys)

```json
{
  "version": "1.0",
  "meta": {"title": "Demo", "width": 1920, "height": 1080, "fps": 30, "background": "#0b0f19"},
  "scenes": [{"id": "intro", "duration": "4s", "nodes": [
    {"id": "t1", "tag": "text", "start": "0.3s", "duration": "3s", "content": "Hello",
     "style": {"fontSize": "64px", "color": "#fff"},
     "animationIn": {"preset": "fadeInUp", "duration": "0.6s"}}
  ]}],
  "overlays": []
}
```

Root: `version, meta{title,width,height,fps,background,rootFontSize,rootColor}, variables, fonts, audio[], tts{}, templates{}, scenes[] (min 1), overlays[], outro{preset,duration}`. All keys camelCase.

Scene: `id* (no spaces), duration ("6s"|"180f"|"00:06.00"), background, transition{preset,duration,easing,...}, nodes[]`. Use `$ref: "scenes/01.json"` to split files; `j2v bundle` inlines.

Node core: `tag*, id, start, duration, end, triggerBy (string|string[]), content, attrs{}, style{}, animationIn, animationOut, animations[], children[], onFrame`. Never mix `content` + `children`.

## Nom Timeline Grammar

- Absolute: `"2.5s"`, `"500ms"`, `"45f"` (fps-aware), `"1m"`, `"01:23.45"`, bare `2.5` = seconds.
- Relative: `node@start`, `node@end`, `node@50%`, bare `node` = `@end`. Offset: `"hero@start + 0.3s"`, `"voice@end - 200ms"`.
- `triggerBy`: single `"voice@start + 0.2s"` or array (takes max = waits for all).
- `duration: "until:target@start"` holds until target arrives. `"until:voice@end"` syncs to narration. `"until:x@start|2.5s"` adds readable minimum.
- Hyphenated IDs (`card-1`) are safe — parser splits offset from the right.

## DAG Rules

- Narrator duration = estimate (`words/2.5/pace`, min 0.6s) offline, exact WAV length at render. Downstream shifts automatically.
- Missing `duration` on visuals = extends to scene end. Scene duration missing = max node end (min 1.0s).
- Transition overlap clamped to half of shorter scene. Cycles (`a→b→a`) fail with `CycleDetected` — break with absolute `start`.
- Overlays live on global timeline: untimed = whole video; anchor `"scene_id@start + 0.5s"`, `"until:scene_id@end"`.

## Speech Skeleton Pattern

```json
{"tag": "narrator", "id": "voice", "start": "0.5s",
 "attrs": {"text": "ApexKV serves reads in half a millisecond.", "lang": "en", "voice": "M1", "pace": 1.0}},
{"tag": "text", "id": "title", "triggerBy": "voice@start", "duration": "until:voice@end", "content": "0.5ms reads"}
```
