# Project Schema Reference

> **Agent summary:** root fields `version, meta{title,author,description,width,height,fps,background,rootFontSize,rootColor}, variables, fonts, audio[], tts{}, theme{}$ref|preset|inline, autoSfx{}, templates{}, styles[], keyframes{}, scenes[] (min 1), overlays[], outro{}`. Scene needs `id` + `nodes[]`; node core is `tag*, id, role, surface, start|triggerBy, duration|until:|end`. JSON times need units (`"2.5s"`, never bare numbers). Narration: one node per idea, sync via `vo@word:word#2~end`. Fast path: `j2v docs show agent/project-schema`. MCP: `get_doc {id:"agent/project-schema"}`.

This document provides the complete, authoritative specification for the J2V (JSON-to-Video) root `Project` schema. It defines all top-level properties, metadata configurations, scene hierarchies, reusable node templates, font definitions, audio tracks, and variable substitution mechanisms.

All JSON keys follow standard **`camelCase`** notation.

---

## Root Project Object

The root of every `.json` file passed to J2V represents a `Project`.

```json
{
  "$schema": "https://json.thintake.in/v1/project.json",
  "version": "1.0",
  "meta": {
    "title": "Product Walkthrough",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "variables": {
    "primaryColor": "#60a5fa",
    "brandName": "Acme Cloud"
  },
  "fonts": [
    "Inter",
    {
      "family": "JetBrains Mono",
      "src": "fonts/JetBrainsMono-Regular.ttf",
      "weights": [400, 700]
    }
  ],
  "audio": [
    {
      "id": "bgm",
      "src": "audio/ambient-tech.mp3",
      "volume": 0.25,
      "loop": true
    }
  ],
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "F1"
  },
  "styles": [
    ".card { background-color: oklab(0.6 0.1 0.05); color: #fff; }",
    "h1 { color: oklch(0.75 0.15 250); }"
  ],
  "scenes": [
    {
      "id": "scene_intro",
      "duration": "5s",
      "nodes": []
    }
  ],
  "outro": {
    "preset": "fadeToBlack",
    "duration": "1s"
  }
}
```

### Root Properties

| Property | Type | Default | Required | Description |
| :--- | :--- | :--- | :--- | :--- |
| `version` | `string` | `"1.0"` | No | Project specification version. |
| `meta` | `ProjectMeta` | *(defaults)* | No | Core video rendering properties (canvas size, framerate, title, root styling). |
| `variables` | `object` | `{}` | No | Key-value dictionary used for `${var}` and `$var` string substitutions across the entire AST. |
| `fonts` | `FontDefinition[]` | `[]` | No | Font family declarations, local font file paths, and font weights/styles. |
| `audio` | `ProjectAudioTrack \| ProjectAudioTrack[]` | `None` | No | Global timeline audio tracks (such as background music or global voiceovers). |
| `tts` | `TtsConfig` | `None` | No | Config-driven TTS services catalog (strict `service:model` selection + defaults). |
| `theme` | `string \| { $ref } \| Theme` | `None` | No | Brand pack: preset name (`"editorial-paper"`, `"chalkboard"`, `"broadcast"`), external ref (`{"$ref": "brand.json"}`), or inline object. See `theme` below. |
| `autoSfx` | `AutoSfxConfig` | `None` | No | Motion-linked micro-SFX: `{enabled, style, gainDb, minGapMs}`. Absent/`enabled:false` = silence. See `reference/audio-and-tts` §3c. |
| `templates` | `object` | `{}` | No | Reusable component registrations mapping custom tags to JSON template files and companion scripts. |
| `styles` | `string[]` | `[]` | No | Project-level stylesheets containing CSS class rules and `@keyframes` definitions. |
| `keyframes` | `object` | `{}` | No | Optional dictionary mapping animation names to `KeyframesRule` objects. |
| `scenes` | `(Scene \| SceneReference)[]` | `[]` | **Yes** | Ordered array of scenes rendered sequentially on the master timeline. Must contain at least one scene. |
| `overlays` | `Node[]` | `[]` | No | Project-level visual nodes (watermarks, brand logos, speaker badges, persistent HUDs) that persist across scenes and float on top of scene transitions. |
| `outro` | `SceneTransition` | `None` | No | End-of-video transition cut blending from the final scene into the project background. |

---

## `ProjectMeta`

Configures the raster output canvas, framerate, title, and default cascading styles.

