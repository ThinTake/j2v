# Project Schema + Relative Timeline

## Minimal Valid Project

```json
{
  "version": "1.0",
  "meta": {"title": "Demo", "width": 1920, "height": 1080, "fps": 30, "background": "#0b0f19"},
}
```

Root fields: `version, meta{title,author,description,width,height,fps,background,rootFontSize,rootColor}, variables, fonts, audio[], tts{}, theme{}, autoSfx{}, templates{}, styles[], keyframes{}, scenes[] (min 1), overlays[], outro{preset,duration}`. All keys camelCase.
- `meta.author` and `meta.description`: Optional container metadata tags written to MP4/WebM files (default: `"ThinTake.in"` and `"Created using J2V by ThinTake.in"`).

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
- `styles`: shared stylesheets (CSS syntax, so kebab-case and `@keyframes` rules are supported here). Nodes opt in via `"attrs": {"class": "card"}` (or `className`). Built-in utility classes (e.g. `.animate-spin`, `.animate-bounce`, `.animate-pulse`, `.animate-float`, `.animate-glow`, `.animate-pop-in`) work out of the box in every project.
- `keyframes`: optional map of named keyframe rules (`name -> KeyframesRule`), complementing `@keyframes` parsed from `styles[]`.
- Scene: `id*` (no spaces), `duration`, `background`, `transition{preset,duration,easing,…}`, `beats[]`, `nodes[]`. For $\ge 3$ scenes or $> 10$ nodes per scene, author modular files with `{"$ref": "scenes/01-hook.json"}` (J2V automatically inlines and resolves them across all tools; CLI `j2v split` decomposes existing files).
- Node core: `tag*, id, morphId, role, surface, start, duration, end, triggerBy (string|string[]), content, attrs{}, style{}, animationIn, animationOut, animations[], children[], onFrame`. Never mix `content` + `children`. `morphId`: same non-empty id in adjacent scenes flies as one element across the cut (explicit `preset: "morph"` or auto on any shared-id non-`cut` cut); unique per scene.
- Theme (prefer over repeating CSS): `"theme": "editorial-paper" | {"$ref": "brand.json"} | {colors, surfaces, roles, guardrails}`. Nodes take `role` (typography: `display/headline/body/mono`) + `surface` (`light/dark`); cascade is surface < role < stylesheet < inline, so inline `style.fontSize` beats the role. Colors auto-expose as `${theme.primary}`. Guardrails warn (never error): `flatFirst` flags `boxShadow`/`linear-gradient`, `forbiddenPairs` flags bad `fg`-on-`bg` with the custom `reason`.
- Auto-foley (zero-boilerplate micro-SFX): `"autoSfx": {"enabled": true, "style": "subtle-editorial", "gainDb": -18.0, "minGapMs": 180}`. `popIn`/`scaleIn`/`fadeInUp` mounts → `soft_pop`; cursor/presenter taps → `soft_click`; presenter ink (`circle`/`underline`/`box`/`connect`) or `<mark annotate>` → `pen_scratch`; camera zoom Δ>0.12 or non-`cut` transitions → `subtle_whoosh`. Same-type cues inside `minGapMs` collapse; survivors get ±4% pitch jitter and duck −6 dB under narration. Absent/`enabled:false` = silence. Example: `examples/auto-foley-demo.json`.
- Beats (prefer over per-node `triggerBy` chains for 2+ reveals): `beats: [{at, show[], dim[], hide[], preset, stagger}]`. `show` mounts (`start` + `popIn`/`preset` 0.45s), `dim` softens to `0.4` over 0.35s, `hide` unmounts (`fadeOut` 0.3s). Ids accept `#` prefix and resolve into `children`. Example: `{at: "vo@word:pipeline", show: ["#diagram", "#card-1"], preset: "fadeInUp", stagger: "80ms"}`. `0s` beats mount with no entrance; explicit node timing always wins (validator warns).

## Time Values in JSON (units required)

- Absolute: `"2.5s"`, `"500ms"`, `"45f"` (frames, fps-aware), `"1m"`, or `"0"`. **Bare numbers are NOT seconds** — `"2.5"` is read as a node id and fails resolution.
- Timecodes (`"01:23.45"`) work only in CLI `-t` selectors (`j2v frame -t …`), never inside JSON.
- Relative: `node@start`, `node@end`, `node@50%`, bare `node` (= `@end`). Offset: `"hero@start + 0.3s"`, `"voice@end - 200ms"`. Hyphenated ids (`card-1`) are safe.
- Word: `vo@word:hello` (only occurrence), `vo@word:hello#2`, `vo@word:hello#last`, `vo@word:12` (12th whitespace token, 1-based — stable for numbers/symbols), `vo@word:"new engine"` (phrase run), sub-positions `~end` (default is start) and `~50%`. J2V splits on whitespace (`split_whitespace()`) and trims only leading/trailing non-alphanumeric chars + lowercases (`"Hello,"` = `hello`), keeping internal hyphens/apostrophes intact (`"sixty-seven,"` = `sixty-seven`, `"don't"` = `don't`).
- `triggerBy`: single `"vo@word:forty"` or array (waits for ALL = takes the max). Word anchors work in `start`, `duration` (`"until:vo@word:done~end + 0.5s"`), `triggerBy`, and animation triggers (rebased to node-local seconds).
- `duration: "until:target@start"` holds until a target arrives. `"until:voice@end"` syncs to narration. `"until:x@start|2.5s"` adds a readable minimum.
- Anchors re-resolve when narration length changes, so visuals stay in sync with zero retiming.

