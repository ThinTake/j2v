# Project Schema + Relative Timeline

## Minimal Valid Project

```json
{
  "version": "1.0",
  "meta": {"title": "Demo", "width": 1920, "height": 1080, "fps": 30, "background": "#0b0f19"},
}
```

Root fields: `version, meta{title,width,height,fps,background,rootFontSize,rootColor}, variables, fonts, audio[], tts{}, templates{}, styles[], scenes[] (min 1), overlays[], outro{preset,duration}`. All keys camelCase.

```json
{
  "variables": {"accent": "#38bdf8", "brand": "Acme"},
}
```
`${accent}` and `$accent` are substituted in all string values at load time.

```json
{
  "fonts": ["Inter", {"family": "Fira Code", "src": "fonts/Fira.ttf", "weights": [400, 700]}],
  "styles": [".card { background-color: #1e293b; border-radius: 16px; padding: 32px; }"],
  "scenes": [{"id": "intro", "duration": "4s", "nodes": [
    {"id": "t1", "tag": "text", "start": "0.3s", "duration": "3s", "content": "Hello",
     "attrs": {"class": "card"},
    }
  ]}],
  "overlays": []
}
```

- `fonts`: system family names just work (`"Inter"` auto-downloads); custom faces add `src` + `weights`.
- `styles`: shared stylesheets (CSS syntax, so kebab-case is fine here). Nodes opt in via `"attrs": {"class": "card"}` (or `className`). Use for repeated cards, tables, buttons instead of copying 10-line style blocks.
- Scene: `id*` (no spaces), `duration`, `background`, `transition{preset,duration,easing,…}`, `nodes[]`. Split files with `$ref: "scenes/01.json"` (`j2v bundle` inlines them).
- Node core: `tag*, id, start, duration, end, triggerBy (string|string[]), content, attrs{}, style{}, animationIn, animationOut, animations[], children[], onFrame`. Never mix `content` + `children`.

## Time Values in JSON (units required)

- Absolute: `"2.5s"`, `"500ms"`, `"45f"` (frames, fps-aware), `"1m"`, or `"0"`. **Bare numbers are NOT seconds** — `"2.5"` is read as a node id and fails resolution.
- Timecodes (`"01:23.45"`) work only in CLI `-t` selectors (`j2v frame -t …`), never inside JSON.
- Relative: `node@start`, `node@end`, `node@50%`, bare `node` (= `@end`). Offset: `"hero@start + 0.3s"`, `"voice@end - 200ms"`. Hyphenated ids (`card-1`) are safe.
- `triggerBy`: single `"voice@start + 0.2s"` or array (waits for ALL = takes the max).
- `duration: "until:target@start"` holds until a target arrives. `"until:voice@end"` syncs to narration. `"until:x@start|2.5s"` adds a readable minimum.
- Anchors re-resolve when narration length changes, so visuals stay in sync with zero retiming.

## Scene Duration & Transition Overlap

- Scene duration missing = longest node end (min 1.0s).
- Transition time is **shared, not added**: the incoming scene starts `transition.duration` before the outgoing scene ends. Overlap is clamped to half of the shorter scene. Keep ~0.5s expendable handles at boundaries — see `motion-recipes.md`.
- Overlays live on the global clock: untimed = whole video; anchor with `"scene_id@start + 0.5s"`, `"until:scene_id@end"`.

## Speech Skeleton Pattern

```json
{"tag": "narrator", "id": "voice", "start": "0.5s",
 "attrs": {"text": "ApexKV serves reads in half a millisecond.", "lang": "en", "voice": "M1", "pace": 1.0}},
{"tag": "text", "id": "title", "triggerBy": "voice@start", "duration": "until:voice@end", "content": "0.5ms reads"}
```