```json
{
  "title": "Quarterly Earnings Report",
  "author": "ThinTake Studio",
  "description": "Q3 performance overview and metrics",
  "width": 1920,
  "height": 1080,
  "fps": 60,
  "background": "#0d1117",
  "rootFontSize": "18px",
  "rootColor": "#f0f6fc"
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `title` | `string` | `"j2v_video"` | Project title metadata used in logging, reports, and container headers. |
| `author` | `string` | `"ThinTake.in"` | Author / artist metadata embedded into the rendered video container (e.g. MP4/WebM tags). |
| `description` | `string` | `"Created using J2V by ThinTake.in"` | Project description / comments embedded into the rendered video container. |
| `width` | `integer` | `1920` | Canvas width in pixels. Must be positive. |
| `height` | `integer` | `1080` | Canvas height in pixels. Must be positive. |
| `fps` | `integer` | `30` | Framerate in frames per second. Governs frame-quantization and `f` time units. |
| `background` | `string` | `"#000000"` | Canvas background color. Supports 3/6/8-character hex (`#rgb`, `#rrggbb`, `#rrggbbaa`), `rgb()`, `rgba()`, `hsl()`, `hsla()`, or `"transparent"`. |
| `rootFontSize` | `number \| string` | `16.0` | Base font size used to resolve `rem` units and the root `em` cascade. Accepts a positive number (e.g. `18`) or pixel string (`"18px"`). |
| `rootColor` | `string` | `"#ffffff"` | Root text color inherited by text nodes (`text`, `callout`, `table`, etc.) that do not explicitly declare `style.color`. |
| `tts` | `TtsConfig` | `None` | Alternate location for the TTS service catalog (fallback if omitted at the project root). |

> [!NOTE]
> When rendering transparent alpha-channel videos (`j2v render --alpha -o output.webm`), set `meta.background` to `"transparent"`. Transparent output requires the WebM container (`libvpx-vp9`).

---

## `variables`

The `variables` map provides declarative string templating across the entire project AST.

```json
{
  "variables": {
    "accent": "#38bdf8",
    "apiUrl": "https://api.example.com",
    "brand": "J2V Engine",
    "padding": "24px"
  }
}
```

### Substitution Rules
1. Variables are substituted at project load time before schema validation, timeline DAG construction, and style cascading.
2. Both `${key}` and bare `$key` tokens are replaced within all string values in the AST.
3. Nested variable definitions support both primitive values (`"key": "value"`, `"key": 42`) and object notation (`"key": { "value": "value" }`).
4. Variable substitution applies to all child elements, including external modular scene files referenced via `$ref` / `src`.

---

## `theme` (brand packs)

Reusable design tokens so nodes declare intent (`"role": "headline"`, `"surface": "dark"`) instead of repeating CSS. Three forms:

```json
"theme": "editorial-paper",
"theme": { "$ref": "brand.json" },
"theme": {
  "name": "studio-flat",
  "colors": { "primary": "#2563EB", "surfaceDark": "#090D16", "inkInverse": "#FFFFFF" },
  "surfaces": {
    "dark": { "backgroundColor": "${colors.surfaceDark}", "color": "${colors.inkInverse}" }
  },
  "roles": {
    "headline": { "fontFamily": "Plus Jakarta Sans", "fontSize": "48px", "fontWeight": 700 }
  },
  "guardrails": {
    "flatFirst": true,
    "forbiddenPairs": [
      { "fg": "#2563EB", "bg": "#090D16", "reason": "Use #FFFFFF or #F97316 on dark surfaces" }
    ]
  }
}
```

| Property | Type | Description |
| :--- | :--- | :--- |
| `name` | `string` | Pack label (informational). |
| `colors` | `object` | Token map (`name -> "#hex"`). `${colors.x}` expands inside the theme's own surfaces/roles. |
| `surfaces` | `object` | `surface` name -> `Style` (e.g. `light`, `dark`: background + ink + border). |
| `roles` | `object` | `role` name -> `Style` (typography: `display`, `headline`, `body`, `mono`). |
| `guardrails.flatFirst` | `boolean` | When `true`, warns on `boxShadow` or `linear-gradient` backgrounds. |
| `guardrails.forbiddenPairs` | `object[]` | `{fg, bg, reason}` — warns when a node's resolved `color` matches `fg` on ancestor `backgroundColor` `bg`. |

Rules:
- **Cascade:** `UA defaults` < `theme.surfaces[node.surface]` < `theme.roles[node.role]` < `CSS stylesheet` < `node.style`. Inline always wins (e.g. `role: "headline"` gives 48px, but `style.fontSize: "20px"` overrides it).
- **Variables:** each color is exposed as `${theme.<name>}` (plus bare `${<name>}` when unset), usable in any style/svg/attr string.
- **Refs:** `{"$ref": "brand.json"}` loads relative to the project file (contained paths only); unknown presets or bad refs are validation errors at `/theme`.
- **Nodes:** `role`/`surface` are trimmed, case-sensitive keys into `roles`/`surfaces`; unknown names are ignored silently (no style injected).

---

## `fonts[]`

The `fonts` array registers fonts available to Skia's SkParagraph layout and text-shaping engine.