## Scene Duration, Global Overlays & Transition Overlap

- **Narrated scene duration (never clip speech)**: set `"duration": "until:<vo>@end + 0.6s"` (or omit `scene.duration` so it auto-fits the longest node end, min `1.0s`). Never hardcode guessed seconds (`"12s"`) on narrated scenes — `j2v validate` and the timeline resolver warn whenever a scene ends before its narrator finishes. Keep `tts.cacheDir` consistent across `inspect`, `strip`, and `render` so cached audio lengths never drift from aligned timelines.
- Transition time is **shared, not added**: the incoming scene starts `transition.duration` before the outgoing scene ends. Overlap is clamped to half of the shorter scene. Keep ~0.5s expendable handles at boundaries — see `motion-recipes.md`.
- **Global `overlays[]` (video-wide chrome, NEVER per-scene progress bars)**:
  Overlays live on the global clock (untimed = whole video, or anchor with `"scene_id@start + 0.5s"`, `"until:scene_id@end"`). Put any persistent brand watermark or single full-video progress bar in root `overlays[]` — **never** stamp a linear `<progress>` bar into every scene (which resets on every cut and triggers a validator warning at ≥3 scenes):
  ```json
  "overlays": [
    {
      "tag": "div",
      "id": "global-progress-track",
      "style": { "position": "absolute", "left": "0px", "top": "0px", "width": "1920px", "height": "4px", "backgroundColor": "rgba(255,255,255,0.12)" },
      "children": [
        {
          "tag": "div",
          "id": "global-progress-fill",
          "style": {
            "width": "100%", "height": "100%", "backgroundColor": "${accent}",
            "transformOrigin": "left center",
            "transform": "={{ `scaleX(${round(progress, 4)})` }}"
          }
        }
      ]
    }
  ]
  ```

## Word-Level Sync Rules

- Keep narration in whole takes — one `'narrator'` node per idea (a sentence or two); let natural punctuation — commas, pauses, periods — do the dramatic work, not node splits. Sync visuals to WORDS, never by chopping the voiceover (chopped takes lose TTS emotion/tone).
- Bare-word duplicates are a validation error listing every occurrence — pick `#n`, `#last`, a phrase, or an index. Quote multi-word selectors and words containing `+`/`-` (`word:"cost +1.2s"`).
- Word anchors target `'narrator'` nodes only (validator rejects other tags). Offsets clamp to the narrator interval.
- Without an aligner reachable, timings fall back to a deterministic heuristic (`estimated: true` in `inspect --timings`) — layout still resolves, measurement-grade sync needs the service (see `sound-and-voice.md`).

## Speech Skeleton Pattern

```json
{"tag": "narrator", "id": "voice", "start": "0.5s",
 "attrs": {"text": "ApexKV serves reads in half a millisecond.", "lang": "en", "model": "supertonic-local:supertonic-3", "voice": "M1", "pace": 1.0}},
{"tag": "text", "id": "title", "triggerBy": "voice@start", "duration": "until:voice@end", "content": "0.5ms reads"}
```

Word-anchored callout (fires exactly on the spoken word, holds past the phrase):

```json
{"tag": "div", "id": "tip", "triggerBy": "vo@word:forty",
 "duration": "until:vo@word:requests~end + 0.5s", ...}
```

Word-timing source config (only needed when overriding auto-detect):

```json
"tts": {"align": {"mode": "auto", "provider": "auto",
  "endpoint": "http://127.0.0.1:8000/align",
  "modelId": "mms-300m-1130-forced-aligner-ONNX-int8", "timeoutSecs": 60}}
```
Modes: `auto` (align only when `@word:` refs exist — default), `off` (word refs become errors), `required` (fail loudly if aligner unreachable), `estimate` (always heuristic — fast previews/CI/offline). Env: `J2V_ALIGN_MODE/ENDPOINT/API_KEY/TIMEOUT`. See `sound-and-voice.md`.

## Modular Scenes (`$ref`)

- **Threshold**: 1–2 scenes with ≤10 nodes each may stay inline; **≥3 scenes OR any scene with >10 nodes** should be split into `scenes/01-hook.json`, `scenes/02-problem.json`, etc. referenced via `"$ref"` in `project.json` (keeps scene files 50–150 lines, prevents token truncation, and enables surgical per-scene edits).
- **Root `project.json`**:
  ```json
  {
    "version": "1.0",
    "meta": { "title": "Project Title", "width": 1920, "height": 1080, "fps": 30 },
    "scenes": [
      { "$ref": "scenes/01-hook.json" },
      { "$ref": "scenes/02-problem.json" },
      { "$ref": "scenes/03-solution.json" }
    ]
  }
  ```
- **Property overrides**: extra keys next to `"$ref"` (e.g. `"duration"`, `"background"`) override the referenced scene file.
- **Tooling**: all engine operations (`validate_project`, `inspect_timeline`, `capture_frame`, `capture_strip`, `start_render`, and CLI equivalents) resolve `$ref` files on the fly. CLI-only helpers: `j2v split project.json -d scenes/` (decompose monolithic JSON) and `j2v bundle project.json -o bundled.json` (inline `$ref` + templates for distribution).