Fonts can be declared either as a bare string (for system-installed font families) or as a structured object:

### String Shorthand
```json
"fonts": ["Inter", "Roboto", "Consolas"]
```

### Custom Font Object
```json
{
  "family": "Fira Code",
  "src": "assets/fonts/FiraCode-Regular.ttf",
  "weights": [400, 700],
  "styles": ["normal", "italic"]
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `family` | `string` | *(required)* | Name of the font family referenced in `style.fontFamily`. |
| `src` | `string` | `None` | Path to a TrueType (`.ttf`) or OpenType (`.otf`) font file relative to the project directory. |
| `weight` | `integer` | `None` | Single numeric font weight (e.g. `400`, `700`). |
| `weights` | `integer[]` | `None` | Array of supported numeric font weights. |
| `style` | `string` | `None` | Single font style variant (`"normal"`, `"italic"`, `"oblique"`). |
| `styles` | `string[]` | `None` | Array of supported font style variants. |

---

## `audio[]` (Project-Level Tracks)

Project-level audio tracks run on the global timeline across scenes. The `audio` property accepts either a single track object or an array of track objects.

```json
{
  "audio": [
    {
      "id": "background-music",
      "src": "assets/audio/soundtrack.mp3",
      "start": "0s",
      "duration": "60s",
      "volume": 0.35,
      "pan": 0.0,
      "loop": true,
      "offset": 5.0,
      "muted": false
    }
  ]
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `id` | `string` | `None` | Unique identifier for the audio track. |
| `src` | `string` | *(required)* | Audio asset source: relative file path, absolute path, HTTP/HTTPS URL, or `data:audio/...;base64,...` URI. |
| `start` | `number \| string` | `0.0` | Global timeline start time. Accepts seconds (`1.5`), seconds string (`"1.5s"`), milliseconds (`"1500ms"`), or frames (`"45f"`). |
| `duration` | `number \| string` | *(total video)* | Playback duration. Defaults to the total computed project duration if omitted. |
| `volume` | `number` | `1.0` | Linear volume gain clamped to `[0.0, 1.0]`. |
| `pan` | `number` | `0.0` | Equal-power stereo panning from `-1.0` (hard left) to `1.0` (hard right). |
| `loop` | `boolean` | `false` | When `true`, loops the audio clip until `duration` is reached. |
| `offset` | `number` | `0.0` | Skip offset in seconds into the source audio asset before beginning playback. |
| `muted` | `boolean` | `false` | When `true`, mutes the track completely (equivalent to volume `0.0`). |

---

## `tts`

Configures the config-driven Text-to-Speech subsystem. `'narrator'` nodes select voices with strict `model="service:model"` (falling back to `tts.defaultModel`); voice catalogs come from `services`, never from hardcoded tables.

```json
{
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "F1",
    "services": {
      "sarvam": {
        "kind": "sarvam",
        "enabled": true,
        "apiKeyEnv": "SARVAM_API_KEY",
        "timeoutMs": 30000,
        "defaultModel": "bulbul:v4-flash"
      },
      "supertonic-local": {
        "kind": "openaiCompatible",
        "enabled": true,
        "baseUrl": "http://127.0.0.1:7788/v1",
        "defaultModel": "supertonic-3"
      }
    },
    "cacheDir": "/absolute/path/to/tts-cache (optional; omit for the OS cache dir)",
    "noCache": false
  }
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `defaultModel` | `string` | `None` | Strict `"service:model"` fallback (e.g. `"sarvam:bulbul:v4-flash"`) when a narrator has no `model` attr. |
| `defaultVoice` | `string` | `None` | Default voice id within the active model. |
| `services` | `object` | `{}` | Map of service id → `{ kind ("openaiCompatible" \| "sarvam" \| "elevenlabs"), enabled, displayName, baseUrl, apiKey, apiKeyEnv, timeoutMs, defaultModel, responseFormat, pcmSampleRate, pcmChannels, sendSpeed, sendLanguage, models[] }`. `kind` is optional and inferred from the service id (`*sarvam*` → `sarvam`, `eleven*` → `elevenlabs`, else `openaiCompatible`); `enabled` defaults to `true`. `responseFormat` (`"wav"` \| `"mp3"` \| `"pcm"`, default `"wav"`) plus `pcmSampleRate` (default `44100`) and `pcmChannels` (default `1`) control OpenAI-compatible audio output; headerless PCM is wrapped into WAV by the driver. `sendSpeed` / `sendLanguage` (both default `true`) forward the narrator `pace` / `lang` fields. Each model has `{ name, displayName, defaultVoice, languages[], voices[] }`. |
| `cacheDir` | `string` | OS cache dir (`%LOCALAPPDATA%\j2v\tts` on Windows, `~/Library/Caches/j2v/tts` on macOS, `$XDG_CACHE_HOME/j2v/tts` on Linux) | Disk directory for storing synthesized `.wav` files. Precedence: `J2V_TTS_CACHE_DIR` env > `cacheDir` > OS cache default. Relative paths resolve against the project directory, not the cwd. |
| `noCache` | `boolean` | `false` | When `true`, bypasses disk caching and forces network re-synthesis on every run. |

---

## `autoSfx`

Motion-linked micro-SFX (Phase 12). One block schedules subtle procedural cues from visual events — no per-card `<audio>` nodes. Absent (or `"enabled": false`) means zero cues.

```json
{
  "autoSfx": {
    "enabled": true,
    "style": "subtle-editorial",
    "gainDb": -18.0,
    "minGapMs": 180
  }
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `true` | Master switch. `false` emits zero cues. |
| `style` | `string` | `"subtle-editorial"` | `"subtle-editorial"` (default) \| `"crisp-tech"` (1.12× brighter pitch) \| `"minimal"` (0.7× quieter). |
| `gainDb` | `number` | `-18.0` | Output gain in dB; mixed peaks land below −12 dBFS. |
| `minGapMs` | `number` | `180` | Same-type debounce window in ms. |

Fires: `popIn`/`scaleIn`/`fadeInUp` mounts (`t > 0.05s`) → `soft_pop`; cursor/presenter taps → `soft_click`; presenter `circle`/`underline`/`box`/`connect` or `<mark annotate>` → `pen_scratch` (`min(duration, 0.5s)`, plus an extra −4.4 dB trim — friction hiss is harsh by nature); camera zoom Δ>0.12 or non-`cut` transitions → `subtle_whoosh`. Cues duck −6 dB under narration. Example: `examples/auto-foley-demo.json` (mounts + full 13-verb presenter tour + camera push, all voiced — the legend card shows which verbs sound and which stay silent).

---

## `templates`

Registers reusable custom components that expand into primitive AST nodes at project load time.

```json
{
  "templates": {
    "ui-card": "components/ui-card.json",
    "leaderboard": {
      "src": "components/leaderboard.json",
      "script": "components/leaderboard.rhai"
    }
  }
}
```

| Syntax | Type | Description |
| :--- | :--- | :--- |
| String shorthand | `string` | Path to component JSON file relative to the project. If a sibling `.rhai` file with the same stem exists, it is loaded automatically. |
| Detailed object | `{ src, script? }` | Explicit path to the component JSON definition and optional companion Rhai script. |

---

## `styles[]`

Project-level stylesheets containing CSS class declarations and `@keyframes` rules. Compiled once at project load time via `lightningcss` in `j2v-css`. Nodes reference classes via `"attrs": { "class": "..." }`.

```json
{
  "styles": [
    ".card { background-color: #1e293b; border-radius: 16px; padding: 32px; }",
    "@keyframes pulse-glow { 0%, 100% { opacity: 0.8; } 50% { opacity: 1.0; } }"
  ]
}
```

J2V additionally includes 12 built-in animation utility classes (`.animate-spin`, `.animate-ping`, `.animate-pulse`, `.animate-bounce`, `.animate-float`, `.animate-wiggle`, `.animate-shake`, `.animate-glow`, `.animate-shimmer`, `.animate-fade-in`, `.animate-fade-out`, `.animate-pop-in`) that require no explicit stylesheet definition.

---

## `keyframes{}`

Optional root dictionary mapping animation names directly to structured `KeyframesRule` objects, complementary to `@keyframes` parsed from `styles[]`. This map holds only author-defined keyframes; stylesheet and built-in keyframes are merged into `ResolvedProject.keyframes` during timeline resolution.

```json
{
  "keyframes": {
    "custom-spin": {
      "name": "custom-spin",
      "stops": [
        { "offset": 0.0, "style": { "transform": "rotate(0deg)" } },
        { "offset": 1.0, "style": { "transform": "rotate(360deg)" } }
      ]
    }
  }
}
```

---

## `scenes[]`

The `scenes` array defines the visual and temporal chapters of the video. Elements within a scene are positioned and animated in scene-local time (`0s` relative to scene start).

A scene item can be defined **inline** or as an **external reference** to a separate modular JSON file.

### Inline Scene Object

```json
{
  "id": "scene_features",
  "duration": "8.5s",
  "background": "#1e293b",
  "transition": {
    "preset": "blinds",
    "duration": "0.8s",
    "count": 12,
    "direction": "vertical"
  },
  "nodes": []
}
```

| Property | Type | Default | Required | Description |
| :--- | :--- | :--- | :--- | :--- |
| `id` | `string` | — | **Yes** | Unique scene identifier across the project. Must not contain whitespace. |
| `duration` | `string` | *(auto)* | No | Fixed scene duration (e.g. `"6s"`, `"180f"`, `"00:06.00"`). When omitted, the scene duration automatically equals the maximum end time of its contained nodes. |
| `background` | `string` | *(project bg)* | No | Scene background color or gradient. Overrides `meta.background` for the lifespan of this scene. |
| `transition` | `SceneTransition` | *(cut/fade)* | No | Cut transition governing the entrance into this scene from the previous scene. |
| `beats` | `SceneBeat[]` | `[]` | No | Progressive reveal choreography. Each beat lowers to node `start`/`end` + entrance/exit presets during timeline resolution (see below). |
| `nodes` | `Node[]` | `[]` | No | Hierarchical array of visual, media, and narration nodes rendered within the scene. |

### Scene Beats (`beats[]`)

Beats author progressive reveals without hand-writing per-node `start`/`triggerBy` chains. Each beat is a fallback default applied in order during timeline resolution:

```json
{
  "id": "scene-pipeline",
  "beats": [
    { "at": "0s", "show": ["#hero"] },
    { "at": "vo@word:pipeline", "show": ["#diagram", "#card-1"], "preset": "fadeInUp", "stagger": "80ms" },
    { "at": "vo@word:latency", "dim": ["#card-1"], "show": ["#card-2"] },
    { "at": "vo@word:summary", "hide": ["#card-1", "#card-2"], "show": ["#takeaway"] }
  ],
  "nodes": []
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `at` | `string` | *(required)* | Full timeline expression (`"0s"`, `"vo@word:pipeline + 0.2s"`). Parsed once as `TimeValue`; `stagger` is added numerically (never string-concatenated). |
| `show` | `string[]` | `[]` | Node ids to mount at `at + stagger*idx`. `"#card-1"` and `"card-1"` are equivalent; children are resolved recursively. Sets `start` only when the node has neither `start` nor `triggerBy`; injects `animationIn: { preset, duration: "0.45s" }` only when `animationIn` is absent and `at` is non-zero (Frame 0 stays opaque, and `0s` beats never override parent inheritance). Default preset is `"popIn"`. |
| `dim` | `string[]` | `[]` | Nodes to soften at `at`. Appends `animations[]: { trigger, duration: "0.35s", properties: { opacity: { to: 0.4 } } }` with `from` unset so it interpolates from the resolved opacity. |
| `hide` | `string[]` | `[]` | Nodes to unmount at `at`. Sets `end` to `(at + 0.3s).max(start)` only when the node has neither `end` nor `duration`; always ensures `animationOut: { preset: "fadeOut", duration: "0.3s" }` is present. Explicit `end`/`duration` win (validator warns). |
| `preset` | `string` | `"popIn"` | Entrance preset used for injected `show` `animationIn`. Must be a known animation preset. |
| `stagger` | `string` | `"0s"` | Absolute duration between consecutive `show` targets (`"80ms"`, `"0.2s"`). Relative expressions are rejected. |

Notes: `beats[*].at` participates in word-alignment scanning (`project_uses_word_refs`), so `@word:` cues used only in beats still trigger alignment. Stateful nodes (`terminal`, `counter`, `progress`) without `duration`/`end` stay pinned to the scene end unless an explicit `hide` beat ends them. Unknown beat targets are validation errors; explicit-timing conflicts are validation warnings.

### External Scene Reference (`SceneReference`)

To split large video projects into clean, maintainable files, scenes can reference external JSON files:

```json
{
  "$ref": "scenes/01-intro.json",
  "id": "scene_intro_override",
  "duration": "7s"
}
```

| Property | Type | Description |
| :--- | :--- | :--- |
| `$ref` *(or `src`)* | `string` | Path to the scene JSON file relative to the root project file. |
| `id` | `string` | *(Optional)* Override the scene ID declared inside the referenced file. |
| `duration` | `string` | *(Optional)* Override the duration declared inside the referenced file. |
| `background` | `string` | *(Optional)* Override the background color. |
| `transition` | `SceneTransition` | *(Optional)* Override the entrance transition. |

> [!TIP]
> Use the CLI command `j2v bundle project.json -o bundled.json` to inline all referenced scene files into a single standalone JSON file, or `j2v split project.json -d scenes/` to decompose a monolithic file into modular scenes.

---

## `overlays[]`

The `overlays` array defines **project-level visual nodes** (such as brand logos, channel watermarks, speaker/presenter badges, persistent timecodes, and global UI HUDs) that render on top of all scenes and persist across scene transitions.

```json
{
  "overlays": [
    {
      "tag": "div",
      "id": "brand_watermark",
      "style": {
        "position": "absolute",
        "top": "30px",
        "right": "40px",
        "display": "flex",
        "alignItems": "center",
        "gap": "8px",
        "padding": "8px 16px",
        "borderRadius": "20px",
        "backgroundColor": "rgba(15, 23, 42, 0.75)",
        "boxShadow": "0 4px 12px rgba(0, 0, 0, 0.3)"
      },
      "children": [
        {
          "tag": "div",
          "style": { "width": "10px", "height": "10px", "borderRadius": "5px", "backgroundColor": "#ef4444" }
        },
        {
          "tag": "span",
          "content": "LIVE",
          "style": { "color": "#ffffff", "fontSize": "14px", "fontWeight": "bold" }
        }
      ]
    },
    {
      "tag": "div",
      "id": "speaker_badge",
      "start": "scene_interview@start + 0.5s",
      "duration": "until:scene_interview@end - 0.5s",
      "animationIn": { "preset": "slideInLeft", "duration": "0.4s" },
      "animationOut": { "preset": "fadeOut", "duration": "0.3s" },
      "style": {
        "position": "absolute",
        "bottom": "40px",
        "left": "40px",
        "backgroundColor": "rgba(15, 23, 42, 0.9)",
        "padding": "12px 20px",
        "borderRadius": "8px"
      },
      "children": [
        { "tag": "h3", "content": "Dr. Evelyn Reed", "style": { "color": "#fff", "fontSize": "18px" } },
        { "tag": "p", "content": "Principal Architect", "style": { "color": "#94a3b8", "fontSize": "13px" } }
      ]
    }
  ]
}
```

### Overlay Lifecycle & Timing Rules

1. **Untimed Elements**: If an overlay node omits `start`, `duration`, and `end`, it defaults to starting at `0.0s` and spanning the **entire video duration** (`project.total_duration`). This is the recommended pattern for persistent watermarks, brand bugs, and header bars.
2. **Scene Anchors**: Overlay nodes can dynamically bind their appearance to specific scenes on the timeline using relative anchor expressions:
   - `start: "scene_id@start + 0.5s"`
   - `duration: "until:scene_id@end"`
   - `end: "scene_id@end - 1s"`
3. **Transition Immunity**: Scene transition cuts (wipes, dissolves, slides, glitch masks) composite between outgoing and incoming scenes *underneath* the overlay layer. Overlay nodes remain sharp, undistorted, and stable throughout the transition.
4. **Layout & Box Model**: Overlay nodes are laid out inside a root Taffy tree matching the video canvas (`width` × `height`). They support all CSS layout features (flexbox, grid, absolute positioning with `top`/`right`/`bottom`/`left`, padding, margins, borders).
5. **Zero-Allocation Render Loop**: Static overlay layouts are pre-warmed once at load time, ensuring zero Taffy layout computation overhead during parallel frame rendering.

---

## `SceneTransition`

Defines the cut or blend between scenes. J2V enforces a single cut model: the incoming scene's `transition` dictates how it replaces the outgoing scene.

```json
{
  "preset": "diagonalWipe",
  "duration": "0.6s",
  "easing": "easeInOut",
  "angle": 45.0,
  "feather": 0.2
}
```

### Transition Properties

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | `"fade"` | Cut preset name. Case-sensitive camelCase (see table below). |
| `duration` | `string` | `"0.5s"` | Cut overlap window in seconds (e.g. `"0.8s"`, `"24f"`). Automatically clamped to at most half of the shorter adjacent scene duration. |
| `easing` | `string` | *(preset default)* | Easing function applied across the 0..1 progress: `linear`, `ease`, `easeIn`, `easeOut`, `easeInOut`, `spring`, `springSnappy`, `cubic-bezier(x1, y1, x2, y2)`, `steps(n)`, or parameterized `spring(stiffness: 120, damping: 14)` / `spring(120, 14, 1)`. Springs fill the `duration` and land exactly on 1. |
| `count` | `integer` | *(preset default)* | Slat count for `blinds` (default `8`, clamped `2..64`), slice count for `glitch` (default `24`, clamped `4..128`), or droplet count for `liquidDrops` (default `7`, clamped `1..64`). |
| `angle` | `number` | `45.0` | Direction of travel in degrees for `diagonalWipe`. |
| `feather` | `number` | `0.15` | Edge softness for wipe and brush masks, clamped `0.0` (hard edge) to `1.0` (diffuse edge). |
| `direction` | `string` | `"horizontal"` | Axis orientation for `blinds` and `glitch` slices: `"horizontal"` or `"vertical"`. |
| `intensity` | `number` | `0.7` | Effect strength clamped `0.0..1.0` for `glitch` displacement and `liquidStreaks` turbulence. |
| `seed` | `integer` | *(hash of id)* | Deterministic 64-bit PRNG seed for procedural noise and brush masks. Defaults to the FNV-1a hash of the scene ID for frame-reproducible renders. |

### Supported Transition Presets

| Preset | Blend Type | Default Easing | Description |
| :--- | :--- | :--- | :--- |
| `cut` | Hard cut | `linear` | Instantaneous cut with zero blend overlap. |
| `fade` *(alias `crossfade`)* | Alpha blend | `easeInOut` | Standard linear crossfade between outgoing and incoming scenes. |
| `dissolve` | Alpha dissolve | `easeOut` | Smooth additive dissolve. |
| `fadeToBlack` | Color dip | `easeInOut` | Dips outgoing scene to black, then reveals incoming scene from black. |
| `slideLeft` | Transform | `easeInOut` | Slides incoming scene in from the right over outgoing scene. |
| `slideRight` | Transform | `easeInOut` | Slides incoming scene in from the left over outgoing scene. |
| `slideUp` | Transform | `easeInOut` | Slides incoming scene in from the bottom upwards. |
| `slideDown` | Transform | `easeInOut` | Slides incoming scene in from the top downwards. |
| `wipeLeft` | Mask | `easeInOut` | Soft-edged horizontal linear wipe traveling right-to-left. |
| `wipeRight` | Mask | `easeInOut` | Soft-edged horizontal linear wipe traveling left-to-right. |
| `wipeUp` | Mask | `easeInOut` | Soft-edged vertical linear wipe traveling bottom-to-top. |
| `wipeDown` | Mask | `easeInOut` | Soft-edged vertical linear wipe traveling top-to-bottom. |
| `diagonalWipe` *(alias `wipeDiagonal`)* | Mask | `easeInOut` | Soft-edged diagonal linear wipe traveling at specified `angle`. |
| `zoomIn` | Transform | `easeInOut` | Scales incoming scene up from center while outgoing scene scales down. |
| `zoomOut` | Transform | `easeInOut` | Scales incoming scene down into view from oversized canvas. |
| `blinds` | Procedural Mask | `easeInOut` | Venetian-blind rotating slats (`count`, `direction`). |
| `pixelate` | Procedural Mosaic| `easeOut` | Mosaic block pixelation dissolve. |
| `paintBrush` | Procedural Mask | `easeInOut` | Procedural artistic paint-stroke reveal mask. |
| `liquidStreaks` | Distortion Mask | `easeInOut` | Vertical streak distortion turbulence settle. |
| `liquidDrops` | Procedural Mask | `easeInOut` | Expanding circular droplet reveal ripples (`count`). |
| `glitch` | Channel Displacement| `linear` | RGB-split slice horizontal displacement with analog noise punch. |
| `glitchReveal` | Channel Displacement| `linear` | Glitch displacement resolving into a crisp incoming frame. |
| `pageTurn` | 2.5D Curl | `easeInOut` | Corner-curl page turn simulation with drop-shadow and backface. |
| `inkDrop` | Cover Reveal | `linear` | Paint drop falls from above, lands, and expands to fullscreen (`color` for drop + rim; clean bubble without it). |
| `blockReveal` | Cover Reveal | `linear` | Heading-height band sweeps in, expands to a fullscreen hold, then slides off (`color`, defaults to `#111111`). |
| `morph` | Shared-Element Magic Move | `linear` (fixed `cubic-bezier(0.22, 1, 0.36, 1)`; `easing` ignored) | Interpolates nodes sharing `morphId` (box + radius + Oklab bg, content crossfade on top); base layers crossfade. See `scene-transitions.md` §11. |

---

## `Node`

Every visual item, media playback element, text block, or narration anchor within a scene is a `Node`. Nodes form a hierarchical tree.

```json
{
  "id": "hero_title",
  "tag": "text",
  "start": "0.5s",
  "duration": "4s",
  "content": "Autonomous Video Generation",
  "style": {
    "left": "100px",
    "top": "160px",
    "fontSize": "48px",
    "fontWeight": "bold",
    "color": "#ffffff"
  },
  "animationIn": {
    "preset": "fadeInUp",
    "duration": "0.6s",
    "easing": "easeOut"
  },
  "animationOut": {
    "preset": "fadeOut",
    "duration": "0.4s"
  }
}
```

### Core Node Properties

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `tag` | `string` | *(required)* | Node tag type (e.g. `"text"`, `"rect"`, `"circle"`, `"image"`, `"video"`, `"audio"`, `"narrator"`, `"code"`, `"rich-code"`, `"table"`, `"terminal"`, `"chart"`, `"qrcode"`, `"callout"`, `"particles"`, `"lottie"`, `"math"`, `"3d"`). |
| `id` | `string` | `None` | Optional identifier for timeline targeting, relative anchors, and animation chaining. |
| `morphId` | `string` | `None` | Shared-element Magic Move id. Same non-empty id in adjacent scenes interpolates as one element during the cut (`preset: "morph"` or auto-trigger on any non-`cut` transition with shared ids). Unique per scene; duplicates warn. |
| `start` | `string` | `"0s"` | Node start time. Supports absolute times (`"1.5s"`, `"45f"`) or relative anchors (`"otherNode@end + 0.2s"`). |
| `duration` | `string` | *(auto/scene)*| Node duration. Supports absolute times or dynamic duration bounds (`"until:otherNode@start\|1.5s"`). Visual nodes without an explicit end default to extending through the scene duration. |
| `end` | `string` | `None` | Absolute or relative end timestamp (alternative to declaring `duration`). |
| `triggerBy` | `string \| string[]` | `None` | Reference expression or array of expressions triggering node start (e.g. `"narrator@start"`). |
| `content` | `string` | `None` | Text content for text, code, callout, and terminal nodes. |
| `attrs` | `object` | `{}` | Tag-specific attributes (e.g. `src`, `volume`, `code`, `lang`, `theme`, `radius`). |
| `style` | `Style` | `{}` | CSS-like styling properties (dimensions, positions, Flexbox, Grid, colors, borders, shadows, transforms). |
| `animationIn` | `AnimationIn` | `None` | Entrance animation preset (e.g. `"fadeIn"`, `"slideInLeft"`, `"zoomIn"`). |
| `animationOut` | `AnimationOut` | `None` | Exit animation preset (e.g. `"fadeOut"`, `"slideOutRight"`). |
| `animations` | `PropertyAnimation[]` | `[]` | Keyframed property animations interpolating style values across the node lifespan. |
| `children` | `Node[]` | `[]` | Nested child nodes layout-computed via Taffy. |
| `slot` | `string` | `None` | Named `'slot'` target when instantiating a reusable template. |
| `onFrame` | `string` | `None` | Rhai script expression compiled at load time and pre-baked per active frame. Workers never execute Rhai during rendering. |

---

## Complete Project Example

The following is a complete, production-ready, multi-scene J2V project utilizing variables, fonts, audio, transitions, and relative narration chaining:

```json
{
  "$schema": "https://json.thintake.in/v1/project.json",
  "version": "1.0",
  "meta": {
    "title": "J2V Product Announcement",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#090d16",
    "rootFontSize": 16,
    "rootColor": "#ffffff"
  },
  "variables": {
    "primaryColor": "#38bdf8",
    "cardBackground": "#1e293b",
    "appTitle": "J2V Video Engine"
  },
  "fonts": [
    "Inter",
    {
      "family": "JetBrains Mono",
      "src": "fonts/JetBrainsMono-Regular.ttf",
      "weights": [400, 700]
    }
  ],
  "audio": [
    {
      "id": "soundtrack",
      "src": "audio/ambient-synth.mp3",
      "start": "0s",
      "volume": 0.2,
      "loop": true
    }
  ],
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "F1"
  },
  "scenes": [
    {
      "id": "scene_title",
      "duration": "4s",
      "background": "#090d16",
      "transition": {
        "preset": "fade",
        "duration": "0.5s"
      },
      "nodes": [
        {
          "id": "title_text",
          "tag": "text",
          "start": "0.3s",
          "duration": "3.5s",
          "content": "${appTitle}",
          "style": {
            "left": "100px",
            "top": "460px",
            "fontSize": "64px",
            "fontWeight": "bold",
            "color": "${primaryColor}",
            "letterSpacing": 2
          },
          "animationIn": {
            "preset": "fadeInUp",
            "duration": "0.8s",
            "easing": "easeOut"
          }
        }
      ]
    },
    {
      "id": "scene_features",
      "background": "#0f172a",
      "transition": {
        "preset": "diagonalWipe",
        "duration": "0.8s",
        "angle": 45.0,
        "feather": 0.2
      },
      "nodes": [
        {
          "id": "narration_features",
          "tag": "narrator",
          "start": "0.4s",
          "attrs": {
            "text": "Experience broadcast quality rendering built natively in Rust without headless browsers.",
            "lang": "en",
            "model": "supertonic-local:supertonic-3",
            "voice": "M1",
            "pace": 1.0
          }
        },
        {
          "id": "feature_card",
          "tag": "callout",
          "triggerBy": "narration_features@start + 0.2s",
          "duration": "until:narration_features@end",
          "attrs": {
            "title": "Ultra-Fast Rendering",
            "message": "Direct Skia rasterization delivers sub-second rendering throughput.",
            "preset": "success"
          },
          "style": {
            "left": "100px",
            "top": "240px",
            "width": "800px",
            "backgroundColor": "${cardBackground}"
          },
          "animationIn": {
            "preset": "zoomIn",
            "duration": "0.5s"
          }
        }
      ]
    }
  ],
  "outro": {
    "preset": "fadeToBlack",
    "duration": "1.0s"
  }
}
```
